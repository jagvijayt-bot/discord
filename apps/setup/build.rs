use std::{path::PathBuf, process::Command};

fn main() {
	// The NSIS installer this window wraps. Without it the build is a preview that installs nothing.
	println!("cargo:rerun-if-env-changed=MELON_SETUP_PAYLOAD");
	let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
	let payload = out.join("payload.exe");
	match std::env::var_os("MELON_SETUP_PAYLOAD") {
		Some(source) => {
			println!(
				"cargo:rerun-if-changed={}",
				PathBuf::from(&source).display()
			);
			std::fs::copy(&source, &payload).expect("copy MELON_SETUP_PAYLOAD");
		}
		None => std::fs::write(&payload, []).unwrap(),
	}

	if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
		windows_icon(&out);
	}
}

// Same resource step as apps/desktop/build.rs, with the Melon icon.
fn windows_icon(out: &std::path::Path) {
	println!("cargo:rerun-if-changed=../../packaging/windows/Melon.ico");
	println!("cargo:rerun-if-changed=../../packaging/windows/melon-setup.rc");
	let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
		.join("../../packaging/windows");
	let (mut compiler, resource) = if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
	{
		let host = std::env::var("HOST").unwrap();
		let sdk = find_msvc_tools::find_windows_sdk(host.split('-').next().unwrap())
			.expect("Windows SDK is required to embed the setup icon");
		let rc = sdk
			.path()
			.map(|path| path.join("rc.exe"))
			.find(|path| path.is_file())
			.expect("Windows SDK rc.exe");
		let resource = out.join("melon-setup.res");
		let mut compiler = Command::new(rc);
		compiler
			.arg("/nologo")
			.arg("/fo")
			.arg(&resource)
			.arg("melon-setup.rc");
		(compiler, resource)
	} else {
		let resource = out.join("melon-setup-icon.o");
		let mut compiler = Command::new("windres");
		compiler.args(["-i", "melon-setup.rc", "-o"]).arg(&resource);
		(compiler, resource)
	};
	assert!(
		compiler
			.current_dir(root)
			.status()
			.expect("run icon resource compiler")
			.success(),
		"setup icon resource compilation failed"
	);
	println!(
		"cargo:rustc-link-arg-bin=melon-setup={}",
		resource.display()
	);
}
