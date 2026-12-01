//! Puts the app icon and the version into the Windows .exe, so Explorer,
//! shortcuts and the taskbar show the Orbit icon instead of a blank one.

#[path = "src/icon.rs"]
mod icon;

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=src/icon.rs");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    std::fs::write(out.join("orbit.ico"), icon::ico()).expect("write the icon");
    let devkit = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/w64devkit/bin");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") && devkit.join("windres.exe").is_file() {
        gnu_resource(&out, &devkit);
    } else {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon(out.join("orbit.ico").to_str().expect("icon path"))
            .set("ProductName", "Orbit Reader")
            .set("FileDescription", "Orbit Reader")
            .set("OriginalFilename", "Orbit Reader.exe");
        resource.compile().expect("compile the Windows resources");
    }
}

/// The project's own GNU toolchain: windres is run inside OUT_DIR with plain
/// file names, as its preprocessor breaks on paths with spaces.
fn gnu_resource(out: &Path, devkit: &Path) {
    let version = std::env::var("CARGO_PKG_VERSION").expect("version");
    let numbers: Vec<&str> = version.split(['.', '-']).take(3).collect();
    let comma = format!("{},0", numbers.join(","));
    let rc = format!(
        "#pragma code_page(65001)\n\
         1 ICON \"orbit.ico\"\n\
         1 VERSIONINFO\nFILEVERSION {comma}\nPRODUCTVERSION {comma}\nFILEOS 0x40004\nFILETYPE 0x1\n{{\n\
         BLOCK \"StringFileInfo\"\n{{\nBLOCK \"000004b0\"\n{{\n\
         VALUE \"FileDescription\", \"Orbit Reader\"\n\
         VALUE \"ProductName\", \"Orbit Reader\"\n\
         VALUE \"OriginalFilename\", \"Orbit Reader.exe\"\n\
         VALUE \"FileVersion\", \"{version}\"\n\
         VALUE \"ProductVersion\", \"{version}\"\n}}\n}}\n\
         BLOCK \"VarFileInfo\" {{\nVALUE \"Translation\", 0x0, 0x04b0\n}}\n}}\n"
    );
    std::fs::write(out.join("orbit.rc"), rc).expect("write the resource script");
    let path = format!("{};{}", devkit.display(), std::env::var("PATH").unwrap_or_default());
    let status = Command::new(devkit.join("windres.exe"))
        .current_dir(out)
        .env("PATH", path)
        .args(["orbit.rc", "-O", "coff", "-o", "orbit-res.o"])
        .status()
        .expect("run windres");
    assert!(status.success(), "windres failed");
    println!("cargo:rustc-link-arg-bins={}", out.join("orbit-res.o").display());
}
