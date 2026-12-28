//! Embed the lumo icon and version metadata into Windows executables.

fn main() {
    println!("cargo:rerun-if-changed=assets/logo.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let numeric = {
        let mut parts: Vec<&str> = version.split('.').collect();
        while parts.len() < 4 {
            parts.push("0");
        }
        parts[..4].join(".")
    };

    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/logo.ico");
    res.set("ProductName", "lumo");
    res.set("FileDescription", "lumo image viewer");
    res.set("ProductVersion", &version);
    res.set("FileVersion", &numeric);
    res.set("OriginalFilename", "lumo.exe");
    res.set("InternalName", "lumo");
    res.set("LegalCopyright", "Copyright (c) 2026 alphaq0099");
    res.set_language(0x0409); // en-US
    if let Err(e) = res.compile() {
        panic!("failed to compile Windows resources (icon/version): {e}");
    }
}
