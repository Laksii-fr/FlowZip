//! Videos on web pages: FlowZip's tools for them (`flowzip_tools`) behind what the list needs. yt-dlp
//! finds a page's video, our own engine downloads it, ffmpeg joins its picture and sound, and
//! Node.js solves what YouTube asks of a player. They are fetched the first time someone wants a
//! video, each checked against its makers' signature, and kept up to date after that.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use anyhow::{Context as _, anyhow, bail};
use flowzip_engine::{FileHook, Options};
use flowzip_tools::proc::{FromBrowser, ProcError};
use flowzip_tools::resolve::{self, Choice, Looked};
use flowzip_tools::update::Progress;
use flowzip_tools::video::{Container, Stage, State, Subs, VideoJob};
use flowzip_tools::{autoupdate, ffmpeg, jsruntime, streams};
use serde::{Deserialize, Serialize};
use url::Url;

/// What the window is told when a page needs the tools and they aren't there yet.
pub const NO_TOOLS: &str = "video-tools";

/// One way to have a video.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Quality {
    pub label: String,
    /// yt-dlp's name for it.
    pub selector: String,
    pub ext: String,
    pub size: Option<u64>,
}

/// What is on a page.
pub struct Found {
    pub title: String,
    pub qualities: Vec<Quality>,
    /// It is a list of videos: what it is called, each of them with its page, and what is to be
    /// said of it.
    #[allow(clippy::type_complexity)]
    pub many: Option<(String, Vec<(String, String)>, Option<String>)>,
}

/// So many videos of a list are shown, and for so long it is listed.
const LISTED: u64 = 500;
const LISTING: std::time::Duration = std::time::Duration::from_secs(60);

/// How the tools are.
#[derive(Clone, Debug, Serialize)]
pub struct Tools {
    pub ready: bool,
    /// Being fetched: how far that is, from 0 to 1.
    pub getting: Option<f64>,
    pub problem: Option<String>,
}

#[derive(Default)]
struct Getting {
    /// Each one's progress, while they are fetched.
    parts: Option<[Arc<Progress>; 3]>,
    problem: Option<String>,
}

pub struct Videos {
    dir: PathBuf,
    getting: Mutex<Getting>,
    /// When they were last looked after, in seconds since 1970.
    cared: AtomicU64,
}

impl Videos {
    pub fn new(data: &Path) -> Videos {
        // The engine's files for videos go in FlowZip's own data folder, not in the engine's default one.
        flowzip_ipc::set_data_dir(data.join("video"));
        let dir = data.join("video").join("tools");
        flowzip_tools::use_tools_dir(Some(dir.clone()));
        Videos {
            dir,
            getting: Mutex::default(),
            cared: AtomicU64::new(0),
        }
    }

