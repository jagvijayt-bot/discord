"""Offline NSIS install/upgrade/uninstall check.

Run only in a disposable Windows user, or with Python 3.8+ on a normal desktop:
the test uses a unique product name so it never touches a real Melon Discord
installation. It never starts the real app; the fixture is a tiny sleeper.
"""
import ctypes
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import uuid
if os.name == "nt":
    import winreg


PRODUCT_NAME = "Melon Discord Installer Test"
APP_ID = "shop.melondev.meloninstallertest"
DATA_DIR_NAME = "Melon Discord Installer Test Data"
LEGACY_DATA_DIR_NAME = "melon-discord-installer-test"
APP_EXE = "Melon Discord.exe"


class GUID(ctypes.Structure):
    _fields_ = [("bytes", ctypes.c_ubyte * 16)]

    def __init__(self, value):
        super().__init__((ctypes.c_ubyte * 16).from_buffer_copy(uuid.UUID(value).bytes_le))


# Invoke native COM without pywin32 or compiling C# during the test.
def method(pointer, index, result, *arguments):
    table = ctypes.cast(pointer, ctypes.POINTER(ctypes.POINTER(ctypes.c_void_p))).contents
    return ctypes.WINFUNCTYPE(result, ctypes.c_void_p, *arguments)(table[index])


def check_shortcut(shortcut, executable):
    ole = ctypes.OleDLL("ole32")
    shell = ctypes.OleDLL("shell32")
    ole.CoInitializeEx(None, 2)
    link, persist, store = ctypes.c_void_p(), ctypes.c_void_p(), ctypes.c_void_p()
    try:
        ole.CoCreateInstance(ctypes.byref(GUID("00021401-0000-0000-c000-000000000046")), None, 1,
                             ctypes.byref(GUID("000214f9-0000-0000-c000-000000000046")), ctypes.byref(link))
        method(link, 0, ctypes.HRESULT, ctypes.c_void_p, ctypes.c_void_p)(
            link, ctypes.byref(GUID("0000010b-0000-0000-c000-000000000046")), ctypes.byref(persist))
        method(persist, 5, ctypes.HRESULT, ctypes.c_wchar_p, ctypes.c_uint)(persist, str(shortcut), 0)
        target = ctypes.create_unicode_buffer(1024)
        method(link, 3, ctypes.HRESULT, ctypes.c_void_p, ctypes.c_int, ctypes.c_void_p, ctypes.c_uint)(
            link, target, len(target), None, 4)
        assert Path(target.value).samefile(executable), target.value
        working = ctypes.create_unicode_buffer(1024)
        method(link, 8, ctypes.HRESULT, ctypes.c_void_p, ctypes.c_int)(link, working, len(working))
        assert Path(working.value).samefile(executable.parent), working.value
        shell.SHGetPropertyStoreFromParsingName(ctypes.c_wchar_p(str(shortcut)), None, 0,
            ctypes.byref(GUID("886d8eeb-8cf2-4446-8d02-cdba1dbdcf99")), ctypes.byref(store))
        key = GUID("9f4c2855-9f79-4b39-a8d0-e1d42de1d5f3").bytes[:] + list((5).to_bytes(4, "little"))
        key = (ctypes.c_ubyte * 20)(*key)
        value = ctypes.create_string_buffer(24 if ctypes.sizeof(ctypes.c_void_p) == 8 else 16)
        method(store, 5, ctypes.HRESULT, ctypes.c_void_p, ctypes.c_void_p)(store, key, value)
        try:
            assert ctypes.c_ushort.from_buffer(value).value == 31
            app_id = ctypes.c_void_p.from_buffer(value, 8).value
            assert ctypes.wstring_at(app_id) == APP_ID
        finally:
            ole.PropVariantClear(value)
    finally:
        for pointer in (store, persist, link):
            if pointer:
                method(pointer, 2, ctypes.c_ulong)(pointer)
        ole.CoUninitialize()


def wait_for(predicate, description="condition"):
    for _ in range(800):
        if predicate():
            return
        time.sleep(0.05)
    raise AssertionError(f"Timed out waiting for {description}")


def process_running(image):
    output = subprocess.run(
        ["tasklist", "/FI", f"IMAGENAME eq {image}", "/NH", "/FO", "CSV"],
        capture_output=True, text=True, timeout=30,
    ).stdout
    return image.lower() in output.lower()


