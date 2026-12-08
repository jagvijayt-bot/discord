use super::Staged;
use std::{
	collections::HashSet,
	fs,
	io::{Read, Seek, SeekFrom, Write},
	path::{Component, Path, PathBuf},
	process::{Child, Command, Stdio},
	sync::{
		Arc,
		atomic::{AtomicBool, Ordering},
	},
};
const MAX_FILES: usize = 8192;
const MAX_UNPACKED: u64 = 1024 * 1024 * 1024;
const WINDOWS_EXE: &str = "Melon Discord.exe";
const MAC_APP_BUNDLE: &str = "Melon Discord.app";
const MAC_BUNDLE_ID: &str = "shop.melondev.melondiscord";
const MAC_EXECUTABLE: &str = "Contents/MacOS/serein";
const UPDATE_LOCK_FILE: &str = ".melon-update.lock";
const UPDATE_STAGE_PREFIX: &str = ".melon-update-";
const UPDATE_OWNER_MARKER: &[u8] = b"melon-updater-v1";
const WINDOWS_FILES: &[&str] = &[
	WINDOWS_EXE,
	"WebView2Loader.dll",
	"libstdc++-6.dll",
	"libgcc_s_seh-1.dll",
	"libwinpthread-1.dll",
	"README.md",
	"LICENSE-MIT",
	"LICENSE-APACHE",
	"THIRD_PARTY_NOTICES.md",
	"docs",
	"licenses",
	"source",
	"install-notifications.ps1",
	"setup.ps1",
];
const MAC_FILES: &[&str] = &[
	"README.md",
	"LICENSE-MIT",
	"LICENSE-APACHE",
	"THIRD_PARTY_NOTICES.md",
	"licenses",
];

pub(super) fn flatpak_session() -> bool {
	static FLATPAK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
	*FLATPAK.get_or_init(|| {
		cfg!(target_os = "linux")
			&& (Path::new("/.flatpak-info").is_file() || std::env::var_os("FLATPAK_ID").is_some())
	})
}

pub(super) fn appimage_session() -> bool {
	static APPIMAGE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
	*APPIMAGE.get_or_init(|| {
		cfg!(all(target_os = "linux", target_arch = "x86_64"))
			&& std::env::var_os("APPIMAGE").is_some_and(|p| Path::new(&p).is_absolute())
			&& std::env::var_os("APPDIR").is_some_and(|p| Path::new(&p).is_absolute())
	})
}

/// Nix store paths are read-only and versioned by the user's Nix configuration.
pub(super) fn nix_session() -> bool {
	static NIX: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
	*NIX.get_or_init(|| {
		cfg!(unix)
			&& std::env::current_exe()
				.and_then(fs::canonicalize)
				.is_ok_and(|exe| exe.starts_with("/nix/store"))
	})
}

pub(super) fn linux_package_manager_update_command() -> Option<&'static str> {
	if !cfg!(target_os = "linux") || flatpak_session() || appimage_session() || nix_session() {
		return None;
	}
	if let Ok(content) = fs::read_to_string("/etc/os-release") {
		let mut id = String::new();
		let mut id_like = String::new();
		for line in content.lines() {
			if let Some(val) = line.strip_prefix("ID=") {
				id = val.trim_matches('"').to_ascii_lowercase();
			} else if let Some(val) = line.strip_prefix("ID_LIKE=") {
				id_like = val.trim_matches('"').to_ascii_lowercase();
			}
		}
		if id == "fedora"
			|| id == "rhel"
			|| id == "centos"
			|| id_like.contains("fedora")
			|| id_like.contains("rhel")
		{
			return Some("sudo dnf upgrade melon-discord");
		}
		if id == "ubuntu"
			|| id == "debian"
			|| id == "pop"
			|| id == "linuxmint"
			|| id_like.contains("debian")
			|| id_like.contains("ubuntu")
		{
			return Some("sudo apt update && sudo apt install --only-upgrade melon-discord");
		}
		if id == "arch" || id == "manjaro" || id == "endeavouros" || id_like.contains("arch") {
			return Some("sudo pacman -Syu melon-discord");
		}
		if id.contains("suse") || id_like.contains("suse") {
			return Some("sudo zypper update melon-discord");
		}
	}
	if Path::new("/usr/bin/dnf").is_file() {
		Some("sudo dnf upgrade melon-discord")
	} else if Path::new("/usr/bin/apt").is_file() {
		Some("sudo apt update && sudo apt install --only-upgrade melon-discord")
	} else if Path::new("/usr/bin/pacman").is_file() {
		Some("sudo pacman -Syu melon-discord")
	} else if Path::new("/usr/bin/zypper").is_file() {
		Some("sudo zypper update melon-discord")
	} else {
		None
	}
}

fn appimage_header(header: &[u8]) -> bool {
	header.len() >= 20
		&& header[..7] == *b"\x7fELF\x02\x01\x01"
		&& header[8..11] == *b"AI\x02"
		&& matches!(u16::from_le_bytes([header[16], header[17]]), 2 | 3)
		&& header[18..20] == [62, 0]
}

fn verify_appimage(path: &Path) -> Result<(), String> {
	let mut header = [0; 20];
	let mut file = fs::File::open(path).map_err(|_| "Cannot read the AppImage.")?;
	let metadata = file
		.metadata()
		.map_err(|_| "Cannot inspect the AppImage.")?;
	if !metadata.is_file()
		|| metadata.len() > super::MAX_DOWNLOAD
		|| file.read_exact(&mut header).is_err()
		|| !appimage_header(&header)
	{
		return Err("The update is not a supported x86-64 Type 2 AppImage.".into());
	}
	Ok(())
}

fn mac_installation_path(exe: &Path) -> Result<PathBuf, String> {
	let invalid = || {
		"Run the installed Melon Discord.app to install updates; source builds cannot replace themselves."
			.to_owned()
	};
	if exe.file_name().is_none_or(|name| name != "serein")
		|| exe
			.parent()
			.and_then(Path::file_name)
			.is_none_or(|name| name != "MacOS")
		|| exe
			.parent()
			.and_then(Path::parent)
			.and_then(Path::file_name)
			.is_none_or(|name| name != "Contents")
	{
		return Err(invalid());
	}
	let app = exe
		.parent()
		.and_then(Path::parent)
		.and_then(Path::parent)
		.filter(|app| app.extension().is_some_and(|extension| extension == "app"))
		.ok_or_else(invalid)?;
	let lower = app.to_string_lossy().to_ascii_lowercase();
	if lower.starts_with("/volumes/") || lower == "/volumes" || lower.contains("/apptranslocation/")
	{
		return Err(
			"Move Melon Discord to Applications or another writable folder before updating.".into(),
		);
	}
	Ok(app.to_owned())
}

