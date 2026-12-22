//! Puts the app icon into the Windows executables.
use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu") {
        println!("cargo:warning=the executables get no icon: only the MinGW target is supported");
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let ico = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("assets/icon.ico");
    let script = out.join("icon.rc");
    std::fs::write(&script, format!("1 ICON \"{}\"\n", ico.display().to_string().replace('\\', "/"))).unwrap();
    let object = out.join("icon.o");
    let windres = env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
    let status = Command::new(&windres).arg(&script).args(["-O", "coff", "-o"]).arg(&object).status();
    assert!(status.is_ok_and(|s| s.success()), "{windres} could not compile the icon");
    println!("cargo:rustc-link-arg-bins={}", object.display());
}
