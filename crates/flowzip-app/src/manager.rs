//! The downloads: started, paused, kept between runs and shown to the window. Each is the
//! engine's own (`mdm_engine::Download`) or a ZIP extracted as it arrives
//! (`flowzip::Extraction`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context as _, bail};
use flowzip::Extraction;
use flowzip::pack;
use flowzip::unpack::{self, End, How, Unpacking, can_unpack, is_archive};
use mdm_engine::download::{FileHook, Snapshot, State, download_retry_wait};
use mdm_engine::limiter::Limiter;
use mdm_engine::remotezip::{self, Problem};
use mdm_engine::{Destination, Download, Error, Options, Request, disk, naming, state};
use mdm_tools::video::VideoJob;
use mdm_torrent::Source;
use reqwest::header::{COOKIE, HeaderMap, HeaderValue, REFERER};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::browser::Ask;
use crate::peek::Peeks;
use crate::settings::{Settings, is_junk};
use crate::torrents::{self, Swarm, Transfer};
use crate::videos::{self, Quality, Videos};

/// How often a running download's numbers are written down.
const SAVE_EVERY: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Saved as it is.
    File,
    /// An archive whose files are saved instead of it.
    Extract,
    Torrent,
    /// A ZIP made of the user's own files.
    Pack,
    /// A web page's video.
    Video,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Queued,
    Active,
    Paused,
    Done,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: u64,
    pub url: Url,
    pub name: String,
    pub kind: Kind,
    pub status: Status,
    /// The file, or the folder extracted into.
    pub path: PathBuf,
    pub size: Option<u64>,
    pub downloaded: u64,
    /// Only these of the ZIP's files; None: all.
    pub picked: Option<Vec<String>>,
    /// Files extracted.
    pub files: u64,
    /// Files that couldn't be, each with why.
    pub skipped: Vec<String>,
    pub error: Option<String>,
    /// Seconds since 1970.
    pub added: u64,
    pub finished: Option<u64>,
    /// Its category ([`Settings::categories`]).
    #[serde(default)]
    pub category: String,
    /// `path` is this extraction's alone, not a folder other files are in too.
    #[serde(default = "yes")]
    pub own: bool,
    /// How often it was started again by itself since it last went well.
    #[serde(default)]
    pub tries: u32,
    /// An archive that can only be extracted once it is there: where it is downloaded to. None
    /// once its files are out, and for a ZIP, which is never saved.
    #[serde(default)]
    pub archive: Option<PathBuf>,
    /// `archive` is there, whole.
    #[serde(default)]
    pub unpack: bool,
    /// Nothing of it is downloaded: `archive` is the user's own and only read, or it is made.
    #[serde(default)]
    pub local: bool,
    /// [`Order::here`], until that is done.
    #[serde(default)]
    here: bool,
    /// What a ZIP is made of, and how hard it is pressed.
    #[serde(default)]
    pub sources: Vec<PathBuf>,
    #[serde(default)]
    pub press: Press,
    /// How a video is to be had ([`Quality::selector`]).
    #[serde(default)]
    pub quality: Option<String>,
    /// It is to have a password, which is kept nowhere.
    #[serde(default)]
    pub sealed: bool,
    /// A torrent's name among all torrents, and the folder its files are laid out in.
    #[serde(default)]
    pub torrent: Option<(String, PathBuf)>,
}

fn yes() -> bool {
    true
}

/// What is kept between runs.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    items: Vec<Item>,
    settings: Settings,
}

/// An item as the window shows it.
#[derive(Serialize)]
pub struct Row<'a> {
    #[serde(flatten)]
    item: &'a Item,
    /// Bytes a second.
    speed: u64,
    connections: usize,
    /// What is there of it: ranges from 0 to 1.
    parts: Vec<(f64, f64)>,
    /// A torrent's: bytes a second given to others, how many so far, and whether that is all it
    /// does.
    up: u64,
    uploaded: u64,
    sharing: bool,
    /// What a video does besides downloading.
    doing: Option<&'static str>,
}

#[derive(Serialize)]
pub struct View<'a> {
    items: Vec<Row<'a>>,
    settings: &'a Settings,
    /// Bytes free where downloads go.
    free: Option<u64>,
}

/// What an address leads to, before it is downloaded.
#[derive(Clone, Debug, Serialize)]
pub struct Look {
    pub url: Url,
    pub name: String,
    pub size: Option<u64>,
    pub zip: bool,
    /// An archive that can be extracted once it is downloaded.
    pub later: bool,
    pub torrent: Option<String>,
    /// An archive that is on this computer.
    pub local: bool,
    /// It needs a password, which wasn't given.
    pub locked: bool,
    /// The ways to have a web page's video, best first.
    pub video: Option<Vec<Quality>>,
    /// The ZIP's files (name, size, why it can't be extracted), when they can be listed.
    pub files: Option<Vec<(String, u64, Option<String>)>>,
    pub unsafe_names: usize,
    /// Why they can't be listed.
    pub note: Option<String>,
    pub category: String,
    /// The address is in the list already.
    pub again: bool,
    /// The browser's, to be given back with the [`Order`] ([`Manager::offer`]).
    pub offer: Option<u64>,
}

/// A download to add.
#[derive(Clone, Debug, Deserialize)]
pub struct Order {
    pub url: Url,
    pub name: String,
    pub size: Option<u64>,
    pub kind: Kind,
    pub category: String,
    /// None: the category's.
    pub folder: Option<PathBuf>,
    pub picked: Option<Vec<String>>,
    #[serde(default)]
    pub offer: Option<u64>,
    /// [`Look::local`]: `name` is the folder's then.
    #[serde(default)]
    pub local: bool,
    /// Such a one's files go beside it, not into a folder.
    #[serde(default)]
    pub here: bool,
    #[serde(default)]
    pub password: Option<String>,
    /// The one of [`Look::video`] that was chosen.
    #[serde(default)]
    pub quality: Option<Quality>,
    /// The torrent [`Look::torrent`] said.
    #[serde(default)]
    pub torrent: Option<String>,
}

/// [`pack::Press`], as the window says it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Press {
    Store,
    Fast,
    #[default]
    Normal,
}

/// What some files and folders come to, before they are made into a ZIP.
#[derive(Debug, Serialize)]
pub struct Gathered {
    /// Each of them: its path, whether it is a folder, its size and how many files are in it.
    pub sources: Vec<(PathBuf, bool, u64, u64)>,
    /// What the ZIP is called unless the user says otherwise, and where it goes.
    pub name: String,
    pub folder: PathBuf,
    /// Links and the like, which stay out.
    pub left_out: usize,
}

/// A ZIP to make.
#[derive(Clone, Debug, Deserialize)]
pub struct PackOrder {
    pub sources: Vec<PathBuf>,
    pub name: String,
    pub folder: PathBuf,
    pub press: Press,
    pub password: Option<String>,
}