    /// Have the tools go through the proxy and DNS of `opts`, as downloads do.
    pub fn follow(&self, opts: &Options) {
        flowzip_tools::proc::set_proxy(opts.proxy.clone());
        flowzip_tools::proc::set_dns(opts.dns.clone());
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Getting> {
        self.getting.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// ffmpeg alone, once it is there.
    pub fn ffmpeg(&self) -> Option<PathBuf> {
        Some(ffmpeg::installed(&self.dir)?.exe)
    }

    /// yt-dlp and ffmpeg, once everything is there.
    fn programs(&self) -> Option<(PathBuf, PathBuf)> {
        let ytdlp = flowzip_tools::installed(&self.dir)?.exe;
        let ffmpeg = ffmpeg::installed(&self.dir)?.exe;
        self.runtime(&ytdlp).then_some((ytdlp, ffmpeg))
    }

    /// Whether there is something to solve YouTube's questions with, or nothing to be had.
    fn runtime(&self, ytdlp: &Path) -> bool {
        jsruntime::current(Some(&self.dir), Some(ytdlp)).is_some() || !jsruntime::available()
    }

    pub fn tools(&self) -> Tools {
        let getting = {
            let g = self.lock();
            g.parts.as_ref().map(|parts| {
                let part = |p: &Arc<Progress>| f64::from(p.fraction().unwrap_or(0.0)) / 3.0;
                parts.iter().map(part).sum()
            })
        };
        Tools {
            ready: getting.is_none() && self.programs().is_some(),
            getting,
            problem: self.lock().problem.clone(),
        }
    }

    /// Fetch what is missing. Returns at once where that is under way.
    pub async fn get(&self, net: &Options) -> anyhow::Result<()> {
        let parts: [Arc<Progress>; 3] = Default::default();
        {
            let mut g = self.lock();
            if g.parts.is_some() {
                return Ok(());
            }
            (g.parts, g.problem) = (Some(parts.clone()), None);
        }
        let out = self.fetch(net, &parts).await;
        let mut g = self.lock();
        g.parts = None;
        g.problem = out.as_ref().err().map(|e| format!("{e:#}"));
        out
    }

    async fn fetch(&self, net: &Options, parts: &[Arc<Progress>; 3]) -> anyhow::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let full = |p: &Progress| {
            p.total.store(1, Relaxed);
            p.got.store(1, Relaxed);
        };
        if flowzip_tools::installed(&self.dir).is_none() {
            let got = flowzip_tools::install_latest(&self.dir, net, Some(&parts[0])).await;
            got.context("yt-dlp couldn't be fetched")?;
        }
        full(&parts[0]);
        if ffmpeg::installed(&self.dir).is_none() {
            let got = ffmpeg::install_latest(&self.dir, net, Some(&parts[1])).await;
            got.context("ffmpeg couldn't be fetched")?;
        }
        full(&parts[1]);
        let ytdlp = flowzip_tools::installed(&self.dir).context("yt-dlp isn't there")?;
        if !self.runtime(&ytdlp.exe) {
            let got = jsruntime::install_latest(&self.dir, net, Some(&parts[2])).await;
            got.context("Node.js couldn't be fetched")?;
        }
        full(&parts[2]);
        Ok(())
    }

    /// Update the tools that are there, when that is due: sites change, and an old yt-dlp no
    /// longer finds their videos.
    pub async fn care(&self, net: &Options) {
        const EVERY: u64 = 6 * 3600;
        let now = autoupdate::unix_now();
        let last = self.cared.swap(now.max(0) as u64, Relaxed);
        if (now.max(0) as u64) < last + EVERY {
            self.cared.store(last, Relaxed);
            return;
        }
        if flowzip_tools::installed(&self.dir).is_some() {
            autoupdate::run_due(&self.dir, net, now).await;
        }
    }

    /// What video is at `page`. Takes seconds.
    pub async fn look(&self, page: &Url) -> anyhow::Result<Found> {
        let (ytdlp, _) = self.programs().ok_or_else(|| anyhow!(NO_TOOLS))?;
        let page = page.to_string();
        let (list, list_of) = (ytdlp.clone(), page.clone());
        let look = move || resolve::look_up(&ytdlp, &page, &FromBrowser::default());
        let video = match tokio::task::spawn_blocking(look).await? {
            Ok(Looked::Video(v)) => v,
            Ok(Looked::List(of)) => {
                let all = move || listed(&list, &list_of);
                let (all, note) = tokio::task::spawn_blocking(all).await??;
                return Ok(Found {
                    title: of.title.clone(),
                    qualities: Vec::new(),
                    many: Some((of.title, all, note)),
                });
            }
            Err(e) => bail!("{}", said(&e)),
        };
        let qualities = few(resolve::choices(&video, true));
        if qualities.is_empty() {
            bail!("The video on that page can't be downloaded");
        }
        Ok(Found {
            title: video.title,
            qualities,
            many: None,
        })
    }

    /// Download the video at `page`, as `selector` says, to `to`. Must be called inside a Tokio
    /// runtime.
    pub fn start(
        &self,
        page: &Url,
        selector: &str,
        to: &Path,
        size: Option<u64>,
        opts: Options,
    ) -> anyhow::Result<VideoJob> {
        let (ytdlp, ffmpeg) = self
            .programs()
            .context("The tools for videos are missing. Add the video again to get them")?;
        let engine = streams::Engine {
            handle: tokio::runtime::Handle::current(),
            opts,
        };
        let job = VideoJob::start_with(
            &ytdlp,
            page.as_str(),
            selector,
            to.parent().unwrap_or(Path::new(".")),
            &stem(to),
            None,
            Some(&ffmpeg),
            size,
            &FromBrowser::default(),
            &Subs::default(),
            Vec::new(),
            None,
            Some(engine),
            Some(FileHook::new(crate::mark::from_the_web)),
            None,
            Container::Mp4,
        );
        job.map_err(|e| anyhow!("{}", said(&e)))
    }
}

/// The videos of the list at `page`, and what is to be said if they aren't all.
#[allow(clippy::type_complexity)]
fn listed(ytdlp: &Path, page: &str) -> anyhow::Result<(Vec<(String, String)>, Option<String>)> {
    let browser = FromBrowser::default();
    let list = flowzip_tools::playlist::Listing::start(ytdlp, page, &browser, 1, Some(LISTED));
    let list = list.map_err(|e| anyhow!("{}", said(&e)))?;
    let began = std::time::Instant::now();
    while !list.progress().done && began.elapsed() < LISTING {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let now = list.progress();
    let all = list.entries_from(0).into_iter().filter(|e| !e.unavailable);
    let all: Vec<_> = all.map(|e| (e.title, e.url)).collect();
    if all.is_empty() {
        bail!(
            "{}",
            now.error
                .map_or("There is no video in that list".into(), |e| plain(&e))
        );
    }
    let more = now.total.is_some_and(|n| n > LISTED) || !now.done || all.len() as u64 >= LISTED;
    let note = more.then(|| format!("Only the first {} are shown.", all.len()));
    Ok((all, note))
}

/// The choices worth making, of the dozens there are: one that plays everywhere, the best of each
/// height, the sound as it is and as an MP3.
fn few(all: Vec<Choice>) -> Vec<Quality> {
    let mut out: Vec<Quality> = Vec::new();
    let mut heights = Vec::new();
    let mut sounds = 0;
    for c in all {
        let compatible = c.label.starts_with("Most compatible");
        let label = match c.height {
            Some(h) if compatible => format!("{h}p, plays everywhere"),
            Some(h) if heights.contains(&h) => continue,
            Some(h) => {
                heights.push(h);
                let more = [c.codec.clone(), c.range.clone().filter(|r| r != "SDR")];
                let more: Vec<_> = more.into_iter().flatten().collect();
                match more.is_empty() {
                    true => format!("{h}p"),
                    false => format!("{h}p ({})", more.join(", ")),
                }
            }
            None if c.selector == "mp3:192" => "Sound only, as MP3".into(),
            None if resolve::sound_only(&c.selector, &c.ext) => {
                sounds += 1;
                if sounds > 1 || resolve::audio_conversion(&c.selector).is_some() {
                    continue;
                }
                format!("Sound only ({})", c.ext.to_uppercase())
            }
            None => c.label,
        };
        let quality = Quality {
            label,
            selector: c.selector,
            ext: c.ext,
            size: c.size,
        };
        match compatible {
            true => out.insert(0, quality),
            false => out.push(quality),
        }
    }
    out
}

fn stem(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}

/// What there is of an unfinished video that was to be `to`.
pub fn leftovers(to: &Path) -> Vec<PathBuf> {
    let dir = to.parent().unwrap_or(Path::new("."));
    flowzip_tools::video::own_files(dir, &stem(to), false)
}

/// What a running video does besides downloading.
pub fn doing(job: &VideoJob) -> Option<&'static str> {
    let now = job.progress();
    match now.stage() {
        _ if now.state != State::Running => None,
        Stage::GettingVideo => Some("Getting the video"),
        Stage::Merging => Some("Joining picture and sound"),
        Stage::Finishing => Some("Finishing"),
        Stage::Downloading => None,
    }
}

/// A tool's error in words for everyone; yt-dlp's own where there are none.
fn said(e: &ProcError) -> String {
    plain(&e.to_string())
}

pub fn plain(text: &str) -> String {
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    if has(&["Unsupported URL", "no video", "No video"]) {
        return "There is no video on that page that FlowZip can find".into();
    }
    if has(&["DRM"]) {
        return "That video is protected, and can't be downloaded".into();
    }
    if has(&["Sign in to confirm", "not a bot"]) {
        return "The site wants to see a person signed in, and refused. Try again later".into();
    }
    if has(&["Private video", "members-only", "login", "Sign in"]) {
        return "Only people who are signed in can see that video".into();
    }
    // Its name and advice for its own users.
    let text = text.split("; please report").next().unwrap_or(text);
    let text = text.rsplit("ERROR: ").next().unwrap_or(text);
    text.trim().trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choices_are_few() {
        let choice = |label: &str, height: u32, selector: &str, codec: &str| Choice {
            label: label.into(),
            selector: selector.into(),
            ext: if height > 0 { "mp4" } else { "m4a" }.into(),
            height: (height > 0).then_some(height),
            codec: (!codec.is_empty()).then(|| codec.into()),
            ..Choice::default()
        };
        let got = few(vec![
            choice("2160p", 2160, "1+2", "AV1"),
            choice("Most compatible (H.264 + AAC)", 1080, "3+4", "H.264"),
            choice("2160p", 2160, "5+2", "VP9"),
            choice("1080p", 1080, "6+2", "AV1"),
            choice("Audio only original M4A", 0, "258/ba", ""),
            choice("Audio only original WEBM", 0, "251/ba", ""),
            choice("Audio only MP3 320 kbps", 0, "mp3:320", ""),
            choice("Audio only MP3 192 kbps", 0, "mp3:192", ""),
        ]);
        let labels: Vec<_> = got.iter().map(|q| q.label.as_str()).collect();
        let want = [
            "1080p, plays everywhere",
            "2160p (AV1)",
            "1080p (AV1)",
            "Sound only (M4A)",
            "Sound only, as MP3",
        ];
        assert_eq!(labels, want);
    }

    #[test]
    fn errors_are_said_in_words() {
        for (theirs, ours) in [
            ("ERROR: Unsupported URL: https://a.test/", "no video"),
            ("ERROR: [x] This video is DRM protected", "protected"),
            (
                "ERROR: [youtube] a: Sign in to confirm you're not a bot",
                "refused",
            ),
            ("ERROR: [youtube] a: Private video. Sign in", "signed in"),
            (
                "ERROR: [x] a: Gone; please report this issue on …",
                "a: Gone",
            ),
        ] {
            assert!(plain(theirs).contains(ours), "{theirs}: {}", plain(theirs));
        }
    }
}
