//! A video or a song made into another: its sound as an MP3, a smaller one to send, or a part cut out
//! of it. ffmpeg does it, which comes with the tools for videos.

use std::io::{BufRead as _, BufReader, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use flowzip_tools::part::encoders;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "what")]
pub enum Make {
    /// Its sound alone.
    Mp3,
    /// Its shorter side at most so many dots, and pressed harder.
    Small { height: u32 },
    /// From one second to another. It isn't pressed again, so it begins at the nearest whole picture
    /// before.
    Part { from: f64, to: f64 },
}

impl Make {
    /// What the file made of `from` is called.
    pub fn name(self, from: &Path) -> String {
        let stem = from.file_stem().unwrap_or_default().to_string_lossy();
        let end = from.extension().unwrap_or_default().to_string_lossy();
        match self {
            Make::Mp3 => format!("{stem}.mp3"),
            Make::Small { height } => format!("{stem} ({height}p).mp4"),
            Make::Part { .. } => format!("{stem} (part).{end}"),
        }
    }

    fn args(self, from: &Path, to: &Path, film: &Film, has: &[String]) -> Vec<std::ffi::OsString> {
        let mut args: Vec<std::ffi::OsString> = Vec::new();
        let mut add = |all: &[&str]| args.extend(all.iter().map(Into::into));
        add(&["-hide_banner", "-nostdin", "-y", "-progress", "pipe:1"]);
        if let Make::Part { from, to } = self {
            add(&["-ss", &format!("{from:.3}"), "-to", &format!("{to:.3}")]);
        }
        args.push("-i".into());
        args.push(from.into());
        let mut add = |all: &[&str]| args.extend(all.iter().map(Into::into));
        match self {
            Make::Mp3 => add(&["-vn", "-map", "0:a:0", "-c:a", "libmp3lame", "-q:a", "2"]),
            Make::Small { height } => {
                // Of a film that stands upright, as from a phone, it is the width that counts. Both
                // sides are even, as players want it.
                let most = |side: &str| format!("trunc(min({height},{side})/2)*2");
                let size = format!(
                    "scale='if(gt(ih,iw),{},-2)':'if(gt(ih,iw),-2,{})'",
                    most("iw"),
                    most("ih")
                );
                add(&["-map", "0:v:0", "-map", "0:a:0?", "-vf", &size]);
                let has = |e: &str| has.iter().any(|x| x == e);
                if has("libx264") {
                    add(&["-c:v", "libx264", "-preset", "fast", "-crf", "28"]);
                } else if has("libopenh264") {
                    // The one FlowZip fetches. It goes by a rate, not by how good it is to look.
                    let rate = film.rate(height);
                    let (rate, most) = (format!("{rate}k"), format!("{}k", rate * 2));
                    add(&["-c:v", "libopenh264", "-rc_mode", "bitrate", "-b:v", &rate]);
                    add(&["-maxrate", &most, "-bufsize", &most, "-g", "250"]);
                } else {
                    add(&["-c:v", "mpeg4", "-q:v", "6"]);
                }
                add(&["-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k"]);
                add(&["-movflags", "+faststart"]);
            }
            Make::Part { .. } => {
                add(&["-map", "0", "-c", "copy", "-avoid_negative_ts", "make_zero"])
            }
        }
        args.push(to.into());
        args
    }
}

/// What ffmpeg says of a film, as far as it does.
#[derive(Debug, Default, PartialEq)]
struct Film {
    width: f64,
    height: f64,
    /// Pictures in a second.
    fps: f64,
    /// Of all of it, in kbit/s.
    kbps: f64,
}