/// What happened since the last [`Manager::tick`].
#[derive(Debug, Default)]
pub struct Tick {
    /// Something is to be shown differently.
    pub changed: bool,
    pub running: bool,
    /// The downloads that ended for good: their names, and whether they went well.
    pub ended: Vec<(String, bool)>,
    /// The last one that was running or waiting did.
    pub all_done: bool,
}

enum Work {
    File(Download),
    Extract(Extraction),
    Unpack(Unpacking, Url),
    Torrent(Transfer, Url),
    Video(Box<VideoJob>, Url),
}

impl Work {
    fn snapshot(&self) -> Snapshot {
        match self {
            Work::File(d) => d.snapshot(),
            Work::Extract(x) => x.fetch.snapshot(),
            Work::Unpack(u, url) => unpacking(u, url),
            Work::Torrent(t, url) => transferring(t, url),
            Work::Video(v, url) => watching(v, url),
        }
    }

    fn cancel(&self) {
        match self {
            Work::File(d) => d.cancel(),
            Work::Extract(x) => x.fetch.cancel(),
            Work::Unpack(u, _) => u.stop(),
            Work::Torrent(t, _) => t.stop(),
            Work::Video(v, _) => v.stop(),
        }
    }

    /// A torrent that is all here, and only given to others.
    fn sharing(&self) -> bool {
        matches!(self, Work::Torrent(t, _) if t.now().sharing)
    }
}

/// A torrent shown as a download is.
fn transferring(t: &Transfer, url: &Url) -> Snapshot {
    use torrents::End;
    let now = t.now();
    let (state, error) = match now.end {
        None if now.total.is_none() => (State::Probing, None),
        None => (State::Downloading, None),
        Some(End::Done) => (State::Done, None),
        Some(End::Stopped) => (State::Cancelled, None),
        Some(End::Failed(why)) => (State::Failed, Some(why)),
    };
    plain(url, state, error, now.done, now.total)
}

/// A video shown as a download is.
fn watching(v: &VideoJob, url: &Url) -> Snapshot {
    use mdm_tools::video::State as Video;
    let now = v.progress();
    let (state, error, file) = match now.state {
        Video::Running if now.downloaded == 0 => (State::Probing, None, None),
        Video::Running => (State::Downloading, None, None),
        Video::Done(file) => (State::Done, None, Some(file)),
        Video::Stopped => (State::Cancelled, None, None),
        Video::Failed(why) => (State::Failed, Some(videos::plain(&why)), None),
    };
    let snap = plain(
        url,
        state,
        error,
        now.downloaded.max(now.recorded),
        now.total,
    );
    Snapshot { file, ..snap }
}

/// An extraction shown as a download is.
fn unpacking(u: &Unpacking, url: &Url) -> Snapshot {
    let (downloaded, size) = u.progress();
    let (state, error) = match u.end() {
        None => (State::Downloading, None),
        Some(End::Done(_)) => (State::Done, None),
        Some(End::Stopped) => (State::Cancelled, None),
        Some(End::Failed(why)) => (State::Failed, Some(why)),
    };
    plain(url, state, error, downloaded, size)
}

fn plain(
    url: &Url,
    state: State,
    error: Option<String>,
    downloaded: u64,
    size: Option<u64>,
) -> Snapshot {
    Snapshot {
        state,
        url: url.clone(),
        file: None,
        size,
        downloaded,
        resumable: Some(true),
        segments: Vec::new(),
        connections: Vec::new(),
        error,
        failure: None,
        events: Vec::new(),
        at_service: None,
        server: None,
        finishing: None,
        kept: None,
        checksum_warning: None,
        mirrors: Vec::new(),
    }
}

struct Job {
    work: Work,
    snap: Snapshot,
    /// For the speed: the bytes there were, and when.
    seen: (u64, Instant),
    speed: f64,
}

#[derive(Default)]
struct Inner {
    items: Vec<Item>,
    jobs: HashMap<u64, Job>,
    settings: Settings,
    /// When those that failed for a passing reason are started again.
    waits: HashMap<u64, Instant>,
    /// What the browser asks with, by offer and then by item. Never written down: cookies are
    /// the browser's to keep, so a download goes on without them after a restart.
    offers: HashMap<u64, Ask>,
    /// What was looked at and may be ordered, by its name ([`Look::torrent`]).
    torrents: HashMap<String, mdm_torrent::Meta>,
    asks: HashMap<u64, Ask>,
    /// The passwords of archives being extracted. Never written down either.
    passwords: HashMap<u64, String>,
    saved_at: Option<Instant>,
    /// Shown or kept differently since the last [`Manager::tick`].
    changed: bool,
    free: Option<u64>,
}

pub struct Manager {
    inner: Mutex<Inner>,
    /// The file the list is kept in.
    file: PathBuf,
    limiter: Arc<Limiter>,
    pub swarm: Arc<Swarm>,
    pub videos: Arc<Videos>,
    pub peeks: Peeks,
    rt: tokio::runtime::Handle,
}