fn installation() -> Result<PathBuf, String> {
	let exe = std::env::current_exe()
		.and_then(fs::canonicalize)
		.map_err(|_| "Cannot locate the installed application.".to_owned())?;
	if nix_session() {
		return Err("Nix installations are updated through Nix.".into());
	}
	if cfg!(target_os = "linux") {
		if !appimage_session() {
			if flatpak_session() {
				return Err(
					"Flatpak updates are managed through its repository or `flatpak update`."
						.into(),
				);
			}
			return Err(
				"Use your package manager to update Melon Discord, or run a release AppImage."
					.into(),
			);
		}
		let appdir = PathBuf::from(std::env::var_os("APPDIR").ok_or("Missing AppImage mount.")?);
		let matches_bin = [
			appdir.join("usr/bin/melon-discord"),
			appdir.join("usr/bin/serein"),
		]
		.into_iter()
		.any(|candidate| fs::canonicalize(candidate).ok().as_ref() == Some(&exe));
		if !matches_bin {
			return Err("Run Melon Discord from its AppImage to install updates.".into());
		}
		let image = PathBuf::from(std::env::var_os("APPIMAGE").ok_or("Missing AppImage path.")?);
		let image = fs::canonicalize(image).map_err(|_| "Cannot locate the installed AppImage.")?;
		verify_appimage(&image)?;
		return Ok(image);
	}
	// canonicalize returns extended Windows paths; PowerShell 5.1 expects ordinary drive/UNC paths.
	#[cfg(windows)]
	let exe = {
		let path = exe
			.to_str()
			.ok_or("The installation path cannot be represented by the update helper.")?;
		if let Some(path) = path.strip_prefix(r"\\?\UNC\") {
			PathBuf::from(format!(r"\\{path}"))
		} else if let Some(path) = path.strip_prefix(r"\\?\") {
			PathBuf::from(path)
		} else {
			exe
		}
	};
	if cfg!(target_os = "macos") {
		mac_installation_path(&exe)
	} else if cfg!(windows) {
		let root = exe
			.parent()
			.ok_or("Cannot locate the installed application folder.")?;
		if exe
			.file_name()
			.and_then(|name| name.to_str())
			.is_none_or(|name| !name.eq_ignore_ascii_case(WINDOWS_EXE))
			|| !root.join("THIRD_PARTY_NOTICES.md").is_file()
		{
			return Err("Run Melon Discord from an installed or extracted release package to install updates; source builds cannot replace themselves.".into());
		}
		Ok(root.to_owned())
	} else {
		Err("Use your package manager to update Melon Discord on Linux.".into())
	}
}

pub(super) fn create_stage() -> Result<Staged, String> {
	let installation = installation()?;
	let parent = if cfg!(any(target_os = "macos", target_os = "linux")) {
		installation
			.parent()
			.ok_or("Cannot locate the application folder.")?
	} else {
		installation.as_path()
	};
	let lock_path = parent.join(UPDATE_LOCK_FILE);
	if fs::symlink_metadata(&lock_path).is_ok_and(|metadata| !metadata.is_file()) {
		return Err("Unexpected update lock file.".into());
	}
	let lock = fs::OpenOptions::new()
		.read(true)
		.write(true)
		.create(true)
		.truncate(false)
		.open(&lock_path)
		.map_err(|_| "The installation folder is not writable.".to_owned())?;
	// Several admin accounts can run different Mac installs; keep the shared lock cross-writable.
	#[cfg(unix)]
	{
		use std::os::unix::fs::PermissionsExt;
		let _ = fs::set_permissions(&lock_path, fs::Permissions::from_mode(0o666));
	}
	lock.try_lock()
		.map_err(|_| "Another Melon Discord instance is preparing update storage.".to_owned())?;
	// One bounded staging directory per installation; discard leftovers only after their owner exits.
	let mut count = 0;
	for entry in
		fs::read_dir(parent).map_err(|_| "Cannot read the installation folder.".to_owned())?
	{
		count += 1;
		if count > 16_384 {
			return Err("The installation folder contains too many entries. Move Melon Discord into its own folder.".into());
		}
		let entry = entry.map_err(|_| "Cannot inspect update storage.".to_owned())?;
		let name = entry.file_name();
		let name = name.to_string_lossy();
		let Some(pid) = name
			.strip_prefix(UPDATE_STAGE_PREFIX)
			.and_then(|pid| pid.parse::<u32>().ok())
			.filter(|pid| *pid > 0)
		else {
			continue;
		};
		if !entry
			.file_type()
			.map_err(|_| "Cannot inspect update storage.".to_owned())?
			.is_dir()
		{
			return Err("An unexpected file is occupying update storage.".into());
		}
		let helper_alive = fs::read_to_string(entry.path().join("helper-ready"))
			.ok()
			.filter(|s| s.len() <= 16)
			.and_then(|s| s.trim().parse::<u32>().ok())
			.is_some_and(process_alive);
		if helper_alive || (pid != std::process::id() && process_alive(pid)) {
			return Err(
				"Another Melon Discord instance is preparing an update. Close it and try again."
					.into(),
			);
		}
		if fs::read(entry.path().join("owner")).ok().as_deref() != Some(UPDATE_OWNER_MARKER) {
			return Err(
				"An unrecognized directory occupies update storage; move it before trying again."
					.into(),
			);
		}
		let installed = entry.path().join("installed").is_file();
		if !installed
			&& (entry.path().join("previous.app").exists()
				|| entry.path().join("previous").exists()
				|| entry.path().join("failed.app").exists()
				|| entry.path().join("previous.AppImage").exists())
		{
			return Err(format!(
				"An interrupted update needs recovery before continuing. Its backup is in {}.",
				entry.path().display()
			));
		}
		cleanup(&entry.path());
		if entry.path().exists() {
			return Err(
				"Cannot remove an unfinished update. Check installation folder permissions.".into(),
			);
		}
	}
	let directory = parent.join(format!("{UPDATE_STAGE_PREFIX}{}", std::process::id()));
	let builder = fs::DirBuilder::new();
	#[cfg(unix)]
	let mut builder = builder;
	#[cfg(unix)]
	{
		use std::os::unix::fs::DirBuilderExt;
		builder.mode(0o700);
	}
	builder.create(&directory).map_err(|_| "The installation folder is not writable. Move Melon Discord to a writable folder and try again.".to_owned())?;
	fs::write(directory.join("owner"), UPDATE_OWNER_MARKER)
		.map_err(|_| "Cannot mark update storage ownership.".to_owned())?;
	Ok(Staged {
		directory,
		installation,
	})
}
fn process_alive(pid: u32) -> bool {
	#[cfg(unix)]
	{
		Command::new("/bin/kill")
			.args(["-0", &pid.to_string()])
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.status()
			.is_ok_and(|status| status.success())
	}
	#[cfg(windows)]
	{
		powershell()
			.args([
				"-NoProfile",
				"-NonInteractive",
				"-Command",
				&format!(
					"if (Get-Process -Id {pid} -ErrorAction SilentlyContinue) {{ exit 0 }} else {{ exit 1 }}"
				),
			])
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.status()
			.is_ok_and(|status| status.success())
	}
	#[cfg(not(any(unix, windows)))]
	{
		let _ = pid;
		true
	}
}
pub(super) fn cleanup(directory: &Path) {
	let Ok(entries) = fs::read_dir(directory) else {
		return;
	};
	for entry in entries {
		let Ok(entry) = entry else { return };
		let name = entry.file_name();
		if matches!(name.to_str(), Some("owner" | "installed")) {
			continue;
		}
		let result = entry.file_type().and_then(|kind| {
			if kind.is_dir() {
				fs::remove_dir_all(entry.path())
			} else {
				fs::remove_file(entry.path())
			}
		});
		if result.is_err() {
			return;
		}
	}
	let has_leftovers = fs::read_dir(directory).map_or(true, |mut entries| {
		entries.any(|entry| {
			entry.is_err()
				|| entry.is_ok_and(|entry| {
					!matches!(entry.file_name().to_str(), Some("owner" | "installed"))
				})
		})
	});
	if has_leftovers {
		return;
	}
	match fs::remove_file(directory.join("installed")) {
		Ok(()) => {}
		Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
		Err(_) => return,
	}
	let owner = directory.join("owner");
	match fs::remove_file(&owner) {
		Ok(()) => {}
		Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
		Err(_) => return,
	}
	if fs::remove_dir(directory).is_err() {
		let _ = fs::write(owner, UPDATE_OWNER_MARKER);
	}
}

