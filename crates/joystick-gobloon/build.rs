fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon/Yawbreaker.ico");
    println!("cargo:rerun-if-env-changed=JOYSTICK_GOBLOON_VERSION");
    let version = version();
    // Read by `VERSION` in main.rs.
    println!("cargo:rustc-env=JOYSTICK_GOBLOON_VERSION={version}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icon/Yawbreaker.ico");
        // Version info shown by Explorer and Task Manager: the product name, never the
        // crate name.
        res.set("ProductName", "Yawbreaker")
            .set("FileDescription", "Yawbreaker")
            .set("InternalName", "Yawbreaker")
            .set("OriginalFilename", "Yawbreaker.exe")
            .set(
                "LegalCopyright",
                "Based on Joystick Gobloon, Copyright (c) 2026 Denis Ibragimov. GNU GPL 3.",
            )
            .set("ProductVersion", &version);
        res.compile().expect("failed to embed Windows resources");
    }
}

// `version()`: shared with SystemGobloon, whose version must match.
include!("version.rs");