impl Manager {
    /// The downloads kept in `data`, those that were running to be gone on with; saved into
    /// `folder` unless set otherwise.
    pub fn open(data: &Path, folder: PathBuf, rt: tokio::runtime::Handle) -> anyhow::Result<Self> {
        std::fs::create_dir_all(data)?;
        let file = data.join("downloads.json");
        let mut saved: Saved = match std::fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes).or_else(|e| {
                // Kept for whoever wants to mend it; a new list is begun.
                eprintln!("{}: {e}", file.display());
                std::fs::rename(&file, file.with_extension("damaged.json"))?;
                anyhow::Ok(Saved::default())
            })?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Saved::default(),
            Err(e) => return Err(e).with_context(|| format!("{}", file.display())),
        };
        if saved.settings.folder.as_os_str().is_empty() {
            saved.settings.folder = folder;
        }
        for i in &mut saved.items {
            if matches!(i.status, Status::Active | Status::Queued) {
                i.status = match saved.settings.continue_on_open {
                    true => Status::Queued,
                    false => Status::Paused,
                };
            }
            if i.category.is_empty() {
                i.category = saved.settings.category(&i.name, &i.url).to_owned();
            }
        }
        let manager = Manager {
            limiter: Arc::new(Limiter::new(rate(saved.settings.limit))),
            inner: Mutex::new(Inner {
                items: saved.items,
                settings: saved.settings,
                changed: true,
                ..Inner::default()
            }),
            file,
            swarm: Arc::new(Swarm::new(data)),
            videos: Arc::new(Videos::new(data)),
            peeks: Peeks::new(data),
            rt,
        };
        manager.videos.follow(&manager.net());
        Ok(manager)
    }

    /// How the app itself connects, as the settings have it.
    fn net(&self) -> Options {
        let github = Url::parse("https://github.com").expect("an address");
        self.options(&self.settings(), &github)
    }

    /// Fetch the tools for videos ([`Videos::get`]).
    pub async fn get_tools(&self) -> anyhow::Result<()> {
        self.videos.get(&self.net()).await
    }

    /// Look after the tools for videos, when that is due.
    pub async fn care(&self) {
        self.videos.care(&self.net()).await;
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Give `with` everything there is to show.
    pub fn view<T>(&self, with: impl FnOnce(&View) -> T) -> T {
        let inner = self.lock();
        with(&inner.view())
    }

    pub fn settings(&self) -> Settings {
        self.lock().settings.clone()
    }

    /// Bring everything up to date and start what waits.
    pub fn tick(&self) -> Tick {
        let mut inner = self.lock();
        let ended = inner.update();
        // One that is only shared takes nobody's turn.
        let running = inner.jobs.values().filter(|j| !j.work.sharing()).count();
        // Nor does one that downloads nothing wait for those that do.
        let local = |id: &u64| inner.items.iter().any(|i| i.id == *id && i.local);
        let downloading = inner.jobs.iter();
        let downloading = downloading
            .filter(|(id, j)| !j.work.sharing() && !local(id))
            .count();
        let mut free = inner.settings.at_once.saturating_sub(downloading);
        let next: Vec<u64> = inner
            .items
            .iter()
            .filter(|i| i.status == Status::Queued && !inner.jobs.contains_key(&i.id))
            .filter(|i| inner.waits.get(&i.id).is_none_or(|t| *t <= Instant::now()))
            .filter(|i| {
                let turn = i.local || free > 0;
                free -= usize::from(turn && !i.local);
                turn
            })
            .map(|i| i.id)
            .collect();
        for id in &next {
            self.start(&mut inner, *id);
        }
        let structural =
            std::mem::take(&mut inner.changed) || !ended.is_empty() || !next.is_empty();
        let shown = !inner.jobs.is_empty();
        let due = shown && inner.saved_at.is_none_or(|t| t.elapsed() > SAVE_EVERY);
        if structural || due {
            inner.free = disk::volume_of(&inner.settings.folder).map(|v| v.free);
            self.save(&mut inner);
        }
        let mut left = inner.items.iter();
        let left = left.any(|i| {
            let shared = inner.jobs.get(&i.id).is_some_and(|j| j.work.sharing());
            matches!(i.status, Status::Active | Status::Queued) && !shared
        });
        let ended: Vec<_> = ended.into_iter().flatten().collect();
        Tick {
            changed: structural || shown,
            running: running > 0,
            all_done: !ended.is_empty() && !left,
            ended,
        }
    }

    fn save(&self, inner: &mut Inner) {
        inner.saved_at = Some(Instant::now());
        let saved = Saved {
            items: inner.items.clone(),
            settings: inner.settings.clone(),
        };
        let new = self.file.with_extension("new.json");
        let out = serde_json::to_vec(&saved)
            .map_err(std::io::Error::other)
            .and_then(|bytes| std::fs::write(&new, bytes))
            .and_then(|()| std::fs::rename(&new, &self.file));
        if let Err(e) = out {
            eprintln!("{}: {e}", self.file.display());
        }
    }

    fn options(&self, settings: &Settings, url: &Url) -> Options {
        let mut opts = Options {
            global: Some(self.limiter.clone()),
            on_file_created: Some(FileHook::new(crate::mark::from_the_web)),
            ..Options::default()
        };
        settings.apply(&mut opts, url);
        opts
    }

    fn start(&self, inner: &mut Inner, id: u64) {
        inner.waits.remove(&id);
        let (skip_junk, keep) = (inner.settings.skip_junk, inner.settings.keep_archive);
        let Some(item) = inner.items.iter_mut().find(|i| i.id == id) else {
            return;
        };
        let mut opts = self.options(&inner.settings, &item.url);
        let headers = as_the_browser(inner.asks.get(&id), &mut opts);
        let _in = self.rt.enter();
        let work = match (item.kind, &item.archive) {
            (Kind::Extract, Some(archive)) if item.unpack => Ok(Work::Unpack(
                {
                    let how = How {
                        keep,
                        local: item.local,
                        password: inner.passwords.get(&id).cloned(),
                        picked: item.picked.clone(),
                        spill: item.here,
                    };
                    // Files are as much from the internet as their archive is.
                    let mark: Box<dyn Fn(&Path) + Send> =
                        match !item.local || crate::mark::is_from_the_web(archive) {
                            true => Box::new(crate::mark::from_the_web),
                            false => Box::new(|_| {}),
                        };
                    Unpacking::start(archive.clone(), item.path.clone(), how, mark)
                },
                item.url.clone(),
            )),
            (Kind::Pack, _) if item.sealed && !inner.passwords.contains_key(&id) => {
                item.status = Status::Failed;
                item.error = Some(
                    "FlowZip was closed, and it doesn't keep passwords: create the ZIP again"
                        .into(),
                );
                return;
            }
            (Kind::Pack, _) => {
                let how = pack::How {
                    press: match item.press {
                        Press::Store => pack::Press::Store,
                        Press::Fast => pack::Press::Fast,
                        Press::Normal => pack::Press::Normal,
                    },
                    password: inner.passwords.get(&id).cloned(),
                    skip: skip_junk.then_some(is_junk),
                };
                // It starts over: a ZIP can't be gone on with.
                item.downloaded = 0;
                let packing = pack::start(item.sources.clone(), item.path.clone(), how);
                Ok(Work::Unpack(packing, item.url.clone()))
            }
            (Kind::Video, _) => {
                let quality = item.quality.clone().unwrap_or_default();
                let job = self
                    .videos
                    .start(&item.url, &quality, &item.path, item.size, opts);
                job.map(|job| Work::Video(Box::new(job), item.url.clone()))
            }
            (Kind::Torrent, _) => {
                let (hash, folder) = item.torrent.clone().unwrap_or_default();
                let (swarm, picked) = (self.swarm.clone(), item.picked.clone());
                let settings = inner.settings.clone();
                let transfer = Transfer::start(swarm, hash, folder, picked, settings);
                Ok(Work::Torrent(transfer, item.url.clone()))
            }
            (Kind::File, _) | (_, Some(_)) => {
                let to = item.archive.as_ref().unwrap_or(&item.path);
                let req = Request {
                    url: item.url.clone(),
                    headers,
                    dest: Destination::File(to.clone()),
                };
                let state = state::state_path(to);
                let shown = item.downloaded;
                Ok(Work::File(Download::resume_or_start(
                    state, req, opts, None, shown,
                )))
            }
            (Kind::Extract, None) => {
                let picked: Option<HashSet<String>> =
                    item.picked.clone().map(|p| p.into_iter().collect());
                if item.own && item.path.is_dir() {
                    let _ = mdm_extract::clear_staging(&item.path);
                }
                let url = item.url.clone();
                Extraction::start(url, headers, &item.path, opts, false, move |e| {
                    let wanted = picked.as_ref().is_none_or(|p| p.contains(&e.name));
                    wanted && !(skip_junk && is_junk(&e.name))
                })
                .map(Work::Extract)
                .map_err(Into::into)
            }
        };
        match work {
            Ok(work) => {
                item.status = Status::Active;
                item.error = None;
                item.skipped.clear();
                let job = Job {
                    snap: work.snapshot(),
                    work,
                    seen: (item.downloaded, Instant::now()),
                    speed: 0.0,
                };
                inner.jobs.insert(id, job);
            }
            Err(e) => {
                item.status = Status::Failed;
                item.error = Some(e.to_string());
            }
        }
    }

    /// What is at `url`.
    pub async fn look(&self, url: &str, password: Option<String>) -> anyhow::Result<Look> {
        let path = Path::new(url.trim());
        if path.is_absolute() && is_archive(&path.to_string_lossy()) {
            return self.look_at_archive(path, password).await;
        }
        if let Some(file) = Self::torrent_file(url) {
            return self.look_at_file(file).await;
        }
        self.look_as(url, None).await
    }

    /// Download each of `links` as usual. Returns how many couldn't be.
    pub async fn add_all(&self, links: &[String]) -> usize {
        let mut missed = 0;
        for url in links {
            let ask = Ask {
                url: url.clone(),
                ..Ask::default()
            };
            let look = self.look_as(url, Some(&ask)).await;
            let added = look.and_then(|look| self.add(self.usual(&look)));
            missed += usize::from(added.is_err());
        }
        missed
    }

    /// What the extension shows of the list: those on their way and the last to finish.
    pub fn brief(&self) -> serde_json::Value {
        const SHOWN: usize = 6;
        self.view(|v| {
            let mut rows: Vec<_> = v.items.iter().collect();
            let done = |r: &Row| r.item.status == Status::Done || r.sharing;
            rows.sort_by_key(|r| (done(r), std::cmp::Reverse(r.item.id)));
            let rows = rows.iter().take(SHOWN).map(|r| {
                let part = r.item.downloaded as f64 / r.item.size.unwrap_or(0).max(1) as f64;
                serde_json::json!({
                    "id": r.item.id, "name": r.item.name, "done": done(r),
                    "status": r.item.status, "doing": r.doing, "speed": r.speed,
                    "part": part.min(1.0), "size": r.item.size, "error": r.item.error,
                })
            });
            serde_json::json!({ "ok": true, "items": rows.collect::<Vec<_>>() })
        })
    }

    /// What the browser's download is, for FlowZip to take it over: refused with why when it
    /// isn't the same file here, so that the browser keeps it.
    pub async fn offer(&self, ask: Ask) -> anyhow::Result<Look> {
        let mut look = self.look_as(&ask.url, Some(&ask)).await?;
        // Of a torrent the browser only has the .torrent file.
        if look.torrent.is_none()
            && let (Some(theirs), Some(ours)) = (ask.size, look.size)
            && theirs != ours
        {
            bail!("the server sends FlowZip another file than the browser");
        }
        let mut inner = self.lock();
        let offer = inner.offers.keys().max().unwrap_or(&0) + 1;
        inner.offers.insert(offer, ask);
        look.offer = Some(offer);
        Ok(look)
    }

    /// The order for `look` as the settings would have it.
    pub fn usual(&self, look: &Look) -> Order {
        let settings = self.settings();
        let extract = look.zip && settings.extract || look.later && settings.unpack;
        Order {
            torrent: look.torrent.clone(),
            local: look.local,
            here: false,
            password: None,
            quality: look.video.as_ref().map(|v| v[0].clone()),
            url: look.url.clone(),
            name: look.name.clone(),
            size: look.size.filter(|_| !(extract && look.zip)),
            kind: match extract {
                _ if look.torrent.is_some() => Kind::Torrent,
                _ if look.video.is_some() => Kind::Video,
                true => Kind::Extract,
                false => Kind::File,
            },
            category: look.category.clone(),
            folder: None,
            picked: None,
            offer: look.offer,
        }
    }

    /// What the .torrent file at `path` holds.
    pub async fn look_at_file(&self, path: &Path) -> anyhow::Result<Look> {
        let bytes = mdm_torrent::read_file(path).with_context(|| format!("{}", path.display()))?;
        self.look_at_torrent(&Source::File(bytes)).await
    }

    /// Whether `said` is the path of a .torrent file, and no address.
    fn torrent_file(said: &str) -> Option<&Path> {
        let path = Path::new(said.trim());
        let named = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("torrent"));
        (named && path.is_absolute()).then_some(path)
    }

    /// What is in the user's own archive at `path`.
    async fn look_at_archive(&self, path: &Path, password: Option<String>) -> anyhow::Result<Look> {
        let archive = path.to_owned();
        let list = move || {
            let listing = unpack::list(&archive, password.as_deref())?;
            let size = std::fs::metadata(&archive)?.len();
            anyhow::Ok((listing, size))
        };
        let (listing, size) = tokio::task::spawn_blocking(list).await??;
        let url = Url::from_file_path(path).map_err(|()| anyhow::anyhow!("It can't be opened"))?;
        let file = torrents::name_of(Path::new(path.file_name().unwrap_or_default()));
        Ok(Look {
            category: self.settings().category(&file, &url).to_owned(),
            name: mdm_extract::base_name(path),
            url,
            size: Some(size),
            zip: false,
            later: true,
            torrent: None,
            local: true,
            locked: listing.locked,
            video: None,
            files: listing.files,
            unsafe_names: 0,
            note: None,
            again: false,
            offer: None,
        })
    }

    /// The video on the web page `page`.
    async fn look_at_video(&self, page: &Url, settings: &Settings) -> anyhow::Result<Look> {
        let found = self.videos.look(page).await?;
        let name = naming::sanitize(&found.title);
        let file = format!("{name}.mp4");
        Ok(Look {
            category: settings.category(&file, page).to_owned(),
            again: self.lock().items.iter().any(|i| i.url == *page),
            url: page.clone(),
            name,
            size: found.qualities[0].size,
            zip: false,
            later: false,
            torrent: None,
            local: false,
            locked: false,
            video: Some(found.qualities),
            files: None,
            unsafe_names: 0,
            note: None,
            offer: None,
        })
    }

    async fn look_at_torrent(&self, source: &Source) -> anyhow::Result<Look> {
        let settings = self.settings();
        let meta = self.swarm.look(source, &settings).await?;
        let link = mdm_torrent::magnet_link(&meta.torrent).context("the torrent is damaged")?;
        let url: Url = link.parse()?;
        let files: Vec<_> = meta.files.iter().filter(|f| !f.padding).collect();
        let largest = files
            .iter()
            .max_by_key(|f| f.size)
            .map(|f| f.path.as_path());
        let largest = torrents::name_of(largest.unwrap_or(Path::new("")));
        let mut inner = self.lock();
        let hash = meta.info_hash.clone();
        let its = |i: &Item| i.torrent.as_ref().is_some_and(|(h, _)| *h == hash);
        let look = Look {
            name: meta.name.clone(),
            size: Some(meta.total()),
            zip: false,
            later: false,
            torrent: Some(hash.clone()),
            local: false,
            locked: false,
            video: None,
            files: Some(
                files
                    .iter()
                    .map(|f| (torrents::name_of(&f.path), f.size, None))
                    .collect(),
            ),
            unsafe_names: 0,
            note: None,
            category: settings.category(&largest, &url).to_owned(),
            again: inner.items.iter().any(its),
            offer: None,
            url,
        };
        inner.torrents.insert(hash, meta);
        Ok(look)
    }

    async fn look_as(&self, url: &str, ask: Option<&Ask>) -> anyhow::Result<Look> {
        if let Some(magnet) = Source::magnet(url) {
            return self.look_at_torrent(&magnet).await;
        }
        let url = address(url)?;
        let settings = self.settings();
        let mut opts = self.options(&settings, &url);
        let headers = as_the_browser(ask, &mut opts);
        let again = self.lock().items.iter().any(|i| i.url == url);
        let info = mdm_engine::probe(url.clone(), headers.clone(), &opts)
            .await
            .map_err(|e| anyhow::anyhow!(said(&e)))?;
        if info.web_page {
            // A download of the browser's that is a page here, such as one to sign in on.
            if ask.is_some() {
                bail!("That link opens a web page, not a file");
            }
            return self.look_at_video(&url, &settings).await;
        }
        if info.file_name.to_lowercase().ends_with(".torrent") {
            let client = mdm_engine::download::http_client(&opts, &url)?;
            let answer = client
                .get(url)
                .headers(headers)
                .send()
                .await?
                .error_for_status()?;
            if answer
                .content_length()
                .is_some_and(|n| n > mdm_torrent::MAX_TORRENT_FILE)
            {
                bail!("That .torrent file is too large to be one.");
            }
            let mut answer = answer;
            let mut bytes = Vec::new();
            while let Some(part) = answer.chunk().await? {
                bytes.extend_from_slice(&part);
                if bytes.len() as u64 > mdm_torrent::MAX_TORRENT_FILE {
                    bail!("That .torrent file is too large to be one.");
                }
            }
            return self.look_at_torrent(&Source::File(bytes)).await;
        }
        let mut look = Look {
            torrent: None,
            local: false,
            locked: false,
            video: None,
            zip: info.file_name.to_lowercase().ends_with(".zip"),
            later: can_unpack(&info.file_name),
            category: settings.category(&info.file_name, &url).to_owned(),
            again,
            offer: None,
            url,
            name: info.file_name,
            size: info.size,
            files: None,
            unsafe_names: 0,
            note: None,
        };
        if look.zip {
            match remotezip::list(&look.url, &headers, &opts, None).await {
                Ok(l) => {
                    look.unsafe_names = l.left_out;
                    look.files = Some(
                        l.entries
                            .into_iter()
                            .filter(|e| e.is_file())
                            .filter(|e| !(settings.skip_junk && is_junk(&e.name)))
                            .map(|e| {
                                let why = e.refused().map(|p| p.to_string());
                                (e.name, e.size, why)
                            })
                            .collect(),
                    );
                }
                Err(Error::Zip(Problem::NoRanges)) => {
                    look.note = Some(
                        "This server can't show what is inside first. The whole ZIP can still be \
                         extracted as it downloads, but not resumed after a pause."
                            .into(),
                    );
                }
                Err(e) => {
                    look.zip = false;
                    look.note = Some(format!("It can't be extracted here: {}.", said(&e)));
                }
            }
        }
        Ok(look)
    }

    /// Add `order` to the downloads.
    pub fn add(&self, order: Order) -> anyhow::Result<u64> {
        let local = match order.local {
            true => order.url.to_file_path().ok(),
            false => None,
        };
        if order.local && !local.as_ref().is_some_and(|a| a.is_file()) {
            bail!("The archive was moved or deleted.");
        }
        let mut inner = self.lock();
        let settings = &mut inner.settings;
        if settings.remember_folder
            && local.is_none()
            && settings.by_category
            && let Some(folder) = &order.folder
            && let Some(c) = settings
                .categories
                .iter_mut()
                .find(|c| c.id == order.category)
        {
            c.folder = Some(folder.clone());
        }
        let (own, start_now) = (settings.own_folder, settings.start_now);
        let own = own || local.is_some();
        let beside = local.as_deref().and_then(Path::parent);
        let folder = match (order.folder, beside) {
            (Some(folder), _) => folder,
            (None, Some(beside)) => beside.to_owned(),
            (None, None) => settings.folder_of(&order.category),
        };
        std::fs::create_dir_all(&folder).with_context(|| format!("{}", folder.display()))?;
        let name = match naming::sanitize(&order.name) {
            n if n.is_empty() => "download".to_owned(),
            n => n,
        };
        // Neither a file that is there nor another download's.
        let free = |name: &str| {
            free_name(&folder, name, |p| {
                naming::part_path(p).exists()
                    || state::state_path(p).exists()
                    || inner
                        .items
                        .iter()
                        .any(|i| i.path == p || i.archive.as_deref() == Some(p))
            })
        };
        let later = order.kind == Kind::Extract && (order.local || can_unpack(&name));
        let archive = match &local {
            Some(archive) => Some(archive.clone()),
            None => later.then(|| free(&name)),
        };
        let mut torrent = None;
        let path = match order.kind {
            Kind::Torrent => {
                let hash = order.torrent.context("which torrent isn't said")?;
                let has = |i: &Item| i.torrent.as_ref().is_some_and(|(h, _)| *h == hash);
                if inner.items.iter().any(has) {
                    bail!("This torrent is in your list already.");
                }
                let meta = inner
                    .torrents
                    .get(&hash)
                    .context("look at the torrent again")?;
                self.swarm.keep(meta)?;
                let (inside, path) = torrents::place(meta, &folder, free);
                torrent = Some((hash, inside));
                path
            }
            Kind::Pack => bail!("a ZIP is made of files, not of a link"),
            Kind::Video => {
                let quality = order.quality.as_ref().context("which quality isn't said")?;
                // All of its pieces are named after it too.
                free_name(&folder, &format!("{name}.{}", quality.ext), |p| {
                    !videos::leftovers(p).is_empty() || inner.items.iter().any(|i| i.path == p)
                })
            }
            Kind::File => free(&name),
            Kind::Extract if !own && !later => folder.clone(),
            Kind::Extract => {
                let stem = match &local {
                    Some(_) => name.clone(),
                    None => torrents::name_of(Path::new(
                        Path::new(&name).file_stem().unwrap_or_default(),
                    )),
                };
                let path = free_name(&folder, &stem, |p| inner.items.iter().any(|i| i.path == p));
                std::fs::create_dir(&path).with_context(|| format!("{}", path.display()))?;
                path
            }
        };
        let id = inner.items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
        if let Some(ask) = order.offer.and_then(|o| inner.offers.remove(&o)) {
            inner.asks.insert(id, ask);
        }
        if let Some(password) = order.password.filter(|_| local.is_some()) {
            inner.passwords.insert(id, password);
        }
        // Called after the archive: the folder has its own name.
        let name = match local.as_deref().and_then(Path::file_name) {
            Some(archive) => archive.to_string_lossy().into_owned(),
            None => name,
        };
        inner.items.push(Item {
            id,
            url: order.url,
            name,
            kind: order.kind,
            status: match start_now || local.is_some() {
                true => Status::Queued,
                false => Status::Paused,
            },
            category: order.category,
            own: own || later || order.kind != Kind::Extract,
            torrent,
            archive,
            unpack: local.is_some(),
            local: local.is_some(),
            here: order.here && local.is_some(),
            sources: Vec::new(),
            press: Press::default(),
            sealed: false,
            quality: order.quality.map(|q| q.selector),
            tries: 0,
            path,
            size: order.size,
            downloaded: 0,
            picked: order.picked,
            files: 0,
            skipped: Vec::new(),
            error: None,
            added: now(),
            finished: None,
        });
        inner.changed = true;
        Ok(id)
    }

    /// Extract the user's own archive at `path` without a question, its files beside it or in a
    /// folder. False: it needs a password.
    pub async fn extract(&self, path: &Path, here: bool) -> anyhow::Result<bool> {
        let look = self.look_at_archive(path, None).await?;
        if look.locked {
            return Ok(false);
        }
        let order = Order {
            kind: Kind::Extract,
            size: look.files.as_ref().map(|f| f.iter().map(|f| f.1).sum()),
            here,
            ..self.usual(&look)
        };
        self.add(order).map(|_| true)
    }

    /// What `paths` come to.
    pub async fn gather(&self, paths: Vec<PathBuf>) -> anyhow::Result<Gathered> {
        let skip = self
            .settings()
            .skip_junk
            .then_some(is_junk as fn(&str) -> bool);
        let look = move || {
            let first = paths.first().context("Choose some files first")?;
            let folder = first.parent().unwrap_or(first).to_owned();
            let name = match &paths[..] {
                [one] if one.is_dir() => one.file_name(),
                [one] => one.file_stem(),
                // What they are in, unless that is a whole disk.
                _ => folder.file_name(),
            };
            let name = name.map_or("Archive".into(), |n| n.to_string_lossy().into_owned());
            let (mut sources, mut left_out) = (Vec::new(), 0);
            for path in &paths {
                let all = pack::survey(std::slice::from_ref(path), skip)?;
                left_out += all.left_out.len();
                sources.push((path.clone(), path.is_dir(), all.bytes, all.files));
            }
            anyhow::Ok(Gathered {
                sources,
                name,
                folder,
                left_out,
            })
        };
        tokio::task::spawn_blocking(look).await?
    }

    /// Make a ZIP. Returns the number it has in the list.
    pub fn pack(&self, order: PackOrder) -> anyhow::Result<u64> {
        if order.sources.is_empty() {
            bail!("Choose some files first.");
        }
        if let Some(gone) = order.sources.iter().find(|s| !s.exists()) {
            bail!("{} was moved or deleted.", gone.display());
        }
        let name = naming::sanitize(order.name.trim());
        let name = match name.to_lowercase().strip_suffix(".zip") {
            Some(stem) => name[..stem.len()].to_owned(),
            None => name,
        };
        let name = if name.is_empty() { "Archive" } else { &name };
        let mut inner = self.lock();
        let path = free_name(&order.folder, &format!("{name}.zip"), |p| {
            inner.items.iter().any(|i| i.path == p)
        });
        let url = Url::from_file_path(&path)
            .map_err(|()| anyhow::anyhow!("It can't be saved in {}", order.folder.display()))?;
        let id = inner.items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
        let password = order.password.filter(|p| !p.is_empty());
        let sealed = password.is_some();
        if let Some(password) = password {
            inner.passwords.insert(id, password);
        }
        let name = torrents::name_of(Path::new(path.file_name().unwrap_or_default()));
        let category = inner.settings.category(&name, &url).to_owned();
        inner.items.push(Item {
            id,
            category,
            url,
            name,
            kind: Kind::Pack,
            status: Status::Queued,
            path,
            size: None,
            downloaded: 0,
            picked: None,
            files: 0,
            skipped: Vec::new(),
            error: None,
            added: now(),
            finished: None,
            own: true,
            tries: 0,
            archive: None,
            unpack: false,
            local: true,
            here: false,
            sources: order.sources,
            press: order.press,
            sealed,
            quality: None,
            torrent: None,
        });
        inner.changed = true;
        Ok(id)
    }

    pub fn pause(&self, id: u64) {
        let mut inner = self.lock();
        if let Some(job) = inner.jobs.get(&id) {
            // Paused once it stopped ([`Inner::update`]).
            job.work.cancel();
        }
        if let Some(i) = inner.items.iter_mut().find(|i| i.id == id)
            && matches!(i.status, Status::Queued | Status::Active)
        {
            i.status = Status::Paused;
            inner.changed = true;
        }
    }

    /// Go on with a paused download, or try a failed one again.
    pub fn resume(&self, id: u64) {
        let mut inner = self.lock();
        if let Some(i) = inner.items.iter_mut().find(|i| i.id == id)
            && matches!(i.status, Status::Paused | Status::Failed)
        {
            i.status = Status::Queued;
            i.error = None;
            i.tries = 0;
            inner.waits.remove(&id);
            inner.changed = true;
        }
    }

    /// Take a download off the list; with `files`, what it saved goes to the trash. What is left
    /// of an unfinished file, which is of no use without the list, always goes.
    pub async fn remove(&self, id: u64, files: bool) -> anyhow::Result<()> {
        let (item, job) = {
            let mut inner = self.lock();
            let Some(at) = inner.items.iter().position(|i| i.id == id) else {
                return Ok(());
            };
            inner.changed = true;
            inner.asks.remove(&id);
            inner.passwords.remove(&id);
            (inner.items.remove(at), inner.jobs.remove(&id))
        };
        let sharing = job.as_ref().is_some_and(|j| j.work.sharing());
        if let Some(job) = job {
            job.work.cancel();
            while !ended(job.work.snapshot().state) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
        if let Some((hash, _)) = &item.torrent {
            let unfinished = item.status != Status::Done && !sharing;
            self.swarm.forget(hash, unfinished).await;
            if unfinished {
                // Whatever folders it was given are empty now.
                let _ = std::fs::remove_dir(&item.path);
                return Ok(());
            }
        }
        tokio::task::spawn_blocking(move || {
            let file = match item.kind {
                // Whatever has the name of a ZIP that isn't finished isn't it.
                Kind::Pack if item.status != Status::Done => return Ok(()),
                Kind::Video if item.status != Status::Done => {
                    for file in videos::leftovers(&item.path) {
                        let _ = std::fs::remove_file(file);
                    }
                    return Ok(());
                }
                Kind::Torrent | Kind::Pack | Kind::Video => None,
                Kind::File => Some(&item.path),
                Kind::Extract => item.archive.as_ref(),
            };
            let unfinished = file.filter(|_| item.status != Status::Done && !item.unpack);
            if let Some(file) = unfinished {
                let _ = std::fs::remove_file(naming::part_path(file));
                let _ = std::fs::remove_file(state::state_path(file));
            } else if files && item.own && item.path.exists() {
                trash::delete(&item.path)?;
            }
            // An archive that is there but not extracted to its end goes with its files.
            if let Some(archive) = item
                .archive
                .as_ref()
                .filter(|a| files && !item.local && a.exists())
            {
                trash::delete(archive)?;
            }
            if item.kind == Kind::Extract && item.own {
                // Nothing came out: only when it is empty.
                let _ = std::fs::remove_dir(&item.path);
            }
            anyhow::Ok(())
        })
        .await?
    }

    /// Take `settings` over, those that are right; downloads already running keep theirs but for
    /// the speed limit.
    pub fn set(&self, settings: Settings) -> anyhow::Result<()> {
        let settings = settings.checked()?;
        let again = self.swarm.outdated(&settings);
        let (swarm, new) = (self.swarm.clone(), settings.clone());
        self.rt.spawn(async move { swarm.set(&new).await });
        self.limiter.set(rate(settings.limit));
        let mut inner = self.lock();
        // Those of a category that is gone.
        for at in 0..inner.items.len() {
            let i = &inner.items[at];
            if !settings.categories.iter().any(|c| c.id == i.category) {
                let category = settings.category(&i.name, &i.url).to_owned();
                inner.items[at].category = category;
            }
        }
        if again {
            // Torrents go on in a session of the new kind.
            let Inner { items, jobs, .. } = &mut *inner;
            for i in items.iter_mut().filter(|i| i.kind == Kind::Torrent) {
                if let Some(job) = jobs.get(&i.id).filter(|j| !j.work.sharing()) {
                    job.work.cancel();
                    i.status = Status::Queued;
                }
            }
        }
        inner.settings = settings;
        inner.changed = true;
        drop(inner);
        self.videos.follow(&self.net());
        Ok(())
    }

    /// How large the file at `url` is, when its server says so.
    pub async fn size_of(&self, url: &str) -> Option<u64> {
        let url = Url::parse(url).ok()?;
        let opts = self.options(&self.settings(), &url);
        let client = mdm_engine::download::http_client(&opts, &url).ok()?;
        let asked = client.head(url).timeout(Duration::from_secs(15));
        let answer = asked.send().await.ok()?.error_for_status().ok()?;
        let size = answer.headers().get(reqwest::header::CONTENT_LENGTH)?;
        size.to_str().ok()?.parse().ok().filter(|n| *n > 0)
    }

    /// Where the download `id` was saved.
    pub fn path(&self, id: u64) -> Option<PathBuf> {
        let inner = self.lock();
        let item = inner.items.iter().find(|i| i.id == id)?;
        Some(item.path.clone())
    }

    /// Stop everything, to be gone on with next time; waits a moment for it to be written down.
    pub fn close(&self) {
        let mut inner = self.lock();
        for j in inner.jobs.values() {
            j.work.cancel();
        }
        let until = Instant::now() + Duration::from_secs(3);
        while Instant::now() < until && inner.jobs.values().any(|j| !ended(j.work.snapshot().state))
        {
            std::thread::sleep(Duration::from_millis(20));
        }
        mdm_tools::proc::end_all();
        // What was shared is to be shared on.
        let stop = async { tokio::time::timeout(Duration::from_secs(3), self.swarm.stop()).await };
        // On a thread of its own: this one may be the runtime's.
        std::thread::scope(|s| {
            s.spawn(|| self.rt.block_on(stop));
        });
        self.peeks.clear();
        self.save(&mut inner);
    }
}