fn safe_path(name: &str) -> Result<PathBuf, String> {
	if name.is_empty()
		|| name.len() > 1024
		|| name.contains('\\')
		|| name.chars().any(|c| c.is_control())
	{
		return Err("The update archive contains an invalid path.".into());
	}
	let path = Path::new(name);
	for part in path.components() {
		let Component::Normal(part) = part else {
			return Err("The update archive contains a path outside its package.".into());
		};
		let part = part
			.to_str()
			.ok_or("The update archive contains a non-Unicode path.")?;
		let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
		if part.ends_with([' ', '.'])
			|| part.chars().any(|c| ":<>\"|?*".contains(c))
			|| matches!(
				stem.as_str(),
				"CON"
					| "CONIN$"
					| "CONOUT$"
					| "PRN"
					| "AUX"
					| "NUL"
					| "COM¹"
					| "COM²"
					| "COM³"
					| "LPT¹"
					| "LPT²"
					| "LPT³"
					| "COM1"
					| "COM2"
					| "COM3"
					| "COM4"
					| "COM5"
					| "COM6"
					| "COM7"
					| "COM8"
					| "COM9"
					| "LPT1"
					| "LPT2"
					| "LPT3"
					| "LPT4"
					| "LPT5"
					| "LPT6"
					| "LPT7"
					| "LPT8"
					| "LPT9"
			) {
			return Err("The update archive contains an unsafe filename.".into());
		}
	}
	Ok(path.to_owned())
}

// Bound the ZIP directory before ZipArchive allocates its entry table. Release archives fit ZIP32.
fn preflight_zip(file: &mut (impl Read + Seek)) -> Result<u64, String> {
	let invalid = || "The update ZIP directory is invalid or exceeds its limits.".to_owned();
	let length = file.seek(SeekFrom::End(0)).map_err(|_| invalid())?;
	let tail_len = length.min(65_557) as usize;
	if tail_len < 22 {
		return Err(invalid());
	}
	file.seek(SeekFrom::End(-(tail_len as i64)))
		.map_err(|_| invalid())?;
	let mut tail = vec![0; tail_len];
	file.read_exact(&mut tail).map_err(|_| invalid())?;
	let offset = (0..=tail_len - 22)
		.rev()
		.find(|&offset| {
			tail[offset..].starts_with(b"PK\x05\x06")
				&& offset + 22 + u16::from_le_bytes([tail[offset + 20], tail[offset + 21]]) as usize
					== tail_len
		})
		.ok_or_else(invalid)?;
	let end = &tail[offset..];
	let u16_at = |i| u16::from_le_bytes([end[i], end[i + 1]]);
	let u32_at = |i| u32::from_le_bytes([end[i], end[i + 1], end[i + 2], end[i + 3]]);
	let count = u16_at(10) as usize;
	let size = u32_at(12) as u64;
	let start = u32_at(16) as u64;
	if u16_at(4) != 0
		|| u16_at(6) != 0
		|| u16_at(8) as usize != count
		|| count == 0
		|| count > MAX_FILES
		|| size > 4 * 1024 * 1024
		|| start + size != length - tail_len as u64 + offset as u64
	{
		return Err(invalid());
	}
	file.seek(SeekFrom::Start(start)).map_err(|_| invalid())?;
	let mut directory = vec![0; size as usize];
	file.read_exact(&mut directory).map_err(|_| invalid())?;
	if directory
		.windows(4)
		.chain(end[22..].windows(4))
		.any(|bytes| bytes == b"PK\x05\x06")
	{
		return Err(invalid());
	}
	let mut position = 0_usize;
	for _ in 0..count {
		let header = directory.get(position..position + 46).ok_or_else(invalid)?;
		if !header.starts_with(b"PK\x01\x02") {
			return Err(invalid());
		}
		let name = u16::from_le_bytes([header[28], header[29]]) as usize;
		let extra = u16::from_le_bytes([header[30], header[31]]) as usize;
		let comment = u16::from_le_bytes([header[32], header[33]]) as usize;
		if name > 1024
			|| header[34..36] != [0, 0]
			|| header[20..24] == [255; 4]
			|| header[24..28] == [255; 4]
			|| header[42..46] == [255; 4]
		{
			return Err(invalid());
		}
		let extras = directory
			.get(position + 46 + name..position + 46 + name + extra)
			.ok_or_else(invalid)?;
		let mut remaining = extras;
		while !remaining.is_empty() {
			if remaining.len() < 4 {
				return Err(invalid());
			}
			if remaining[..2] == [1, 0] {
				return Err(invalid());
			}
			let bytes = u16::from_le_bytes([remaining[2], remaining[3]]) as usize;
			remaining = remaining.get(4 + bytes..).ok_or_else(invalid)?;
		}
		position = position
			.checked_add(46 + name + extra + comment)
			.ok_or_else(invalid)?;
		if position > directory.len() {
			return Err(invalid());
		}
	}
	if position != directory.len() {
		return Err(invalid());
	}
	file.seek(SeekFrom::Start(0)).map_err(|_| invalid())?;
	Ok(start)
}

// ZipArchive retries older footer signatures on malformed metadata. Hide payload bytes while
// it discovers metadata so a forged footer inside compressed data cannot bypass preflight.
struct MetadataReader<R> {
	file: R,
	directory_start: u64,
	reading_metadata: Arc<AtomicBool>,
}
impl<R: Read + Seek> Read for MetadataReader<R> {
	fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
		if self.reading_metadata.load(Ordering::Relaxed) {
			let position = self.file.stream_position()?;
			if position < self.directory_start {
				let count = buffer.len().min((self.directory_start - position) as usize);
				buffer[..count].fill(0);
				self.file.seek(SeekFrom::Current(count as i64))?;
				return Ok(count);
			}
		}
		self.file.read(buffer)
	}
}
impl<R: Seek> Seek for MetadataReader<R> {
	fn seek(&mut self, position: SeekFrom) -> std::io::Result<u64> {
		self.file.seek(position)
	}
}

pub(super) fn unpack(
	directory: &Path,
	installed: &Path,
	cancel: &AtomicBool,
) -> Result<(), String> {
	if cfg!(target_os = "linux") {
		if cancel.load(Ordering::Relaxed) {
			return Err("Update cancelled.".into());
		}
		let download = directory.join("package.zip");
		verify_appimage(&download)?;
		#[cfg(unix)]
		{
			use std::os::unix::fs::PermissionsExt;
			fs::set_permissions(&download, fs::Permissions::from_mode(0o755))
				.map_err(|_| "Cannot make the AppImage executable.")?;
		}
		fs::rename(download, directory.join("package.AppImage"))
			.map_err(|_| "Cannot stage the AppImage.")?;
		return Ok(());
	}
	let destination = unpack_entries(directory, cancel)?;
	if cfg!(target_os = "macos") {
		let app = destination.join(MAC_APP_BUNDLE);
		if !app.join(MAC_EXECUTABLE).is_file() {
			return Err("The update does not contain Melon Discord.app.".into());
		}
		verify_mac(&app, installed)?;
		// Finder never launched the extracted bundle, but clear an inherited quarantine flag so
		// the restarted helper can open it without a Gatekeeper prompt.
		let _ = Command::new("/usr/bin/xattr")
			.args(["-dr", "com.apple.quarantine"])
			.arg(&app)
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.status();
	} else if !destination.join(WINDOWS_EXE).is_file()
		|| !destination.join("THIRD_PARTY_NOTICES.md").is_file()
	{
		return Err("The update is missing its executable or bundled notices.".into());
	}
	fs::remove_file(directory.join("package.zip"))
		.map_err(|_| "Cannot clean the verified update archive.".to_owned())?;
	Ok(())
}

