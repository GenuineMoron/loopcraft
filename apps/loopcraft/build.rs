//! Windows only: embed the app icon and version info (VERSIONINFO) into `loopcraft.exe`.
//!
//! On every other target this does nothing. A missing resource compiler is a warning, so a
//! cross-compile from macOS or Linux still links, unless `LOOPCRAFT_REQUIRE_WINRES=1` turns it
//! into an error (the release build sets it, `packaging/windows/package.ps1`).

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/app-icon/loopcraft.ico");
    println!("cargo:rerun-if-env-changed=LOOPCRAFT_REQUIRE_WINRES");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../../assets/app-icon/loopcraft.ico")
        .set("ProductName", "LoopCraft")
        .set("FileDescription", "LoopCraft music workstation")
        .set("CompanyName", "Learning Machines LLC")
        .set("LegalCopyright", "Copyright (c) 2026 ArtCraft Team and the LoopCraft contributors. MIT OR Apache-2.0.")
        .set("OriginalFilename", "loopcraft.exe")
        .set("InternalName", "loopcraft");
    if let Err(e) = res.compile() {
        if std::env::var_os("LOOPCRAFT_REQUIRE_WINRES").is_some() {
            eprintln!("embedding Windows resources failed: {e}");
            std::process::exit(1);
        }
        println!("cargo:warning=loopcraft.exe built without icon/version resources: {e}");
    }
}