impl Inner {
    /// Take over what the running downloads came to: each that stopped, with its name and
    /// whether it went well if that was for good.
    fn update(&mut self) -> Vec<Option<(String, bool)>> {
        let Inner {
            items,
            jobs,
            waits,
            passwords,
            settings,
            ..
        } = self;
        let mut ended_now = Vec::new();
        jobs.retain(|id, job| {
            let Some(item) = items.iter_mut().find(|i| i.id == *id) else {
                return false;
            };
            job.snap = job.work.snapshot();
            let snap = &job.snap;
            let (mut size, mut downloaded) = (snap.size, snap.downloaded);
            if let Work::Unpack(u, _) = &job.work {
                item.files = u.files();
            }
            if let Work::Torrent(t, _) = &job.work {
                job.speed = t.now().down as f64;
            }
            if let Work::Extract(x) = &job.work {
                let (here, here_bytes) = x.here();
                item.files = here + x.fetch.done_count() as u64;
                // Without ranges the numbers are the archive's own.
                if snap.resumable != Some(false) {
                    size = size.map(|s| s + here_bytes);
                    downloaded += here_bytes;
                }
            }
            item.size = size.or(item.size);
            if snap.state != State::Probing {
                item.downloaded = downloaded;
            }
            let (bytes, at) = job.seen;
            let passed = at.elapsed().as_secs_f64();
            if passed >= 0.5 && !matches!(job.work, Work::Torrent(..)) {
                let now = item.downloaded.saturating_sub(bytes) as f64 / passed;
                job.speed = if job.speed == 0.0 {
                    now
                } else {
                    job.speed * 0.7 + now * 0.3
                };
                job.seen = (item.downloaded, Instant::now());
            }
            if !ended(snap.state) {
                return true;
            }
            let name = item.name.clone();
            ended_now.push(match snap.state {
                // The archive is there: its files are next.
                State::Done if item.archive.is_some() && !item.unpack => {
                    item.archive = snap.file.clone().or(item.archive.take());
                    item.unpack = true;
                    (item.size, item.downloaded, item.tries) = (None, 0, 0);
                    if item.status == Status::Active {
                        item.status = Status::Queued;
                    }
                    None
                }
                State::Done => {
                    item.status = Status::Done;
                    passwords.remove(id);
                    item.tries = 0;
                    item.finished = Some(now());
                    item.downloaded = item.size.unwrap_or(item.downloaded);
                    match &job.work {
                        Work::Torrent(..) => {}
                        Work::Video(..) => {
                            item.path = snap.file.clone().unwrap_or(item.path.clone());
                            let made = std::fs::metadata(&item.path).ok().map(|m| m.len());
                            item.size = made.or(item.size);
                            item.downloaded = item.size.unwrap_or(0);
                        }
                        Work::File(_) => item.path = snap.file.clone().unwrap_or(item.path.clone()),
                        Work::Unpack(u, _) => {
                            if let Some(End::Done(left_out)) = u.end() {
                                item.skipped = left_out;
                            }
                            if item.kind == Kind::Pack {
                                item.size = std::fs::metadata(&item.path).ok().map(|m| m.len());
                                item.downloaded = item.size.unwrap_or(0);
                            }
                            (item.archive, item.unpack) = (None, false);
                            if std::mem::take(&mut item.here) {
                                // Among the user's own files: never to be deleted as a whole.
                                item.own = false;
                                item.path.pop();
                            }
                        }
                        Work::Extract(x) => {
                            let skipped = x.fetch.skipped().into_iter();
                            item.skipped = skipped.map(|(n, why)| format!("{n}: {why}")).collect();
                            match x.fetch.left_out() {
                                0 => {}
                                n => item.skipped.push(format!("{n} links or unsafe names")),
                            }
                        }
                    }
                    Some((name, true))
                }
                State::Failed => {
                    item.error = snap.failure.as_ref().map(said).or(snap.error.clone());
                    let passing = snap.failure.as_ref().filter(|e| e.transient());
                    match passing.filter(|_| item.tries < settings.retries) {
                        Some(e) if item.status == Status::Active => {
                            item.tries += 1;
                            item.status = Status::Queued;
                            let wait = download_retry_wait(e, item.tries);
                            waits.insert(item.id, Instant::now() + wait);
                            None
                        }
                        _ => {
                            item.status = Status::Failed;
                            Some((name, false))
                        }
                    }
                }
                // Paused, or asked to go on again while it was stopping.
                _ => {
                    if item.status == Status::Active {
                        item.status = Status::Paused;
                    }
                    None
                }
            });
            false
        });
        ended_now
    }