// Extract the archive into `package/`; platform signature checks run on the result.
fn unpack_entries(directory: &Path, cancel: &AtomicBool) -> Result<PathBuf, String> {
	let mut archive = fs::File::open(directory.join("package.zip"))
		.map_err(|_| "Cannot read the downloaded update.".to_owned())?;
	let directory_start = preflight_zip(&mut archive)?;
	let reading_metadata = Arc::new(AtomicBool::new(true));
	let guarded = MetadataReader {
		file: archive,
		directory_start,
		reading_metadata: Arc::clone(&reading_metadata),
	};
	let mut archive = zip::ZipArchive::with_config(
		zip::read::Config {
			archive_offset: zip::read::ArchiveOffset::Known(0),
		},
		guarded,
	)
	.map_err(|_| "The update is not a valid ZIP package.".to_owned())?;
	reading_metadata.store(false, Ordering::Relaxed);
	if archive.len() > MAX_FILES {
		return Err("The update archive contains too many files.".into());
	}
	let destination = directory.join("package");
	fs::create_dir(&destination).map_err(|_| "Cannot create update staging storage.".to_owned())?;
	let mut paths = HashSet::new();
	let mut total = 0_u64;
	for index in 0..archive.len() {
		if cancel.load(Ordering::Relaxed) {
			return Err("Update cancelled.".into());
		}
		let mut entry = archive
			.by_index(index)
			.map_err(|_| "Cannot read an update archive entry.".to_owned())?;
		let name = entry
			.name()
			.map_err(|_| "The update archive has an invalid filename.".to_owned())?;
		let path = safe_path(&name)?;
		if entry.encrypted()
			|| entry.is_symlink()
			|| entry
				.unix_mode()
				.is_some_and(|mode| !matches!(mode & 0o170000, 0 | 0o100000 | 0o040000))
		{
			return Err(
				"Encrypted files, links and special files are not allowed in updates.".into(),
			);
		}
		if !paths.insert(path.to_string_lossy().to_lowercase()) {
			return Err("The update archive contains duplicate filenames.".into());
		}
		total = total
			.checked_add(entry.size())
			.ok_or("Update size overflow.")?;
		if total > MAX_UNPACKED {
			return Err("The update archive exceeds its extracted size limit.".into());
		}
		// ditto resource-fork metadata is not executable bundle content.
		if path.starts_with("__MACOSX") {
			continue;
		}
		let top = path
			.components()
			.next()
			.and_then(|p| p.as_os_str().to_str())
			.ok_or("Invalid package path.")?;
		if cfg!(target_os = "macos") {
			if top != MAC_APP_BUNDLE && !MAC_FILES.contains(&top) {
				return Err("The update contains unexpected package content.".into());
			}
		} else if !WINDOWS_FILES.contains(&top) {
			return Err("The update contains unexpected package content.".into());
		}
		let target = destination.join(&path);
		if entry.is_dir() {
			fs::create_dir_all(&target)
				.map_err(|_| "Cannot create update directories.".to_owned())?;
			continue;
		}
		if let Some(parent) = target.parent() {
			fs::create_dir_all(parent)
				.map_err(|_| "Cannot create update directories.".to_owned())?;
		}
		let expected = entry.size();
		let mode = entry.unix_mode();
		let mut file = fs::OpenOptions::new()
			.write(true)
			.create_new(true)
			.open(&target)
			.map_err(|_| "Cannot create an update file.".to_owned())?;
		let mut copied = 0_u64;
		let mut buffer = [0_u8; 64 * 1024];
		loop {
			if cancel.load(Ordering::Relaxed) {
				return Err("Update cancelled.".into());
			}
			let read = entry
				.read(&mut buffer)
				.map_err(|_| "The update archive is corrupt.".to_owned())?;
			if read == 0 {
				break;
			}
			copied = copied
				.checked_add(read as u64)
				.ok_or("Update size overflow.")?;
			if copied > expected {
				return Err("An update file exceeds its declared size.".into());
			}
			file.write_all(&buffer[..read])
				.map_err(|_| "Cannot extract the update. Check available disk space.".to_owned())?;
		}
		if copied != expected {
			return Err("An update file is incomplete.".into());
		}
		file.sync_all()
			.map_err(|_| "Cannot save the extracted update.".to_owned())?;
		#[cfg(unix)]
		{
			use std::os::unix::fs::PermissionsExt;
			fs::set_permissions(
				&target,
				fs::Permissions::from_mode(if mode.is_some_and(|m| m & 0o111 != 0) {
					0o755
				} else {
					0o644
				}),
			)
			.map_err(|_| "Cannot set update file permissions.".to_owned())?;
		}
		#[cfg(not(unix))]
		{
			let _ = mode;
		}
	}
	Ok(destination)
}

fn codesign_identity(app: &Path) -> Result<MacIdentity, String> {
	let output = Command::new("/usr/bin/codesign")
		.args(["-d", "--verbose=4"])
		.arg(app)
		.output()
		.map_err(|_| "Cannot inspect the application signing identity.".to_owned())?;
	if !output.status.success() || output.stderr.len() > 64 * 1024 {
		return Err("Cannot inspect the application signing identity.".into());
	}
	parse_codesign_identity(&String::from_utf8_lossy(&output.stderr))
}

enum MacOrigin {
	DeveloperId(String),
	AdHoc,
}

struct MacIdentity {
	origin: MacOrigin,
	identifier: String,
}

// `codesign -d --verbose=4` prints this metadata on stderr. Fork releases are ad-hoc signed
// (`Signature=adhoc`, no team), future releases may carry a Developer ID team.
fn parse_codesign_identity(stderr: &str) -> Result<MacIdentity, String> {
	let identifier = stderr
		.lines()
		.find_map(|line| line.strip_prefix("Identifier="))
		.ok_or("The application has no bundle signing identifier.")?;
	let team = stderr
		.lines()
		.find_map(|line| line.strip_prefix("TeamIdentifier="))
		.filter(|team| team.len() == 10 && team.bytes().all(|b| b.is_ascii_alphanumeric()));
	let ad_hoc = stderr
		.lines()
		.any(|line| line.contains("Signature=adhoc") || line.contains("(adhoc)"));
	let origin = if let Some(team) = team {
		MacOrigin::DeveloperId(team.to_owned())
	} else if ad_hoc {
		MacOrigin::AdHoc
	} else {
		return Err(
			"In-app installation requires a signed release of Melon Discord, ad-hoc or Developer ID."
				.into(),
		);
	};
	Ok(MacIdentity {
		origin,
		identifier: identifier.to_owned(),
	})
}

fn is_macho(header: &[u8]) -> bool {
	matches!(
		header.get(..4),
		Some([0xcf, 0xfa, 0xed, 0xfe])
			| Some([0xce, 0xfa, 0xed, 0xfe])
			| Some([0xfe, 0xed, 0xfa, 0xcf])
			| Some([0xfe, 0xed, 0xfa, 0xce])
			| Some([0xca, 0xfe, 0xba, 0xbe])
			| Some([0xca, 0xfe, 0xba, 0xbf])
	)
}

