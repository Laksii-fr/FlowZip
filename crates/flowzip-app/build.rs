//! Besides Tauri's part: the browser extension as it is loaded unpacked, put into the program
//! (`src/extension.rs`). The same as extension/build.py's `chromium` folder.

use std::path::{Path, PathBuf};

include!("src/filetypes.rs");

/// The player's picture (`src/player.rs`).
fn player() {
    println!("cargo:rerun-if-changed=src/player.m");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    cc::Build::new()
        .file("src/player.m")
        .flag("-fobjc-arc")
        .flag("-Wno-deprecated-declarations")
        .flag("-mmacosx-version-min=11.0")
        .compile("player");
    let frameworks = [
        "AppKit",
        "AVFoundation",
        "CoreMedia",
        "OpenGL",
        "QuartzCore",
        "WebKit",
    ];
    for name in frameworks {
        println!("cargo:rustc-link-lib=framework={name}");
    }
    // The libraries in the app find each other there.
    println!("cargo:rustc-link-arg-bins=-Wl,-rpath,@executable_path/../Frameworks");
}

fn main() {
    player();
    // The icons of archives, videos and songs in Windows' File Explorer, beside the program's own.
    let icons = Path::new(env!("CARGO_MANIFEST_DIR")).join("icons/files");
    println!("cargo:rerun-if-changed={}", icons.display());
    println!("cargo:rerun-if-changed=src/filetypes.rs");
    let mut windows = tauri_build::WindowsAttributes::new();
    let types = FILE_TYPES.iter().map(|t| (t.0, t.2));
    let others = [
        ("archive", ARCHIVE_ICON),
        ("torrent", TORRENT_ICON),
        ("video", VIDEO_ICON),
        ("music", MUSIC_ICON),
    ];
    for (name, number) in types.chain(others) {
        let file = icons.join(format!("{name}.ico"));
        let file = file.display().to_string().replace('\\', "/");
        windows = windows.append_rc_content(format!("{number} ICON \"{file}\"\n"));
    }
    let attributes = tauri_build::Attributes::new().windows_attributes(windows);
    tauri_build::try_build(attributes).expect("Tauri's part of the build");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../extension");
    println!("cargo:rerun-if-changed={}", root.join("src").display());
    println!(
        "cargo:rerun-if-changed={}",
        root.join("manifest.json").display()
    );
    let read = |name: &str| std::fs::read_to_string(root.join(name)).expect(name);
    let mut manifest: serde_json::Value = serde_json::from_str(&read("manifest.json")).unwrap();
    manifest["version"] = env!("CARGO_PKG_VERSION").into();
    manifest["minimum_chrome_version"] = "116".into();
    manifest["key"] = read("unpacked-key.txt").trim().into();
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("manifest.json"), format!("{manifest:#}\n")).unwrap();

    let src = root.join("src").canonicalize().unwrap();
    let (mut todo, mut files) = (vec![src.clone()], Vec::new());
    while let Some(dir) = todo.pop() {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let hidden = e.file_name().to_string_lossy().starts_with('.');
            match e.path() {
                _ if hidden => {}
                p if p.is_dir() => todo.push(p),
                p => files.push(p),
            }
        }
    }
    files.sort();
    let mut list = String::from("&[\n");
    for path in files {
        let parts = path.strip_prefix(&src).unwrap().iter();
        let name: Vec<_> = parts.map(|p| p.to_string_lossy()).collect();
        let name = name.join("/");
        list += &format!("    ({name:?}, include_bytes!({path:?})),\n");
    }
    list += "    (\"manifest.json\", include_bytes!(concat!(env!(\"OUT_DIR\"), \"/manifest.json\"))),\n]";
    std::fs::write(out.join("extension.rs"), list).unwrap();
}
