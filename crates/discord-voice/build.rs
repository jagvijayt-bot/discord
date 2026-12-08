fn main() {
	if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
		// Dependency link-args do not propagate to this crate's test executables.
		println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
		add_macos_swift_link_search();
	}
}

fn add_macos_swift_link_search() {
	use std::{path::PathBuf, process::Command};

	let mut candidates: Vec<PathBuf> = Vec::new();
	if let Ok(output) = Command::new("xcode-select").arg("-p").output()
		&& output.status.success()
	{
		let dev_dir = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
		candidates.push(dev_dir.join("usr/lib/swift/macosx"));
		candidates.push(dev_dir.join("Toolchains/XcodeDefault.xctoolchain/usr/lib/swift/macosx"));
	}
	candidates.push(PathBuf::from(
		"/Library/Developer/CommandLineTools/usr/lib/swift/macosx",
	));
	candidates.push(PathBuf::from(
		"/Applications/Xcode.app/Contents/Developer/Toolchains/XcodeDefault.xctoolchain/usr/lib/swift/macosx",
	));

	for path in candidates {
		if path.is_dir() {
			println!("cargo:rustc-link-search=native={}", path.display());
			break;
		}
	}
}