fn verify_mac(candidate: &Path, installed: &Path) -> Result<(), String> {
	if !cfg!(target_os = "macos") {
		return Ok(());
	}
	let mut header = [0_u8; 8];
	let mut executable = fs::File::open(candidate.join(MAC_EXECUTABLE))
		.map_err(|_| "The update does not contain the Melon Discord executable.".to_owned())?;
	executable
		.read_exact(&mut header)
		.map_err(|_| "The update executable is not a valid macOS binary.".to_owned())?;
	if !is_macho(&header) {
		return Err("The update executable is not a valid macOS binary.".into());
	}
	// Both Developer ID and ad-hoc releases must carry an intact signature seal over every file.
	let status = Command::new("/usr/bin/codesign")
		.args(["--verify", "--deep", "--strict"])
		.arg(candidate)
		.stdout(Stdio::null())
		.stderr(Stdio::null())
		.status()
		.map_err(|_| "Cannot verify the update's code signature.".to_owned())?;
	if !status.success() {
		return Err("The update's macOS signature is invalid.".into());
	}
	let old = codesign_identity(installed)?;
	let new = codesign_identity(candidate)?;
	if old.identifier != MAC_BUNDLE_ID || new.identifier != MAC_BUNDLE_ID {
		return Err("The update was not built as Melon Discord.".into());
	}
	match (&old.origin, &new.origin) {
		(MacOrigin::DeveloperId(old_team), MacOrigin::DeveloperId(new_team)) => {
			if old_team != new_team {
				return Err("The update was not signed by this Melon Discord publisher.".into());
			}
			let status = Command::new("/usr/sbin/spctl")
				.args(["--assess", "--type", "execute"])
				.arg(candidate)
				.stdout(Stdio::null())
				.stderr(Stdio::null())
				.status()
				.map_err(|_| "Cannot assess the update with macOS Gatekeeper.".to_owned())?;
			if !status.success() {
				return Err("macOS Gatekeeper did not accept the update.".into());
			}
		}
		// Ad-hoc fork releases cannot prove a publisher beyond the pinned repository, bundle ID
		// and strict signature seal checked above. This also allows moving to a Developer ID build.
		(MacOrigin::AdHoc, _) => {}
		(MacOrigin::DeveloperId(_), MacOrigin::AdHoc) => {
			return Err(
				"The update is not signed by this Melon Discord publisher; refusing to downgrade the existing signature."
					.into(),
			);
		}
	}
	Ok(())
}

pub(super) struct Prepared {
	pub(super) marker: PathBuf,
	child: Child,
}
impl Prepared {
	pub(super) fn stop(mut self) {
		let _ = self.child.kill();
		let _ = self.child.wait();
	}
}
pub(super) fn prepare_restart(
	directory: &Path,
	installation: &Path,
	version: Option<&str>,
) -> Result<Prepared, String> {
	let mut nonce = [0_u8; 8];
	getrandom::fill(&mut nonce)
		.map_err(|_| "Cannot create a unique restart handoff.".to_owned())?;
	let marker = directory.join(format!("commit-{:016x}", u64::from_ne_bytes(nonce)));
	let ready = directory.join("helper-ready");
	match fs::remove_file(&ready) {
		Ok(()) => {}
		Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
		Err(_) => return Err("Cannot reset the update handoff.".into()),
	}
	#[cfg(target_os = "macos")]
	let _ = version;
	#[cfg(target_os = "macos")]
	let mut child = {
		if self::installation()?.as_path() != installation {
			return Err("The installed application moved; restart before updating.".into());
		}
		verify_mac(
			&directory.join("package").join(MAC_APP_BUNDLE),
			installation,
		)?;
		let script = directory.join("install.sh");
		fs::write(&script, MAC_HELPER)
			.map_err(|_| "Cannot prepare the update helper.".to_owned())?;
		Command::new("/bin/sh")
			.arg(&script)
			.arg(directory)
			.arg(installation)
			.arg(std::process::id().to_string())
			.arg(&marker)
			.current_dir("/")
			.stdin(Stdio::null())
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.spawn()
			.map_err(|_| "Cannot start the update helper.".to_owned())?
	};
	#[cfg(target_os = "linux")]
	let mut child = {
		let _ = version;
		if self::installation()?.as_path() != installation {
			return Err("The installed AppImage moved; restart before updating.".into());
		}
		verify_appimage(&directory.join("package.AppImage"))?;
		let script = directory.join("install.sh");
		fs::write(&script, LINUX_HELPER).map_err(|_| "Cannot prepare the update helper.")?;
		Command::new("/bin/sh")
			.env_remove("LD_LIBRARY_PATH")
			.env_remove("LD_PRELOAD")
			.arg(&script)
			.arg(directory)
			.arg(installation)
			.arg(std::process::id().to_string())
			.arg(&marker)
			.current_dir("/")
			.stdin(Stdio::null())
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.spawn()
			.map_err(|_| "Cannot start the update helper.")?
	};
	#[cfg(windows)]
	let mut child = {
		let script = directory.join("install.ps1");
		fs::write(&script, WINDOWS_HELPER)
			.map_err(|_| "Cannot prepare the update helper.".to_owned())?;
		let plan = serde_json::json!({
			"installation": installation,
			"exe": WINDOWS_EXE,
			"owner": std::str::from_utf8(UPDATE_OWNER_MARKER).expect("ascii owner marker"),
			"parent": std::process::id(),
			"files": WINDOWS_FILES,
			"marker": marker,
			"version": version,
		});
		fs::write(
			directory.join("plan.json"),
			serde_json::to_vec(&plan).map_err(|_| "Cannot encode the update plan.".to_owned())?,
		)
		.map_err(|_| "Cannot save the update plan.".to_owned())?;
		powershell()
			.args([
				"-NoProfile",
				"-NonInteractive",
				"-ExecutionPolicy",
				"Bypass",
				"-File",
			])
			.arg(&script)
			.current_dir(std::env::temp_dir())
			.stdin(Stdio::null())
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.spawn()
			.map_err(|_| "Cannot start the update helper.".to_owned())?
	};
	#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
	{
		let _ = (installation, marker, version);
		Err("In-app installation is unsupported on this platform.".into())
	}
	#[cfg(any(target_os = "macos", target_os = "linux", windows))]
	{
		for _ in 0..200 {
			if ready.is_file() {
				return Ok(Prepared { marker, child });
			}
			std::thread::sleep(std::time::Duration::from_millis(10));
		}
		let _ = child.kill();
		let _ = child.wait();
		Err("The update helper did not start. Melon Discord will remain open.".into())
	}
}