    fn view(&self) -> View<'_> {
        let items = self.items.iter().map(|item| {
            let job = self.jobs.get(&item.id);
            let share = |n: u64| n as f64 / item.size.unwrap_or(0).max(1) as f64;
            let torrent = job.and_then(|j| match &j.work {
                Work::Torrent(t, _) => Some(t.now()),
                _ => None,
            });
            let parts = match job {
                _ if torrent.as_ref().is_some_and(|t| !t.parts.is_empty()) => torrent
                    .as_ref()
                    .map(|t| t.parts.clone())
                    .unwrap_or_default(),
                Some(j) if matches!(j.work, Work::File(_)) && j.snap.segments.len() > 1 => {
                    let there = j.snap.segments.iter().filter(|s| s.cursor > s.start);
                    there.map(|s| (share(s.start), share(s.cursor))).collect()
                }
                _ if item.status == Status::Done => vec![(0.0, 1.0)],
                _ => vec![(0.0, share(item.downloaded).min(1.0))],
            };
            Row {
                item,
                speed: job.map_or(0, |j| j.speed as u64),
                up: torrent.as_ref().map_or(0, |t| t.up),
                uploaded: torrent.as_ref().map_or(0, |t| t.uploaded),
                // Not before its numbers are in the item too ([`Inner::update`]).
                doing: match job.map(|j| &j.work) {
                    Some(Work::Video(v, _)) => videos::doing(v),
                    _ => None,
                },
                sharing: torrent.as_ref().is_some_and(|t| t.sharing)
                    && item.size.is_some_and(|size| item.downloaded >= size),
                connections: torrent.as_ref().map(|t| t.peers).unwrap_or_else(|| {
                    job.map_or(0, |j| {
                        use mdm_engine::download::ConnStatus::Receiving;
                        let open = j.snap.connections.iter();
                        open.filter(|c| matches!(c.status, Receiving)).count()
                    })
                }),
                parts,
            }
        });
        View {
            items: items.collect(),
            settings: &self.settings,
            free: self.free,
        }
    }
}

