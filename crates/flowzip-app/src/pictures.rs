//! A small picture of a finished film or photo, for the list. A Mac's Quick Look makes it, elsewhere
//! ffmpeg once it is there. Without one, the list shows the file's icon.

use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use base64::Engine as _;

/// As wide as a picture is, in pixels: twice what is shown.
const WIDTH: u32 = 560;
/// One that takes longer isn't worth it.
const LONGEST: Duration = Duration::from_secs(12);
const FILMS: &str = "mp4 m4v mov mkv webm avi wmv mpg mpeg ts m2ts flv 3gp ogv";
const PHOTOS: &str = "jpg jpeg png gif webp bmp tif tiff heic avif";

/// What there can be a picture of; for a film, how many seconds in.
fn at(path: &Path) -> Option<u32> {
    let end = path.extension()?.to_str()?.to_lowercase();
    let is = |all: &str| all.split(' ').any(|e| e == end);
    is(FILMS).then_some(8).or(is(PHOTOS).then_some(0))
}

/// The picture of the file `path` as a `data:` address, made if it wasn't yet. `ffmpeg`: where it is.
pub fn of(path: &Path, ffmpeg: Option<PathBuf>) -> Option<String> {
    let at = at(path)?;
    let facts = path.metadata().ok().filter(|m| m.is_file())?;
    let mut name = std::hash::DefaultHasher::new();
    (path, facts.len(), facts.modified().ok()).hash(&mut name);
    let dir = std::env::temp_dir().join("flowzip-pictures");
    let kept = dir.join(format!("{:016x}", name.finish()));
    let bytes = std::fs::read(&kept).ok().or_else(|| {
        std::fs::create_dir_all(&dir).ok()?;
        let bytes = quick_look(path, &kept).or_else(|| frame(&ffmpeg?, path, at, &kept))?;
        let _ = std::fs::write(&kept, &bytes);
        Some(bytes)
    })?;
    let kind = if bytes.starts_with(b"\x89PNG") {
        "png"
    } else {
        "jpeg"
    };
    let bytes = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:image/{kind};base64,{bytes}"))
}

#[cfg(target_os = "macos")]
fn quick_look(path: &Path, kept: &Path) -> Option<Vec<u8>> {
    let dir = kept.with_extension("look");
    std::fs::create_dir_all(&dir).ok()?;
    let mut look = Command::new("/usr/bin/qlmanage");
    look.args(["-t", "-s", &WIDTH.to_string(), "-o"]).arg(&dir);
    look.arg(path);
    let made = finish(look).then(|| std::fs::read_dir(&dir).ok()?.next()?.ok());
    let bytes = made.flatten().and_then(|f| std::fs::read(f.path()).ok());
    let _ = std::fs::remove_dir_all(dir);
    bytes
}

#[cfg(not(target_os = "macos"))]
fn quick_look(_: &Path, _: &Path) -> Option<Vec<u8>> {
    None
}

/// The film's picture `at` seconds, or its first if it is shorter.
fn frame(ffmpeg: &Path, path: &Path, at: u32, kept: &Path) -> Option<Vec<u8>> {
    let to = kept.with_extension("jpg");
    let bytes = [at, 0].into_iter().find_map(|at| {
        let mut make = Command::new(ffmpeg);
        make.args(["-v", "error", "-y", "-ss", &at.to_string(), "-i"]);
        make.arg(path);
        make.args(["-frames:v", "1", "-vf", &format!("scale={WIDTH}:-2")]);
        make.arg(&to);
        let bytes = finish(make).then(|| std::fs::read(&to).ok()).flatten();
        bytes.filter(|b| !b.is_empty())
    });
    let _ = std::fs::remove_file(to);
    bytes
}

/// Run it to its end. Whether it went well, and in time.
fn finish(mut command: Command) -> bool {
    command.stdin(Stdio::null());
    command.stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        const NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(&mut command, NO_WINDOW);
    }
    let Ok(mut child) = command.spawn() else {
        return false;
    };
    let began = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if began.elapsed() < LONGEST => {
                std::thread::sleep(Duration::from_millis(30));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_films_and_photos_have_one() {
        assert_eq!(at(Path::new("/a/Film.MKV")), Some(8));
        assert_eq!(at(Path::new("/a/photo.jpg")), Some(0));
        assert_eq!(at(Path::new("/a/song.mp3")), None);
        assert_eq!(at(Path::new("/a/folder")), None);
        assert_eq!(of(Path::new("/not/there.mp4"), None), None);
    }

    /// A photo of one colour, as Quick Look sees it.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_mac_makes_one() {
        let dir = std::env::temp_dir().join(format!("flowzip-picture-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let photo = dir.join("photo.png");
        std::fs::copy(
            concat!(env!("CARGO_MANIFEST_DIR"), "/icons/128x128.png"),
            &photo,
        )
        .unwrap();
        // Not where nobody is logged in to the screen: Quick Look isn't there then.
        if let Some(made) = of(&photo, None) {
            assert!(made.starts_with("data:image/png;base64,"), "{made:.40}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