#[cfg(windows)]
fn powershell() -> Command {
	use std::os::windows::process::CommandExt;
	let root = std::env::var_os("SystemRoot")
		.map(PathBuf::from)
		.unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
	let mut command = Command::new(root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"));
	command.creation_flags(0x0800_0000);
	command
}

#[cfg(target_os = "macos")]
const MAC_HELPER: &str = r#"#!/bin/sh
set -eu
stage=$1
installed=$2
parent=$3
commit=$4
printf '%s\n' "$$" > "$stage/helper-ready"
while [ ! -f "$commit" ]; do
  if ! /bin/kill -0 "$parent" 2>/dev/null; then
    [ -f "$commit" ] && break
    exit 0
  fi
  /bin/sleep 1
done
count=0
while /bin/kill -0 "$parent" 2>/dev/null; do
  count=$((count + 1)); [ "$count" -lt 120 ] || exit 0
  /bin/sleep 1
done
[ -d "$installed" ] || exit 1
backup="$stage/previous.app"
if ! /bin/mv "$installed" "$backup"; then
  /usr/bin/open "$installed" || true
  exit 1
fi
trap '' HUP INT TERM
if ! /bin/mv "$stage/package/Melon Discord.app" "$installed"; then
  /bin/mv "$backup" "$installed"
  trap - HUP INT TERM
  /bin/rm -f "$stage/installed"
  /usr/bin/open "$installed" || true
  exit 1
fi
: > "$stage/installed"
trap - HUP INT TERM
/usr/bin/xattr -dr com.apple.quarantine "$installed" 2>/dev/null || true
if ! /usr/bin/open "$installed"; then
  /bin/mv "$installed" "$stage/failed.app"
  /bin/mv "$backup" "$installed"
  /bin/rm -f "$stage/installed"
  /bin/rm -rf "$stage/failed.app"
  /usr/bin/open "$installed" || true
  exit 1
fi
/bin/rm -rf "$stage"
"#;

#[cfg(target_os = "linux")]
const LINUX_HELPER: &str = include_str!("updater_linux.sh");

#[cfg(windows)]
const WINDOWS_HELPER: &str = r#"$ErrorActionPreference = 'Stop'
$stage = $PSScriptRoot
$plan = Get-Content -LiteralPath (Join-Path $stage 'plan.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$installation = [string]$plan.installation
$exeName = if ($plan.exe) { [string]$plan.exe } else { 'Melon Discord.exe' }
$exePath = Join-Path $installation $exeName
$ownerMarker = if ($plan.owner) { [string]$plan.owner } else { 'melon-updater-v1' }
function Move-WithRetry {
  param(
    [Parameter(Mandatory = $true)][string]$Source,
    [Parameter(Mandatory = $true)][string]$Destination
  )
  for ($attempt = 0; $attempt -lt 20; $attempt++) {
    try {
      Move-Item -LiteralPath $Source -Destination $Destination
      return
    } catch {
      if ($attempt -eq 19) { throw }
      Start-Sleep -Milliseconds 250
    }
  }
}
[IO.File]::WriteAllText((Join-Path $stage 'helper-ready'), [string]$PID)
while (!(Test-Path -LiteralPath $plan.marker)) {
  if (!(Get-Process -Id $plan.parent -ErrorAction SilentlyContinue)) {
    if (Test-Path -LiteralPath $plan.marker) { break }
    exit
  }
  Start-Sleep -Milliseconds 250
}
$process = Get-Process -Id $plan.parent -ErrorAction SilentlyContinue
if ($process -and !$process.WaitForExit(120000)) { exit }
$backup = Join-Path $stage 'previous'
[IO.Directory]::CreateDirectory($backup) | Out-Null
$moved = [Collections.Generic.List[string]]::new()
$replaced = [Collections.Generic.List[string]]::new()
try {
  foreach ($name in $plan.files) {
    $source = Join-Path (Join-Path $stage 'package') $name
    if (!(Test-Path -LiteralPath $source)) { continue }
    $target = Join-Path $installation $name
    if (Test-Path -LiteralPath $target) {
      Move-WithRetry -Source $target -Destination (Join-Path $backup $name)
      $moved.Add($name)
    }
    Move-WithRetry -Source $source -Destination $target
    $replaced.Add($name)
  }
  $uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Melon Discord'
  if ($plan.version -and (Test-Path -LiteralPath $uninstallKey)) {
    Set-ItemProperty -LiteralPath $uninstallKey -Name 'DisplayVersion' -Value ([string]$plan.version) -ErrorAction SilentlyContinue
  }
  Start-Process -FilePath $exePath -WorkingDirectory $installation
} catch {
  for ($i = $replaced.Count - 1; $i -ge 0; $i--) {
    $name = $replaced[$i]
    $target = Join-Path $installation $name
    if (Test-Path -LiteralPath $target) {
      Move-Item -LiteralPath $target -Destination (Join-Path (Join-Path $stage 'package') $name) -ErrorAction SilentlyContinue
    }
  }
  for ($i = $moved.Count - 1; $i -ge 0; $i--) {
    $name = $moved[$i]
    Move-Item -LiteralPath (Join-Path $backup $name) -Destination (Join-Path $installation $name) -ErrorAction SilentlyContinue
  }
  Start-Process -FilePath $exePath -WorkingDirectory $installation -ErrorAction SilentlyContinue
  exit 1
}
try {
  [IO.File]::WriteAllText((Join-Path $stage 'installed'), '')
} catch {
}
Get-ChildItem -LiteralPath $stage -Force |
  Where-Object { $_.Name -notin @('owner', 'installed') } |
  Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
$remaining = @(Get-ChildItem -LiteralPath $stage -Force |
  Where-Object { $_.Name -notin @('owner', 'installed') })
if ($remaining.Count -eq 0) {
  Remove-Item -LiteralPath (Join-Path $stage 'installed') -Force -ErrorAction SilentlyContinue
  if (Test-Path -LiteralPath (Join-Path $stage 'installed')) { exit 0 }
  Remove-Item -LiteralPath (Join-Path $stage 'owner') -Force -ErrorAction SilentlyContinue
  if (Test-Path -LiteralPath (Join-Path $stage 'owner')) { exit 0 }
  Remove-Item -LiteralPath $stage -Force -ErrorAction SilentlyContinue
  if (Test-Path -LiteralPath $stage) {
    [IO.File]::WriteAllText((Join-Path $stage 'owner'), $ownerMarker)
  }
}
"#;

#[cfg(any(test, feature = "demo"))]
pub(super) fn debug_check() -> Result<(), String> {
	let mut header = [0; 20];
	header[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
	header[8..11].copy_from_slice(b"AI\x02");
	header[16] = 2;
	header[18] = 62;
	if !appimage_header(&header) || appimage_header(&header[..19]) {
		return Err("AppImage header validation failed.".into());
	}
	header[18] = 183;
	if appimage_header(&header) {
		return Err("Wrong AppImage architecture accepted.".into());
	}

	for path in [
		"../escape",
		"/absolute",
		"C:/absolute",
		"a/../../b",
		"a\\b",
		"a/CON.txt",
		"a/file:stream",
		"a/file. ",
	] {
		if safe_path(path).is_ok() {
			return Err(format!("Archive path validation accepted {path}"));
		}
	}
	for valid in [
		"Melon Discord.exe",
		"WebView2Loader.dll",
		"libstdc++-6.dll",
		"libgcc_s_seh-1.dll",
		"libwinpthread-1.dll",
		"Melon Discord.app/Contents/MacOS/serein",
	] {
		if safe_path(valid).is_err() {
			return Err(format!("Valid archive path rejected: {valid}"));
		}
	}
	let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
	writer
		.start_file(
			"Melon Discord.app/Contents/MacOS/serein",
			zip::write::SimpleFileOptions::default(),
		)
		.map_err(|_| "Cannot create synthetic ZIP.")?;
	writer
		.write_all(b"synthetic")
		.map_err(|_| "Cannot create synthetic ZIP.")?;
	let mut archive = writer
		.finish()
		.map_err(|_| "Cannot finish synthetic ZIP.")?;
	let directory_start = preflight_zip(&mut archive)?;
	let reading_metadata = Arc::new(AtomicBool::new(true));
	let mut parsed = zip::ZipArchive::with_config(
		zip::read::Config {
			archive_offset: zip::read::ArchiveOffset::Known(0),
		},
		MetadataReader {
			file: archive.clone(),
			directory_start,
			reading_metadata: Arc::clone(&reading_metadata),
		},
	)
	.map_err(|_| "Guarded ZIP metadata failed.")?;
	reading_metadata.store(false, Ordering::Relaxed);
	let mut decoded = Vec::new();
	parsed
		.by_index(0)
		.map_err(|_| "Synthetic ZIP entry missing.")?
		.take(32)
		.read_to_end(&mut decoded)
		.map_err(|_| "Synthetic ZIP decoding failed.")?;
	if decoded != b"synthetic" {
		return Err("Guarded ZIP payload decoding failed.".into());
	}
	let mut bytes = archive.into_inner();
	let length = bytes.len();
	bytes[length - 12] = 0xff;
	bytes[length - 11] = 0xff;
	if preflight_zip(&mut std::io::Cursor::new(bytes)).is_ok() {
		return Err("Oversized ZIP directory accepted.".into());
	}

	#[cfg(windows)]
	{
		use std::os::windows::fs::OpenOptionsExt;

		let mut nonce = [0_u8; 8];
		getrandom::fill(&mut nonce).map_err(|_| "Cannot create cleanup check storage.")?;
		let directory = std::env::temp_dir().join(format!(
			"melon-update-cleanup-check-{:016x}",
			u64::from_ne_bytes(nonce)
		));
		fs::create_dir(&directory).map_err(|_| "Cannot create cleanup check storage.")?;
		fs::write(directory.join("owner"), UPDATE_OWNER_MARKER)
			.map_err(|_| "Cannot create cleanup ownership marker.")?;
		let locked = fs::OpenOptions::new()
			.write(true)
			.create_new(true)
			.share_mode(0)
			.open(directory.join("locked"))
			.map_err(|_| "Cannot create locked cleanup fixture.")?;
		let installed = fs::OpenOptions::new()
			.write(true)
			.create_new(true)
			.share_mode(0)
			.open(directory.join("installed"))
			.map_err(|_| "Cannot create locked installed marker.")?;
		cleanup(&directory);
		if !directory.join("owner").is_file() || !directory.join("locked").is_file() {
			return Err("Partial cleanup discarded its ownership marker.".into());
		}
		drop(locked);
		cleanup(&directory);
		if !directory.join("owner").is_file() || !directory.join("installed").is_file() {
			return Err("Locked installed marker discarded stage ownership.".into());
		}
		drop(installed);
		cleanup(&directory);
		if directory.exists() {
			return Err("Unlocked update storage was not cleaned.".into());
		}
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	#[test]
	fn guarded_zip_reader_and_archive_limits() {
		super::debug_check().unwrap();
	}

	#[test]
	fn codesign_identity_modes() {
		let developer_id = "Executable=/Applications/Melon Discord.app/Contents/MacOS/serein\nIdentifier=shop.melondev.melondiscord\nTeamIdentifier=ABCDE12345\n";
		let identity = super::parse_codesign_identity(developer_id).unwrap();
		assert_eq!(identity.identifier, "shop.melondev.melondiscord");
		assert!(
			matches!(identity.origin, super::MacOrigin::DeveloperId(ref team) if team == "ABCDE12345")
		);

		let ad_hoc =
			"Identifier=shop.melondev.melondiscord\nTeamIdentifier=not set\nSignature=adhoc\n";
		let identity = super::parse_codesign_identity(ad_hoc).unwrap();
		assert_eq!(identity.identifier, "shop.melondev.melondiscord");
		assert!(matches!(identity.origin, super::MacOrigin::AdHoc));

		let ad_hoc_flag = "Identifier=shop.melondev.melondiscord\nTeamIdentifier=not set\nCodeDirectory v=20400 size=1 flags=0x2(adhoc) hashes=3+3\n";
		assert!(matches!(
			super::parse_codesign_identity(ad_hoc_flag).unwrap().origin,
			super::MacOrigin::AdHoc
		));

		// Signed but unidentifiable, unsigned, and a 9-character team ID are all rejected.
		assert!(super::parse_codesign_identity("code object is not signed at all\n").is_err());
		assert!(super::parse_codesign_identity("").is_err());
		assert!(
			super::parse_codesign_identity(
				"Identifier=shop.melondev.melondiscord\nTeamIdentifier=ABCDE1234\n"
			)
			.is_err()
		);
	}

	#[test]
	fn macho_header_detection() {
		assert!(super::is_macho(&[
			0xcf, 0xfa, 0xed, 0xfe, 0x07, 0x00, 0x00, 0x01
		]));
		assert!(super::is_macho(&[
			0xce, 0xfa, 0xed, 0xfe, 0x06, 0x00, 0x00, 0x00
		]));
		assert!(super::is_macho(&[
			0xca, 0xfe, 0xba, 0xbe, 0x00, 0x00, 0x00, 0x02
		]));
		assert!(super::is_macho(&[
			0xca, 0xfe, 0xba, 0xbf, 0x00, 0x00, 0x00, 0x02
		]));
		assert!(!super::is_macho(b"MZ\x90\x00\x03\x00\x00\x00"));
		assert!(!super::is_macho(b"PK\x03\x04\x14\x00\x00\x00"));
		assert!(!super::is_macho(b"\xcf\xfa"));
		assert!(!super::is_macho(&[]));
	}

	#[test]
	fn mac_installation_path_accepts_applications_and_rejects_mounts() {
		use std::path::Path;

		assert_eq!(
			Some(std::path::PathBuf::from("/Applications/Melon Discord.app")),
			super::mac_installation_path(Path::new(
				"/Applications/Melon Discord.app/Contents/MacOS/serein"
			))
			.ok()
		);
		let home =
			std::env::temp_dir().join("Applications/Melon Discord.app/Contents/MacOS/serein");
		assert_eq!(
			Some(std::env::temp_dir().join("Applications/Melon Discord.app")),
			super::mac_installation_path(&home).ok()
		);
		for rejected in [
			"/Volumes/Melon/Melon Discord.app/Contents/MacOS/serein",
			"/volumes/Melon/Melon Discord.app/Contents/MacOS/serein",
			"/private/var/folders/xy/AppTranslocation/ABC123/d/Melon Discord.app/Contents/MacOS/serein",
			"/Applications/Melon Discord.app/Contents/MacOS/melon-discord",
			"/Applications/Melon Discord.app/MacOS/serein",
			"/Applications/Melon Discord.app/Contents/serein",
			"/Applications/Melon Discord/Contents/MacOS/serein",
		] {
			assert!(
				super::mac_installation_path(Path::new(rejected)).is_err(),
				"{rejected} was accepted"
			);
		}
	}

	#[cfg(windows)]
	#[test]
	fn windows_unpack_accepts_melon_payload_and_rejects_unexpected_files() {
		use std::io::Write;
		use std::sync::atomic::AtomicBool;

		let mut nonce = [0_u8; 8];
		getrandom::fill(&mut nonce).unwrap();
		let base = std::env::temp_dir().join(format!(
			"melon-update-unpack-test-{:016x}",
			u64::from_ne_bytes(nonce)
		));
		let write_zip = |dir: &std::path::Path, entries: &[(&str, &[u8])]| {
			std::fs::create_dir_all(dir).unwrap();
			let file = std::fs::File::create(dir.join("package.zip")).unwrap();
			let mut zip = zip::ZipWriter::new(file);
			for (name, bytes) in entries {
				zip.start_file(*name, zip::write::SimpleFileOptions::default())
					.unwrap();
				zip.write_all(bytes).unwrap();
			}
			zip.finish().unwrap();
		};
		let cancel = AtomicBool::new(false);

		// Valid Melon Windows payload (exe with space + 4 DLLs + notices + licenses).
		let valid_dir = base.join("valid");
		write_zip(
			&valid_dir,
			&[
				("Melon Discord.exe", b"MZ-melon"),
				("WebView2Loader.dll", b"wv2"),
				("libstdc++-6.dll", b"stdc++"),
				("libgcc_s_seh-1.dll", b"gcc"),
				("libwinpthread-1.dll", b"pthread"),
				("README.md", b"# Melon"),
				("LICENSE-MIT", b"MIT"),
				("LICENSE-APACHE", b"APACHE"),
				("THIRD_PARTY_NOTICES.md", b"notices"),
				("licenses/Inter-OFL.txt", b"OFL"),
			],
		);
		super::unpack(&valid_dir, &base, &cancel).unwrap();
		assert!(valid_dir.join("package/Melon Discord.exe").is_file());
		assert!(valid_dir.join("package/WebView2Loader.dll").is_file());
		assert!(valid_dir.join("package/libstdc++-6.dll").is_file());
		assert!(valid_dir.join("package/libgcc_s_seh-1.dll").is_file());
		assert!(valid_dir.join("package/libwinpthread-1.dll").is_file());
		assert!(!valid_dir.join("package.zip").exists());

		// Unexpected top-level entry must be rejected.
		let extra_dir = base.join("extra");
		write_zip(
			&extra_dir,
			&[
				("Melon Discord.exe", b"MZ-melon"),
				("THIRD_PARTY_NOTICES.md", b"notices"),
				("unexpected.dll", b"evil"),
			],
		);
		assert!(super::unpack(&extra_dir, &base, &cancel).is_err());

		// Old serein.exe payload without Melon Discord.exe must be rejected.
		let old_dir = base.join("old");
		write_zip(
			&old_dir,
			&[
				("serein.exe", b"MZ-old"),
				("THIRD_PARTY_NOTICES.md", b"notices"),
			],
		);
		assert!(super::unpack(&old_dir, &base, &cancel).is_err());

		assert!(!super::WINDOWS_HELPER.contains("serein.exe"));
		let _ = std::fs::remove_dir_all(&base);
	}

	#[cfg(target_os = "macos")]
	#[test]
	fn macos_unpack_writes_executable_bundle() {
		use std::io::Write;
		use std::os::unix::fs::PermissionsExt;
		use std::sync::atomic::AtomicBool;

		let mut nonce = [0_u8; 8];
		getrandom::fill(&mut nonce).unwrap();
		let base = std::env::temp_dir().join(format!(
			"melon-update-mac-unpack-{:016x}",
			u64::from_ne_bytes(nonce)
		));
		let write_zip = |dir: &std::path::Path, entries: &[(&str, &[u8], u32)]| {
			std::fs::create_dir_all(dir).unwrap();
			let file = std::fs::File::create(dir.join("package.zip")).unwrap();
			let mut zip = zip::ZipWriter::new(file);
			for (name, bytes, mode) in entries {
				zip.start_file(
					*name,
					zip::write::SimpleFileOptions::default().unix_permissions(*mode),
				)
				.unwrap();
				zip.write_all(bytes).unwrap();
			}
			zip.finish().unwrap();
		};
		let cancel = AtomicBool::new(false);
		let mode_of =
			|path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;

		let valid_dir = base.join("valid");
		write_zip(
			&valid_dir,
			&[
				(
					"Melon Discord.app/Contents/MacOS/serein",
					b"\xcf\xfa\xed\xfe\x07\x00\x00\x01",
					0o755,
				),
				("Melon Discord.app/Contents/Info.plist", b"<plist/>", 0o644),
				("README.md", b"# Melon", 0o644),
				("THIRD_PARTY_NOTICES.md", b"notices", 0o644),
				("licenses/Inter-OFL.txt", b"OFL", 0o644),
			],
		);
		let package = super::unpack_entries(&valid_dir, &cancel).unwrap();
		assert_eq!(package, valid_dir.join("package"));
		let executable = package.join("Melon Discord.app/Contents/MacOS/serein");
		assert_eq!(mode_of(&executable), 0o755);
		assert_eq!(
			mode_of(&package.join("Melon Discord.app/Contents/Info.plist")),
			0o644
		);

		// Unexpected top-level entries must be rejected on macOS too.
		for (name, entries) in [
			(
				"evil",
				vec![
					(
						"Melon Discord.app/Contents/MacOS/serein",
						b"macho".as_slice(),
					),
					("evil.txt", b"evil".as_slice()),
				],
			),
			(
				"windows-exe",
				vec![
					(
						"Melon Discord.app/Contents/MacOS/serein",
						b"macho".as_slice(),
					),
					("Melon Discord.exe", b"MZ".as_slice()),
				],
			),
		] {
			let directory = base.join(name);
			let entries: Vec<(&str, &[u8], u32)> = entries
				.into_iter()
				.map(|(name, bytes)| (name, bytes, 0o644))
				.collect();
			write_zip(&directory, &entries);
			assert!(
				super::unpack_entries(&directory, &cancel).is_err(),
				"{name} payload was accepted"
			);
		}
		let _ = std::fs::remove_dir_all(&base);
	}

	#[cfg(target_os = "macos")]
	#[test]
	fn macos_ad_hoc_bundle_accepts_its_update() {
		use std::process::Command;

		let mut nonce = [0_u8; 8];
		getrandom::fill(&mut nonce).unwrap();
		let base = std::env::temp_dir().join(format!(
			"melon-update-sign-test-{:016x}",
			u64::from_ne_bytes(nonce)
		));
		let bundle = |name: &str| {
			let app = base.join(name).join("Melon Discord.app");
			let macos = app.join("Contents/MacOS");
			std::fs::create_dir_all(&macos).unwrap();
			std::fs::write(
				app.join("Contents/Info.plist"),
				"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
				 <plist version=\"1.0\"><dict>\
				 <key>CFBundleIdentifier</key><string>shop.melondev.melondiscord</string>\
				 <key>CFBundleExecutable</key><string>serein</string>\
				 <key>CFBundlePackageType</key><string>APPL</string>\
				 </dict></plist>\n",
			)
			.unwrap();
			std::fs::copy("/bin/echo", macos.join("serein")).unwrap();
			let output = Command::new("/usr/bin/codesign")
				.args(["--force", "--sign", "-"])
				.arg(&app)
				.output()
				.unwrap();
			assert!(
				output.status.success(),
				"ad-hoc signing failed: {}",
				String::from_utf8_lossy(&output.stderr)
			);
			app
		};
		let installed = bundle("installed");
		let candidate = bundle("candidate");
		super::verify_mac(&candidate, &installed).unwrap();

		// Any change after signing must break the seal, ad-hoc or not.
		{
			use std::io::Write;
			let mut executable = std::fs::OpenOptions::new()
				.append(true)
				.open(candidate.join("Contents/MacOS/serein"))
				.unwrap();
			executable.write_all(b"tampered").unwrap();
		}
		assert!(super::verify_mac(&candidate, &installed).is_err());
		let _ = std::fs::remove_dir_all(&base);
	}
}