fn ended(state: State) -> bool {
    matches!(state, State::Done | State::Failed | State::Cancelled)
}

/// `name` in `folder`, or the first `name (n)` that neither is there nor `taken`.
fn free_name(folder: &Path, name: &str, taken: impl Fn(&Path) -> bool) -> PathBuf {
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    };
    std::iter::once(folder.join(name))
        .chain((1..).map(|n| folder.join(format!("{stem} ({n}){ext}"))))
        .find(|p| !p.exists() && !taken(p))
        .expect("a free name")
}

/// An address as typed or pasted.
fn address(text: &str) -> anyhow::Result<Url> {
    let text = text.trim();
    let url = Url::parse(text).or_else(|_| Url::parse(&format!("https://{text}")));
    match url {
        Ok(u) if matches!(u.scheme(), "http" | "https") && u.has_host() => Ok(u),
        _ => bail!("That isn't a web address. It should start with http:// or https://"),
    }
}

/// Ask as the browser does that `ask` is from: its sign-in, its page, its name.
fn as_the_browser(ask: Option<&Ask>, opts: &mut Options) -> HeaderMap {
    let mut headers = HeaderMap::new();
    let Some(ask) = ask else { return headers };
    for (name, value) in [(REFERER, &ask.referrer), (COOKIE, &ask.cookies)] {
        let value = value.as_deref().filter(|v| !v.is_empty());
        if let Some(value) = value.and_then(|v| HeaderValue::from_str(v).ok()) {
            headers.insert(name, value);
        }
    }
    if let Some(agent) = ask
        .agent
        .as_ref()
        .filter(|a| HeaderValue::from_str(a).is_ok())
    {
        opts.speak_as(agent.clone());
    }
    opts.browser_final = ask.final_url.as_ref().and_then(|u| u.parse().ok());
    headers
}

/// Why a download failed, as FlowZip says it.
fn said(e: &Error) -> String {
    match e {
        Error::GotWebPage | Error::NotTheFile { .. } => {
            "the site sent a web page instead of the file. The link may have expired or need a \
             sign-in: get a fresh link from your browser"
                .into()
        }
        Error::BotCheck => "the site only lets browsers download this file".into(),
        Error::LinkExpired => "the link has expired: get a fresh one and add it again".into(),
        e => e.to_string(),
    }
}

fn rate(kb: u64) -> Option<u64> {
    (kb > 0).then(|| kb.saturating_mul(1024))
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    since.unwrap_or_default().as_secs()
}