impl Film {
    /// Read from ffmpeg's `Duration: 00:10:00.00, start: 0.0, bitrate: 5120 kb/s` and
    /// `Stream #0:0: Video: h264 (High), yuv420p, 1920x1080 [SAR 1:1 DAR 16:9], 4900 kb/s, 30 fps`.
    fn read(said: &str) -> Film {
        let mut film = Film::default();
        let number = |text: &str| text.trim().parse::<f64>().ok();
        for line in said.lines() {
            if let Some((_, rate)) = line.split_once("bitrate: ") {
                film.kbps = rate.split(' ').next().and_then(number).unwrap_or(0.0);
            }
            if film.width == 0.0
                && let Some((_, picture)) = line.split_once("Video: ")
            {
                for part in picture.split(',') {
                    let part = part.trim();
                    let size = part.split(' ').next().and_then(|s| s.split_once('x'));
                    if let Some((w, h)) = size.and_then(|(w, h)| number(w).zip(number(h))) {
                        (film.width, film.height) = (w, h);
                    }
                    if let Some(fps) = part.strip_suffix(" fps").and_then(number) {
                        film.fps = fps;
                    }
                }
            }
        }
        film
    }

    fn of(ffmpeg: &Path, path: &Path) -> Film {
        let mut command = Command::new(ffmpeg);
        command.args(["-hide_banner", "-nostdin", "-i"]).arg(path);
        command.stdin(Stdio::null());
        quietly(&mut command);
        // Without anything to make of it, it says what it is and that it is done.
        let said = command.output().map(|o| o.stderr).unwrap_or_default();
        Film::read(&String::from_utf8_lossy(&said))
    }

    /// The kbit/s its picture is to have when its shorter side is at most `height`: 2500 at 720p, more or less as it has
    /// more or fewer dots, and never as much as now.
    fn rate(&self, height: u32) -> u32 {
        let (short, long) = match self.height > 0.0 {
            true => (self.width.min(self.height), self.width.max(self.height)),
            false => (9.0, 16.0),
        };
        let high = match self.height > 0.0 {
            true => short.min(height.into()),
            false => height.into(),
        };
        let wide = long * high / short;
        let rate = 2500.0 * (wide * high) / (1280.0 * 720.0);
        let rate = if self.fps > 40.0 { rate * 1.4 } else { rate };
        let most = match self.kbps > 0.0 {
            true => self.kbps * 0.7 - 128.0,
            false => f64::INFINITY,
        };
        rate.min(most).max(150.0) as u32
    }
}