def read_registry(key, name):
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key, 0, winreg.KEY_READ | winreg.KEY_WOW64_64KEY) as handle:
        return winreg.QueryValueEx(handle, name)[0]


def registry_value_exists(key, name):
    try:
        read_registry(key, name)
        return True
    except FileNotFoundError:
        return False


def run_installer(setup, installed, *options):
    # NSIS requires /D= last and unquoted, including paths with spaces.
    command = f'"{setup}" /S {" ".join(options)} /D={installed}'
    return subprocess.run(command, timeout=180)


def run_uninstaller(uninstaller, installed, *options):
    # NSIS's normal bootstrap detaches a temporary child and returns 0.
    # Run an external copy with _?= to wait for the actual uninstaller.
    copied = installed.parent / "uninstall-test.exe"
    shutil.copy2(uninstaller, copied)
    command = f'"{copied}" /S {" ".join(options)} _?={installed}'
    result = subprocess.run(command, timeout=120)

    def remove_copy():
        try:
            copied.unlink()
            return True
        except PermissionError:
            return False
    wait_for(remove_copy, "uninstaller copy cleanup")
    return result


def main():
    if os.name != "nt":
        raise SystemExit("This behavioral check requires Windows; it never runs the real app.")
    repository = Path(__file__).resolve().parents[2]
    compiler = shutil.which("makensis") or r"C:\Program Files (x86)\NSIS\makensis.exe"
    if not Path(compiler).is_file():
        raise SystemExit(f"makensis was not found at {compiler}")
    csharp = next(
        (path for path in (
            Path(os.environ.get("WINDIR", r"C:\Windows")) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe",
            Path(os.environ.get("WINDIR", r"C:\Windows")) / "Microsoft.NET/Framework/v4.0.30319/csc.exe",
        ) if path.is_file()),
        None,
    )
    if csharp is None:
        raise SystemExit("The in-box .NET Framework C# compiler (csc.exe) is required for the fixture")

    programs = ctypes.create_unicode_buffer(1024)
    desktop = ctypes.create_unicode_buffer(1024)
    shell = ctypes.OleDLL("shell32")
    shell.SHGetFolderPathW(None, 2, None, 0, programs)    # CSIDL_PROGRAMS
    shell.SHGetFolderPathW(None, 16, None, 0, desktop)    # CSIDL_DESKTOPDIRECTORY
    start_menu_shortcut = Path(programs.value) / f"{PRODUCT_NAME}.lnk"
    desktop_shortcut = Path(desktop.value) / f"{PRODUCT_NAME}.lnk"
    uninstall_key = rf"Software\Microsoft\Windows\CurrentVersion\Uninstall\{PRODUCT_NAME}"
    run_key = r"Software\Microsoft\Windows\CurrentVersion\Run"

    # Refuse to disturb a previous run rather than deleting someone's shortcuts.
    for shortcut in (start_menu_shortcut, desktop_shortcut):
        assert not shortcut.exists(), f"Refusing to overwrite an existing shortcut: {shortcut}"
    assert not registry_value_exists(uninstall_key, "DisplayName"), "Refusing to overwrite an existing test installation"

    appdata = Path(os.environ["APPDATA"])
    localappdata = Path(os.environ["LOCALAPPDATA"])
    data_dirs = [
        appdata / DATA_DIR_NAME,
        localappdata / DATA_DIR_NAME,
        localappdata / LEGACY_DATA_DIR_NAME,
        appdata / LEGACY_DATA_DIR_NAME,
    ]

    with tempfile.TemporaryDirectory(prefix="melon-installer-offline-") as temporary:
        root = Path(temporary)
        payload, output = root / "payload", root / "output"
        payload.mkdir()
        output.mkdir()
        fixture = root / "fixture.cs"
        fixture.write_text(
            "using System;\n"
            "using System.IO;\n"
            "using System.Threading;\n"
            "static class Fixture {\n"
            "  static void Main(string[] args) {\n"
            "    if (args.Length > 0) File.WriteAllText(args[0], \"ready\");\n"
            "    Thread.Sleep(300000);\n"
            "  }\n"
            "}\n"
        )
        subprocess.run([str(csharp), "/nologo", "/optimize+", "/target:winexe",
                        f"/out:{payload / APP_EXE}", str(fixture)], check=True, timeout=120)
        (payload / "README.md").write_text("Synthetic installer fixture")
        (payload / "LICENSE-MIT").write_text("Synthetic installer fixture")
        (payload / "LICENSE-APACHE").write_text("Synthetic installer fixture")
        (payload / "THIRD_PARTY_NOTICES.md").write_text("Synthetic installer fixture")
        (payload / "docs").mkdir()
        (payload / "docs" / "notes.txt").write_text("Synthetic installer fixture")
        for name in ("install-notifications.ps1", "setup.ps1"):
            (payload / name).write_text("throw 'Installer must not run or install this optional script'")

        subprocess.run([
            compiler, "-V2", "-NOCD", "-DVERSION=0.0.0-offline", f"-DDIST_DIR={payload}",
            f"-DOUTPUT_DIR={output}", f"-DPRODUCT_NAME={PRODUCT_NAME}", f"-DAPP_ID={APP_ID}",
            f"-DDATA_DIR_NAME={DATA_DIR_NAME}", f"-DLEGACY_DATA_DIR_NAME={LEGACY_DATA_DIR_NAME}",
            str(repository / "packaging/windows/installer.nsi"),
        ], cwd=repository, check=True, timeout=120)
        setup = output / "melon-discord-0.0.0-offline-setup.exe"
        assert setup.is_file()

        installed = root / "Installed Melon žluťoučký"
        uninstaller = installed / "uninstall.exe"
        installed_exe = installed / APP_EXE

        timings = []
        running = None
        try:
            # Case-insensitive process recognition, with no GUI, Discord or audio.
            running_exe = root / "MELON DISCORD.EXE"
            shutil.copy2(payload / APP_EXE, running_exe)
            ready = root / "ready"
            running = subprocess.Popen([str(running_exe), str(ready)])
            wait_for(ready.exists, "synthetic client start")

            # Silent Setup closes the running client and succeeds instead of
            # failing with a locked-file error, so the updater can be scripted.
            start = time.perf_counter()
            run_installer(setup, installed).check_returncode()
            timings.append(round((time.perf_counter() - start) * 1000, 3))
            wait_for(lambda: running.poll() is not None, "silent install to close the client")
            running.wait(timeout=10)
            running = None

            assert installed_exe.is_file()
            assert installed_exe.read_bytes() == (payload / APP_EXE).read_bytes()
            assert uninstaller.is_file()
            assert (installed / "docs" / "notes.txt").is_file()
            assert not (installed / "install-notifications.ps1").exists()
            assert not (installed / "setup.ps1").exists()
            assert start_menu_shortcut.is_file()
            assert not desktop_shortcut.exists(), "Fresh silent install must not add a desktop shortcut"
            assert not registry_value_exists(run_key, PRODUCT_NAME), "Fresh silent install must not add startup"
            check_shortcut(start_menu_shortcut, installed_exe)

            # Explicit silent switches enable desktop and startup shortcuts.
            for _ in range(2):
                start = time.perf_counter()
                run_installer(setup, installed, "/DESKTOP", "/STARTUP").check_returncode()
                timings.append(round((time.perf_counter() - start) * 1000, 3))
                assert installed_exe.read_bytes() == (payload / APP_EXE).read_bytes()
                assert desktop_shortcut.is_file()
                check_shortcut(desktop_shortcut, installed_exe)
                assert Path(read_registry(run_key, PRODUCT_NAME).strip('"')) == installed_exe
                assert read_registry(uninstall_key, "DisplayName") == PRODUCT_NAME
                assert read_registry(uninstall_key, "DisplayVersion") == "0.0.0-offline"
                assert read_registry(uninstall_key, "Publisher") == "melondevv"
                assert read_registry(uninstall_key, "URLInfoAbout") == "https://github.com/melondevv/discord"
                assert Path(read_registry(uninstall_key, "InstallLocation")).samefile(installed)
                assert read_registry(uninstall_key, "UninstallString") == f'"{uninstaller}"'
                assert read_registry(uninstall_key, "QuietUninstallString") == f'"{uninstaller}" /S'
                assert read_registry(uninstall_key, "DisplayIcon") == f"{installed_exe},0"
                assert int(read_registry(uninstall_key, "EstimatedSize")) > 0
                assert int(read_registry(uninstall_key, "NoModify")) == 1
                assert int(read_registry(uninstall_key, "NoRepair")) == 1

            # Silent upgrade preserves existing shortcut and startup choices.
            run_installer(setup, installed).check_returncode()
            assert desktop_shortcut.is_file()
            assert Path(read_registry(run_key, PRODUCT_NAME).strip('"')) == installed_exe

            # Negative switches remove the optional entries again.
            run_installer(setup, installed, "/NODESKTOP", "/NOSTARTUP").check_returncode()
            assert not desktop_shortcut.exists()
            assert not registry_value_exists(run_key, PRODUCT_NAME)
            assert start_menu_shortcut.is_file()

            # /LAUNCH starts the app even in silent mode.
            run_installer(setup, installed, "/LAUNCH").check_returncode()
            wait_for(lambda: process_running(APP_EXE), "silent /LAUNCH to start the client")
            subprocess.run(["taskkill", "/F", "/IM", APP_EXE], timeout=30, capture_output=True)
            wait_for(lambda: not process_running(APP_EXE), "silent /LAUNCH client to stop")

            # Silent uninstall keeps user data and removes the registration.
            for directory in data_dirs:
                directory.mkdir(parents=True, exist_ok=True)
                (directory / "keep-me").write_text("synthetic user data")

            run_uninstaller(uninstaller, installed).check_returncode()
            wait_for(lambda: not installed.exists(), "install folder removal")
            assert not start_menu_shortcut.exists()
            assert not desktop_shortcut.exists()
            assert not registry_value_exists(run_key, PRODUCT_NAME)
            try:
                with winreg.OpenKey(winreg.HKEY_CURRENT_USER, uninstall_key, 0,
                                    winreg.KEY_READ | winreg.KEY_WOW64_64KEY):
                    raise AssertionError("Uninstall registration was not removed")
            except FileNotFoundError:
                pass
            for directory in data_dirs:
                assert (directory / "keep-me").is_file(), f"Silent uninstall deleted {directory}"

            # The uninstaller closes a running client in silent mode.
            run_installer(setup, installed).check_returncode()
            ready.unlink()
            running = subprocess.Popen([str(installed_exe), str(ready)])
            wait_for(ready.exists, "installed client start")
            run_uninstaller(uninstaller, installed).check_returncode()
            wait_for(lambda: running.poll() is not None, "silent uninstall to close the client")
            running.wait(timeout=10)
            running = None
            wait_for(lambda: not installed.exists(), "install folder removal after closing the client")

            # /DELETEUSERDATA is the explicit silent data-removal switch.
            for directory in data_dirs:
                assert (directory / "keep-me").is_file(), f"Uninstall deleted {directory} without the switch"
            run_installer(setup, installed).check_returncode()
            run_uninstaller(uninstaller, installed, "/DELETEUSERDATA").check_returncode()
            wait_for(lambda: not installed.exists(), "install folder removal after data delete")
            for directory in data_dirs:
                assert not directory.exists(), f"/DELETEUSERDATA kept {directory}"

            print(json.dumps({
                "fixture": "synthetic/offline",
                "product": PRODUCT_NAME,
                "architecture": os.environ.get("PROCESSOR_ARCHITECTURE"),
                "installer_bytes": setup.stat().st_size,
                "install_ms": timings,
                "checks": "silent running-client close, Unicode path, payload, excluded helpers, "
                          "Start Menu/Desktop shortcut target+working directory+AUMID, startup Run key, "
                          "Add/Remove Programs values, upgrade preservation, negative switches, "
                          "silent uninstall, data retention, /DELETEUSERDATA",
            }))
        finally:
            if running is not None:
                running.terminate()
                running.wait(timeout=10)
            if uninstaller.exists():
                try:
                    run_uninstaller(uninstaller, installed, "/DELETEUSERDATA").check_returncode()
                except Exception:
                    pass
            if installed.exists():
                shutil.rmtree(installed, ignore_errors=True)
            for shortcut in (start_menu_shortcut, desktop_shortcut):
                if shortcut.exists():
                    shortcut.unlink()
            if registry_value_exists(uninstall_key, "DisplayName"):
                winreg.DeleteKey(winreg.HKEY_CURRENT_USER, uninstall_key)
            if registry_value_exists(run_key, PRODUCT_NAME):
                with winreg.OpenKey(winreg.HKEY_CURRENT_USER, run_key, 0, winreg.KEY_SET_VALUE) as key:
                    winreg.DeleteValue(key, PRODUCT_NAME)
            for directory in data_dirs:
                shutil.rmtree(directory, ignore_errors=True)


if __name__ == "__main__":
    main()
