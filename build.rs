fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=devices.rc");
    println!("cargo:rerun-if-changed=assets/devices.ico");
    println!("cargo:rerun-if-changed=devices.manifest");
    let out = std::env::var("OUT_DIR").unwrap();
    let msvc = std::env::var("TARGET").unwrap().ends_with("msvc");
    let file = format!("{out}/devices.{}", if msvc { "res" } else { "o" });
    let status = if msvc {
        std::process::Command::new("rc.exe")
            .args(["/nologo", &format!("/fo{file}"), "devices.rc"])
            .status()
    } else {
        let native = std::env::var("HOST") == std::env::var("TARGET");
        let tool = std::env::var("WINDRES").unwrap_or_else(|_| {
            if native {
                "windres"
            } else {
                "x86_64-w64-mingw32-windres"
            }
            .into()
        });
        std::process::Command::new(tool)
            .args(["-i", "devices.rc", "-O", "coff", "-o", &file])
            .status()
    };
    assert!(status
        .expect("Install a Windows resource compiler (use Developer PowerShell for MSVC)")
        .success());
    println!("cargo:rustc-link-arg-bin=Devices={file}");
}