/// No window of its own for `command`.
fn quietly(command: &mut Command) {
    #[cfg(windows)]
    {
        const NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(command, NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

#[derive(Clone, Debug, PartialEq)]
pub enum End {
    Done,
    Stopped,
    Failed(String),
}

#[derive(Default)]
struct Shared {
    /// Thousandths.
    far: AtomicU64,
    stop: AtomicBool,
    child: Mutex<Option<Child>>,
    end: Mutex<Option<End>>,
}

pub struct Converting(Arc<Shared>);

/// The unfinished file, beside where it is to be; it ends as that does, as ffmpeg goes by that.
pub fn part(to: &Path) -> PathBuf {
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    to.with_file_name(format!(".fzp-part-{name}"))
}

/// Seconds, of `00:01:02.50`.
fn seconds(text: &str) -> Option<f64> {
    let mut all = text.trim().split(':').map(|p| p.parse::<f64>().ok());
    let (h, m, s) = (all.next()??, all.next()??, all.next()??);
    Some(h * 3600.0 + m * 60.0 + s)
}

impl Converting {
    pub fn start(ffmpeg: PathBuf, from: PathBuf, to: PathBuf, make: Make) -> Converting {
        let shared = Arc::new(Shared::default());
        let s = shared.clone();
        std::thread::spawn(move || {
            let part = part(&to);
            let out = run(&ffmpeg, &from, &part, make, &s).and_then(|()| {
                if to.exists() {
                    return Err(format!("{} is there already", to.display()));
                }
                std::fs::rename(&part, &to).map_err(|e| e.to_string())
            });
            let end = match out {
                Ok(()) => End::Done,
                Err(why) => {
                    let _ = std::fs::remove_file(&part);
                    match s.stop.load(Relaxed) {
                        true => End::Stopped,
                        false => End::Failed(why),
                    }
                }
            };
            *s.end.lock().unwrap_or_else(|e| e.into_inner()) = Some(end);
        });
        Converting(shared)
    }

    pub fn stop(&self) {
        self.0.stop.store(true, Relaxed);
        if let Some(child) = self
            .0
            .child
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_mut()
        {
            let _ = child.kill();
        }
    }

    /// From 0 to 1000.
    pub fn far(&self) -> u64 {
        self.0.far.load(Relaxed)
    }

    pub fn end(&self) -> Option<End> {
        self.0.end.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

fn run(ffmpeg: &Path, from: &Path, to: &Path, make: Make, shared: &Shared) -> Result<(), String> {
    if !from.is_file() {
        return Err("the file was moved or deleted".into());
    }
    let mut command = Command::new(ffmpeg);
    let (film, has) = match make {
        Make::Small { .. } => (Film::of(ffmpeg, from), encoders(ffmpeg)),
        _ => Default::default(),
    };
    if shared.stop.load(Relaxed) {
        return Err("stopped".into());
    }
    command.args(make.args(from, to, &film, &has));
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    quietly(&mut command);
    let mut child = command
        .spawn()
        .map_err(|e| format!("ffmpeg can't be started: {e}"))?;
    let (out, err) = (child.stdout.take(), child.stderr.take());
    *shared.child.lock().unwrap_or_else(|e| e.into_inner()) = Some(child);
    let length = Arc::new(Mutex::new(None::<f64>));
    let told = length.clone();
    // It says how long the file is, and at the end what was wrong.
    let words = std::thread::spawn(move || {
        let mut last = Vec::new();
        for line in BufReader::new(err.expect("piped"))
            .lines()
            .map_while(Result::ok)
        {
            if let Some((_, rest)) = line.split_once("Duration: ") {
                let at = rest.split(',').next().and_then(seconds);
                let mut told = told.lock().unwrap_or_else(|e| e.into_inner());
                *told = told.or(at);
            }
            last.push(line);
            if last.len() > 20 {
                last.remove(0);
            }
        }
        last
    });
    let mut out = BufReader::new(out.expect("piped"));
    let mut line = String::new();
    while out.by_ref().read_line(&mut line).is_ok_and(|n| n > 0) {
        if let Some(at) = line.strip_prefix("out_time=").and_then(seconds) {
            let all = match make {
                Make::Part { from, to } => Some(to - from),
                _ => *length.lock().unwrap_or_else(|e| e.into_inner()),
            };
            if let Some(all) = all.filter(|a| *a > 0.0) {
                shared
                    .far
                    .store((at / all * 1000.0).clamp(0.0, 999.0) as u64, Relaxed);
            }
        }
        line.clear();
        if shared.stop.load(Relaxed) {
            break;
        }
    }
    let child = shared
        .child
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    let mut child = child.ok_or("it was stopped")?;
    if shared.stop.load(Relaxed) {
        let _ = child.kill();
    }
    let ended = child.wait().map_err(|e| e.to_string())?;
    let last = words.join().unwrap_or_default();
    if shared.stop.load(Relaxed) {
        return Err("stopped".into());
    }
    if !ended.success() || !to.metadata().is_ok_and(|m| m.len() > 0) {
        let has = |what: &str| last.iter().any(|l| l.contains(what));
        return Err(match () {
            () if has("matches no streams") => "there is no sound in it".into(),
            () if has("No space left") => "not enough disk space".into(),
            () => last
                .last()
                .cloned()
                .unwrap_or_else(|| "ffmpeg couldn't do it".into()),
        });
    }
    shared.far.store(1000, Relaxed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ffmpeg() -> Option<PathBuf> {
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path)
            .map(|d| d.join("ffmpeg"))
            .find(|p| p.is_file())
    }

    fn made(ffmpeg: &Path, from: &Path, make: Make) -> (PathBuf, End) {
        let to = from.with_file_name(make.name(from));
        let c = Converting::start(ffmpeg.into(), from.into(), to.clone(), make);
        loop {
            if let Some(end) = c.end() {
                return (to, end);
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    #[test]
    fn a_smaller_film_is_made_with_what_the_ffmpeg_has_and_is_smaller() {
        let said = "  Duration: 00:10:00.00, start: 0.000000, bitrate: 8128 kb/s
  Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(tv, bt709), 1920x1080 [SAR 1:1 DAR 16:9], 8000 kb/s, 30 fps, 30 tbr, 15360 tbn (default)
  Stream #0:1[0x2](und): Audio: aac (LC) (mp4a / 0x6134706D), 48000 Hz, stereo, fltp, 128 kb/s (default)";
        let film = Film::read(said);
        let want = Film {
            width: 1920.0,
            height: 1080.0,
            fps: 30.0,
            kbps: 8128.0,
        };
        assert_eq!(film, want);
        assert_eq!((film.rate(720), film.rate(480)), (2500, 1111));
        // It isn't made larger than it is, nor as heavy.
        let light = Film {
            kbps: 1500.0,
            ..want
        };
        assert_eq!(light.rate(1080), 922);
        assert_eq!(Film::default().rate(720), 2500);
        let upright = Film {
            width: 1080.0,
            height: 1920.0,
            ..Film::read(said)
        };
        assert_eq!(upright.rate(720), 2500);

        let args = |has: &[&str]| {
            let has: Vec<_> = has.iter().map(|e| e.to_string()).collect();
            let (from, to) = (Path::new("a.mkv"), Path::new("b.mp4"));
            let all = Make::Small { height: 720 }.args(from, to, &film, &has);
            let all: Vec<_> = all.iter().map(|a| a.to_string_lossy()).collect();
            all.join(" ")
        };
        let own = args(&["libopenh264", "mpeg4", "aac"]);
        assert!(own.contains("-c:v libopenh264 -rc_mode bitrate -b:v 2500k -maxrate 5000k"));
        assert!(!own.contains("-preset") && !own.contains("-crf"), "{own}");
        assert!(args(&["libopenh264", "libx264"]).contains("-c:v libx264 -preset fast -crf 28"));
        assert!(args(&[]).contains("-c:v mpeg4"));
    }

    #[test]
    fn a_film_is_made_into_others() {
        // Only where there is one: on this computer, not on every other.
        let Some(ffmpeg) = ffmpeg() else { return };
        let tmp = tempfile::tempdir().unwrap();
        let film = tmp.path().join("a film.mkv");
        let input = [
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=640x480:rate=10",
            "-f",
            "lavfi",
            "-i",
            "sine",
            "-t",
            "20",
            "-c:v",
            "mpeg4",
            "-g",
            "10",
        ];
        assert!(
            Command::new(&ffmpeg)
                .args(input)
                .arg(&film)
                .status()
                .unwrap()
                .success()
        );
        let length = |path: &Path| {
            let said = Command::new(&ffmpeg)
                .arg("-i")
                .arg(path)
                .output()
                .unwrap()
                .stderr;
            let said = String::from_utf8_lossy(&said).into_owned();
            let at = said
                .split_once("Duration: ")
                .unwrap()
                .1
                .split(',')
                .next()
                .and_then(seconds);
            (at.unwrap(), said)
        };
        let (mp3, end) = made(&ffmpeg, &film, Make::Mp3);
        assert_eq!(
            (mp3.file_name().unwrap().to_str(), end),
            (Some("a film.mp3"), End::Done)
        );
        assert!((length(&mp3).0 - 20.0).abs() < 0.3);
        let (small, end) = made(&ffmpeg, &film, Make::Small { height: 240 });
        assert_eq!(end, End::Done);
        assert!(length(&small).1.contains("320x240"));
        let (cut, end) = made(&ffmpeg, &film, Make::Part { from: 5.0, to: 9.0 });
        assert_eq!(end, End::Done);
        assert!((length(&cut).0 - 4.0).abs() < 1.1, "{}", length(&cut).0);
        // Not over what is there; and what is no film is said to be none.
        assert!(
            matches!(made(&ffmpeg, &film, Make::Mp3).1, End::Failed(w) if w.contains("already"))
        );
        let text = tmp.path().join("text.mp4");
        std::fs::write(&text, "hello").unwrap();
        assert!(matches!(made(&ffmpeg, &text, Make::Mp3).1, End::Failed(_)));
        assert!(!part(&text.with_extension("mp3")).exists());
    }
}
