fn main() {
    println!("cargo:rerun-if-changed=src/player.m");
    cc::Build::new()
        .file("src/player.m")
        .flag("-fobjc-arc")
        .flag("-Wno-deprecated-declarations")
        .flag("-mmacosx-version-min=11.0")
        .compile("player");
    for name in [
        "AppKit",
        "AVFoundation",
        "CoreMedia",
        "OpenGL",
        "QuartzCore",
        "WebKit",
    ] {
        println!("cargo:rustc-link-lib=framework={name}");
    }
    tauri_build::build();
}
