//! The downloads: started, paused, kept between runs and shown to the window. Each is the
//! engine's own (`flowzip_engine::Download`) or a ZIP extracted as it arrives
//! (`flowzip::Extraction`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context as _, bail};
use flowzip::Extraction;
use flowzip::care;
use flowzip::pack;
use flowzip::unpack::{self, End, How, Unpacking, can_unpack, is_archive};
use flowzip_engine::download::{FileHook, Snapshot, State, download_retry_wait};
use flowzip_engine::limiter::Limiter;
use flowzip_engine::remotezip::{self, Problem};
use flowzip_engine::{Destination, Download, Error, Options, Request, disk, naming, state};
use flowzip_tools::video::VideoJob;
use flowzip_torrent::Source;
use reqwest::header::{COOKIE, HeaderMap, HeaderValue, REFERER};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::browser::Ask;
use crate::convert::{self, Converting, Make};
use crate::peek::Peeks;
use crate::player;
use crate::queues::{self, Mode, Queue, Then};
use crate::settings::{self, Settings, is_junk};
use crate::torrents::{self, Swarm, Transfer, Tune};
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
    /// A video or a song made of the user's own.
    Convert,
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
    /// [`Order::remove`]: the user's own archive goes once its files are out.
    #[serde(default)]
    pub remove: bool,
    /// What a ZIP is made of, and how hard it is pressed.
    #[serde(default)]
    pub sources: Vec<PathBuf>,
    #[serde(default)]
    pub press: Press,
    /// What it is made of is made into a 7z, not a ZIP; and in files of at most so many bytes.
    #[serde(default)]
    pub seven: bool,
    #[serde(default)]
    pub split: Option<u64>,
    /// The ZIP is there: `sources` are put into it, and these files and folders taken out.
    #[serde(default)]
    pub without: Option<Vec<String>>,
    /// The archive is a damaged ZIP: what can still be had of it.
    #[serde(default)]
    pub rescue: bool,
    /// What is made of the first of `sources`.
    #[serde(default)]
    pub make: Option<Make>,
    /// How a video is to be had ([`Quality::selector`]).
    #[serde(default)]
    pub quality: Option<String>,
    /// It is to have a password, which is kept nowhere.
    #[serde(default)]
    pub sealed: bool,
    /// A torrent's name among all torrents, and the folder its files are laid out in.
    #[serde(default)]
    pub torrent: Option<(String, PathBuf)>,
    /// The queue it is in ([`Queue::id`]).
    #[serde(default)]
    pub queue: Option<u64>,
    /// It doesn't wait for its queue: the user had it start by itself.
    #[serde(default)]
    pub now: bool,
    /// What is done once it is.
    #[serde(default)]
    pub then: Then,
    #[serde(default)]
    pub tune: Tune,
    /// A torrent of the user's own files, which are only given to others and never deleted.
    #[serde(default)]
    pub mine: bool,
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
    queues: Vec<Queue>,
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
    /// A web page's video that can be played already.
    early: bool,
}

#[derive(Serialize)]
pub struct View<'a> {
    items: Vec<Row<'a>>,
    settings: &'a Settings,
    /// Bytes free where downloads go.
    free: Option<u64>,
    queues: &'a [Queue],
    /// What is about to be done with the computer, and in how many seconds.
    power: Option<(Then, u64)>,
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
    /// The videos of a list, or the links on a page: what each is called and where it is.
    pub many: Option<Vec<(String, String)>>,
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
    /// Such a one is deleted, with its other volumes, once all of its files are out. Not when
    /// only some are picked.
    #[serde(default)]
    pub remove: bool,
    #[serde(default)]
    pub password: Option<String>,
    /// The one of [`Look::video`] that was chosen.
    #[serde(default)]
    pub quality: Option<Quality>,
    /// The torrent [`Look::torrent`] said.
    #[serde(default)]
    pub torrent: Option<String>,
    #[serde(default)]
    pub queue: Option<u64>,
    /// Start it, or the queue it goes into, now; or not yet. None: as the settings have it, and
    /// in a queue as that has it.
    #[serde(default)]
    pub start: Option<bool>,
    #[serde(default)]
    pub then: Then,
    /// [`Order::local`]: a damaged ZIP, of which what is whole is to be had.
    #[serde(default)]
    pub rescue: bool,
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
    #[serde(default)]
    pub seven: bool,
    /// MB each of its files has at most; None: all in one.
    #[serde(default)]
    pub split: Option<u64>,
}

/// What happened since the last [`Manager::tick`].
#[derive(Debug, Default)]
pub struct Tick {
    /// Something is to be shown differently.
    pub changed: bool,
    pub running: bool,
    /// The downloads that ended for good: their names, and whether they went well.
    pub ended: Vec<(String, bool)>,
    /// Those of them that went well and were downloaded, by their numbers, unless they are opened or
    /// shown in their folder by themselves.
    pub finished: Vec<u64>,
    /// As `ended`, of the user's own archives, which were only extracted.
    pub extracted: Vec<(String, bool)>,
    /// The last one that was running or waiting did.
    pub all_done: bool,
    /// Something runs, or will by itself.
    pub busy: bool,
    /// What was downloaded and is to be opened, or with true shown in its folder.
    pub open: Vec<(PathBuf, bool)>,
    /// What is to be done now that all is downloaded.
    pub then: Then,
    /// The user is to be asked whether that may be done ([`View::power`]).
    pub asks: bool,
}

enum Work {
    File(Download),
    Extract(Extraction),
    Unpack(Unpacking, Url),
    Torrent(Transfer, Url),
    Video(Box<VideoJob>, Url),
    Convert(Converting, Url),
}

impl Work {
    fn snapshot(&self) -> Snapshot {
        match self {
            Work::File(d) => d.snapshot(),
            Work::Extract(x) => x.fetch.snapshot(),
            Work::Unpack(u, url) => unpacking(u, url),
            Work::Torrent(t, url) => transferring(t, url),
            Work::Video(v, url) => watching(v, url),
            Work::Convert(c, url) => converting(c, url),
        }
    }

    fn cancel(&self) {
        match self {
            Work::File(d) => d.cancel(),
            Work::Extract(x) => x.fetch.cancel(),
            Work::Unpack(u, _) => u.stop(),
            Work::Torrent(t, _) => t.stop(),
            Work::Video(v, _) => v.stop(),
            Work::Convert(c, _) => c.stop(),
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
    use flowzip_tools::video::State as Video;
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

/// A video that is made into another, shown as a download is.
fn converting(c: &Converting, url: &Url) -> Snapshot {
    let (state, error) = match c.end() {
        None => (State::Downloading, None),
        Some(convert::End::Done) => (State::Done, None),
        Some(convert::End::Stopped) => (State::Cancelled, None),
        Some(convert::End::Failed(why)) => (State::Failed, Some(why)),
    };
    plain(url, state, error, c.far(), Some(1000))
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

/// What is played of a download on its way.
#[derive(Clone, Debug)]
pub struct Film {
    pub name: String,
    /// None: only its end tells.
    pub size: Option<u64>,
    /// Where it is once it is finished; for a web page's video, before its picture and sound are
    /// joined.
    pub path: PathBuf,
    of: Of,
}

impl Film {
    /// It is the sound beside a picture.
    pub fn is_sound(&self) -> bool {
        self.of == Of::Sound
    }
}

/// What a [`Film`] is of its download.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Of {
    All,
    /// This file of a torrent.
    Torrent(usize),
    /// A web page's video, before it is made into its file.
    Picture,
    /// The sound beside that, which is there already.
    Sound,
}

/// Where the bytes of a [`Film`] from some place on are to be had.
pub enum Place {
    /// In the file that is to be at this path, or is already: this many.
    Disk(PathBuf, u64),
    /// In the file that was opened when it was begun to be played: the tools for videos remove it
    /// once they are done with it. All of it is there.
    Kept,
    /// In the running torrent of this name, its file of this number.
    Torrent(String, usize),
    /// Nowhere until the download goes on.
    Nowhere,
    /// It was taken off the list.
    Gone,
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
    torrents: HashMap<String, flowzip_torrent::Meta>,
    asks: HashMap<u64, Ask>,
    /// The passwords of archives being extracted. Never written down either.
    passwords: HashMap<u64, String>,
    saved_at: Option<Instant>,
    /// Shown or kept differently since the last [`Manager::tick`].
    changed: bool,
    free: Option<u64>,
    queues: Vec<Queue>,
    /// The queues whose hours it is, and the speed limit of this hour.
    in_hours: HashSet<u64>,
    /// Those of them the user stopped.
    halted: HashSet<u64>,
    limited: Option<u64>,
    /// What the film that was last begun to be played is of its torrent, from 0 to 1.
    span: (f64, f64),
    /// What is done once nothing is downloading any more.
    after: Then,
    /// What is about to be done with the computer, and when.
    power: Option<(Then, Instant)>,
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
            // One in a queue with hours of its own waits for those.
            let timed = |q: &Queue| Some(q.id) == i.queue && q.hours.is_some();
            let waits = !i.now && saved.queues.iter().any(timed);
            if matches!(i.status, Status::Active | Status::Queued) {
                i.status = match saved.settings.continue_on_open || waits {
                    true => Status::Queued,
                    false => Status::Paused,
                };
            }
            if i.category.is_empty() {
                i.category = saved.settings.category(&i.name, &i.url).to_owned();
            }
        }
        for q in saved.queues.iter_mut().filter(|q| q.hours.is_some()) {
            // It starts if these are its hours.
            q.running = false;
        }
        let manager = Manager {
            limiter: Arc::new(Limiter::new(rate(saved.settings.limit_now()))),
            inner: Mutex::new(Inner {
                items: saved.items,
                settings: saved.settings,
                queues: saved.queues,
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
    pub fn net(&self) -> Options {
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
        self.by_the_clock(&mut inner);
        let ended = inner.update();
        // One that is only shared takes nobody's turn.
        let running = inner.jobs.values().filter(|j| !j.work.sharing()).count();
        // How many more may start: of those in no queue, and of each queue that runs. One that
        // downloads nothing waits for nobody.
        let downloading = |queue: Option<u64>| {
            let its = |i: &&Item| !i.local && inner.lane(i) == queue;
            let runs = |i: &&Item| inner.jobs.get(&i.id).is_some_and(|j| !j.work.sharing());
            inner.items.iter().filter(its).filter(runs).count()
        };
        let mut free: HashMap<Option<u64>, usize> = inner
            .queues
            .iter()
            .filter(|q| q.running)
            .map(|q| (Some(q.id), q.mode.at_once()))
            .chain([(None, inner.settings.at_once)])
            .map(|(queue, most)| (queue, most.saturating_sub(downloading(queue))))
            .collect();
        let next: Vec<u64> = inner
            .items
            .iter()
            .filter(|i| i.status == Status::Queued && !inner.jobs.contains_key(&i.id))
            .filter(|i| inner.waits.get(&i.id).is_none_or(|t| *t <= Instant::now()))
            .filter(|i| {
                i.local
                    || free.get_mut(&inner.lane(i)).is_some_and(|free| {
                        let turn = *free > 0;
                        *free -= usize::from(turn);
                        turn
                    })
            })
            .map(|i| i.id)
            .collect();
        for id in &next {
            self.start(&mut inner, *id);
        }
        let ended_ids: Vec<_> = ended.iter().flatten().map(|e| (e.0, e.2)).collect();
        let finished = ended_ids.iter().filter(|(id, well)| {
            let is = |i: &Item| i.id == *id && !i.local && !i.then.is_for_the_file();
            *well && inner.items.iter().any(is)
        });
        let finished = finished.map(|e| e.0).collect();
        let open = inner.settle(&ended_ids);
        let structural =
            std::mem::take(&mut inner.changed) || !ended.is_empty() || !next.is_empty();
        let shown = !inner.jobs.is_empty();
        let due = shown && inner.saved_at.is_none_or(|t| t.elapsed() > SAVE_EVERY);
        if structural || due {
            inner.free = disk::volume_of(&inner.settings.folder).map(|v| v.free);
            self.save(&mut inner);
        }
        let left = inner.items.iter().any(|i| inner.is_left(i));
        let then = inner.countdown(left);
        let own = |id: u64| {
            let is = |i: &Item| i.id == id && i.local && i.kind == Kind::Extract;
            inner.items.iter().any(is)
        };
        let (mut extracted, mut theirs) = (Vec::new(), Vec::new());
        for (id, name, well) in ended.into_iter().flatten() {
            let to = if own(id) { &mut extracted } else { &mut theirs };
            to.push((name, well));
        }
        Tick {
            busy: left || inner.after != Then::Nothing || then != Then::Nothing,
            asks: inner.power.is_some(),
            open,
            then,
            changed: structural || shown || inner.power.is_some(),
            running: running > 0,
            all_done: !(theirs.is_empty() && extracted.is_empty()) && !left,
            ended: theirs,
            finished,
            extracted,
        }
    }

    fn save(&self, inner: &mut Inner) {
        inner.saved_at = Some(Instant::now());
        let saved = Saved {
            items: inner.items.clone(),
            settings: inner.settings.clone(),
            queues: inner.queues.clone(),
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
        opts.speed_limit = rate(item.tune.limit);
        let headers = as_the_browser(inner.asks.get(&id), &mut opts);
        let _in = self.rt.enter();
        let work = match (item.kind, &item.archive) {
            (Kind::Extract, Some(archive)) if item.unpack && !item.rescue => Ok(Work::Unpack(
                {
                    let how = How {
                        keep,
                        local: item.local,
                        password: inner.passwords.get(&id).cloned(),
                        picked: item.picked.clone(),
                        spill: item.here,
                        remove: item.remove,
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
            (Kind::Extract, Some(archive)) if item.rescue => {
                item.downloaded = 0;
                let rescuing = care::rescue(archive.clone(), item.path.clone());
                Ok(Work::Unpack(rescuing, item.url.clone()))
            }
            (Kind::Pack, _) if item.sealed && !inner.passwords.contains_key(&id) => {
                item.status = Status::Failed;
                item.error = Some(
                    "FlowZip was closed, and it doesn't keep passwords: create the ZIP again"
                        .into(),
                );
                return;
            }
            (Kind::Pack, _) if item.without.is_some() => {
                let how = pack::How {
                    password: inner.passwords.get(&id).cloned(),
                    skip: skip_junk.then_some(is_junk),
                    ..pack::How::default()
                };
                item.downloaded = 0;
                let without = item.without.clone().unwrap_or_default();
                let changing = pack::change(item.path.clone(), without, item.sources.clone(), how);
                Ok(Work::Unpack(changing, item.url.clone()))
            }
            (Kind::Pack, _) => {
                let how = pack::How {
                    seven: item.seven,
                    split: item.split,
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
            (Kind::Convert, _) => {
                item.downloaded = 0;
                let from = item.sources.first().cloned().unwrap_or_default();
                match (self.videos.ffmpeg(), item.make) {
                    (Some(ffmpeg), Some(make)) => {
                        let making = Converting::start(ffmpeg, from, item.path.clone(), make);
                        Ok(Work::Convert(making, item.url.clone()))
                    }
                    _ => Err(anyhow::anyhow!(
                        "The tools for videos are missing. Convert it again to get them"
                    )),
                }
            }
            (Kind::Torrent, _) => {
                let (hash, folder) = item.torrent.clone().unwrap_or_default();
                let (swarm, picked) = (self.swarm.clone(), item.picked.clone());
                let mut settings = inner.settings.clone();
                if item.mine {
                    settings.share_ratio = -1.0;
                }
                let tune = item.tune.clone();
                let transfer = Transfer::start(swarm, hash, folder, picked, settings, tune);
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
                    let _ = flowzip_extract::clear_staging(&item.path);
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
    pub async fn add_all(&self, links: &[String], queue: Option<u64>) -> usize {
        let mut missed = 0;
        for url in links {
            let ask = Ask {
                url: url.clone(),
                ..Ask::default()
            };
            let look = self.look_as(url, Some(&ask)).await;
            let added = look.and_then(|look| {
                if look.many.is_some() {
                    bail!("It is a page of many");
                }
                self.add(Order {
                    queue,
                    ..self.usual(&look)
                })
            });
            missed += usize::from(added.is_err());
        }
        missed
    }

    /// Download `link`, which a feed has, as usual or into `queue`.
    pub async fn add_from_feed(&self, link: &str, queue: Option<u64>) -> anyhow::Result<u64> {
        let look = self
            .look_as(
                link,
                Some(&Ask {
                    url: link.to_owned(),
                    ..Ask::default()
                }),
            )
            .await?;
        if look.again || look.many.is_some() {
            bail!("It is in the list already, or a page of many.");
        }
        let queue = queue.filter(|q| self.lock().queues.iter().any(|o| o.id == *q));
        self.add(Order {
            queue,
            ..self.usual(&look)
        })
    }

    /// Download the videos `picked` (what each is called, and its page), at most `height` high; or
    /// with 0 only their sound.
    pub fn add_videos(
        &self,
        picked: Vec<(String, String)>,
        height: u32,
        queue: Option<u64>,
    ) -> anyhow::Result<usize> {
        let settings = self.settings();
        let quality = match height {
            0 => Quality {
                label: String::new(),
                selector: "ba[ext=m4a]/ba".into(),
                ext: "m4a".into(),
                size: None,
            },
            h => Quality {
                label: String::new(),
                selector: format!(
                    "bv*[height<={h}][ext=mp4]+ba[ext=m4a]/bv*[height<={h}]+ba/b[height<={h}]/b"
                ),
                ext: "mp4".into(),
                size: None,
            },
        };
        let mut added = 0;
        for (name, page) in picked {
            let url = address(&page)?;
            let file = format!("a.{}", quality.ext);
            self.add(Order {
                name,
                category: settings.category(&file, &url).to_owned(),
                url,
                size: None,
                kind: Kind::Video,
                folder: None,
                picked: None,
                offer: None,
                local: false,
                here: false,
                remove: false,
                password: None,
                quality: Some(quality.clone()),
                torrent: None,
                queue,
                start: None,
                then: Then::Nothing,
                rescue: false,
            })?;
            added += 1;
        }
        Ok(added)
    }

    /// A page of many: the videos of a list, or its links.
    fn look_of_many(
        &self,
        url: Url,
        name: String,
        many: Vec<(String, String)>,
        video: bool,
        note: Option<String>,
    ) -> Look {
        Look {
            category: if video { "video" } else { "other" }.into(),
            name,
            url,
            size: None,
            zip: false,
            later: false,
            torrent: None,
            local: false,
            locked: false,
            // Only that they are videos: which there are of each isn't known.
            video: video.then(Vec::new),
            files: None,
            unsafe_names: 0,
            note,
            again: false,
            many: Some(many),
            offer: None,
        }
    }

    /// What the extension shows of the list: those on their way and the last to finish.
    pub fn brief(&self) -> serde_json::Value {
        self.brief_of(6)
    }

    /// [`Manager::brief`], of the first `most`.
    pub fn brief_of(&self, most: usize) -> serde_json::Value {
        self.view(|v| {
            let mut rows: Vec<_> = v.items.iter().collect();
            let done = |r: &Row| r.item.status == Status::Done || r.sharing;
            rows.sort_by_key(|r| (done(r), std::cmp::Reverse(r.item.id)));
            let rows = rows.iter().take(most).map(|r| {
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
        debug_assert!(look.many.is_none(), "which of them is for the user to say");
        let extract = look.zip && settings.extract || look.later && settings.unpack;
        Order {
            torrent: look.torrent.clone(),
            local: look.local,
            here: false,
            remove: false,
            password: None,
            quality: look.video.as_ref().and_then(|v| v.first().cloned()),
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
            queue: None,
            start: None,
            then: Then::Nothing,
            rescue: false,
        }
    }

    /// What the .torrent file at `path` holds.
    pub async fn look_at_file(&self, path: &Path) -> anyhow::Result<Look> {
        let bytes =
            flowzip_torrent::read_file(path).with_context(|| format!("{}", path.display()))?;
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
            name: flowzip_extract::base_name(path),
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
            many: None,
            offer: None,
        })
    }

    /// The video on the web page `page`.
    async fn look_at_video(&self, page: &Url, settings: &Settings) -> anyhow::Result<Look> {
        let found = match self.videos.look(page).await? {
            videos::Found {
                many: Some((title, all, note)),
                ..
            } => {
                return Ok(self.look_of_many(page.clone(), title, all, true, note));
            }
            found => found,
        };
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
            many: None,
            offer: None,
        })
    }

    async fn look_at_torrent(&self, source: &Source) -> anyhow::Result<Look> {
        let settings = self.settings();
        let meta = self.swarm.look(source, &settings).await?;
        let link = flowzip_torrent::magnet_link(&meta.torrent).context("the torrent is damaged")?;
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
            many: None,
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
        // A player's stream, as the extension saw the page load it: the video tools get it.
        if is_stream(url.path()) {
            return self.look_at_video(&url, &settings).await;
        }
        let mut opts = self.options(&settings, &url);
        let headers = as_the_browser(ask, &mut opts);
        let again = self.lock().items.iter().any(|i| i.url == url);
        let info = flowzip_engine::probe(url.clone(), headers.clone(), &opts)
            .await
            .map_err(|e| anyhow::anyhow!(said(&e)))?;
        if is_stream(&info.file_name) {
            return self.look_at_video(&url, &settings).await;
        }
        if info.web_page {
            // A download of the browser's that is a page here, such as one to sign in on.
            if ask.is_some() {
                bail!("That link opens a web page, not a file");
            }
            let video = self.look_at_video(&url, &settings).await;
            return match video {
                Err(e) if e.to_string() != videos::NO_TOOLS || !is_video_site(&url) => {
                    // No video there, but maybe links to what can be downloaded.
                    let page =
                        flowzip_engine::download::page_links(url.clone(), headers, &opts).await;
                    let links: Vec<_> = page.map(|p| p.1).unwrap_or_default();
                    let files: Vec<_> = links.iter().filter_map(file_link).collect();
                    match files.is_empty() {
                        true => Err(e),
                        false => {
                            let name = url.host_str().unwrap_or_default().to_owned();
                            Ok(self.look_of_many(url, name, files, false, None))
                        }
                    }
                }
                video => video,
            };
        }
        if info.file_name.to_lowercase().ends_with(".torrent") {
            let client = flowzip_engine::download::http_client(&opts, &url)?;
            let answer = client
                .get(url)
                .headers(headers)
                .send()
                .await?
                .error_for_status()?;
            if answer
                .content_length()
                .is_some_and(|n| n > flowzip_torrent::MAX_TORRENT_FILE)
            {
                bail!("That .torrent file is too large to be one.");
            }
            let mut answer = answer;
            let mut bytes = Vec::new();
            while let Some(part) = answer.chunk().await? {
                bytes.extend_from_slice(&part);
                if bytes.len() as u64 > flowzip_torrent::MAX_TORRENT_FILE {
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
            // Only the web gives parts of a file as they are asked for.
            zip: url.scheme().starts_with("http")
                && info.file_name.to_lowercase().ends_with(".zip"),
            later: can_unpack(&info.file_name),
            category: settings.category(&info.file_name, &url).to_owned(),
            again,
            many: None,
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
        if let Some(queue) = order.queue
            && !inner.queues.iter().any(|q| q.id == queue)
        {
            bail!("That queue was deleted.");
        }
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
        let own = settings.own_folder;
        // In a queue it waits for its turn, and that for the queue to be started.
        let start_now = order.queue.is_some() || order.start.unwrap_or(settings.start_now);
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
            Kind::Pack | Kind::Convert => bail!("that is made of files, not of a link"),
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
            remove: order.remove && local.is_some() && order.picked.is_none(),
            sources: Vec::new(),
            press: Press::default(),
            seven: false,
            split: None,
            without: None,
            rescue: order.rescue && local.is_some(),
            make: None,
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
            queue: order.queue,
            now: false,
            then: order.then,
            tune: Tune::default(),
            mine: false,
        });
        if order.start == Some(true)
            && let Some(q) = inner.queues.iter_mut().find(|q| Some(q.id) == order.queue)
        {
            q.running = true;
        }
        inner.changed = true;
        Ok(id)
    }

    /// Extract the user's own archive at `path` without a question, its files beside it or in a
    /// folder. It goes afterwards if the settings say so. None: it needs a password.
    pub async fn extract(&self, path: &Path, here: bool) -> anyhow::Result<Option<u64>> {
        let look = self.look_at_archive(path, None).await?;
        if look.locked {
            return Ok(None);
        }
        let order = Order {
            kind: Kind::Extract,
            size: look.files.as_ref().map(|f| f.iter().map(|f| f.1).sum()),
            here,
            remove: self.settings().remove_archive,
            ..self.usual(&look)
        };
        self.add(order).map(Some)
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
        self.pack_as(order, |_| {})
    }

    /// [`Manager::pack`], what is added to the list being changed by `as_it_is` first.
    fn pack_as(&self, order: PackOrder, as_it_is: impl FnOnce(&mut Item)) -> anyhow::Result<u64> {
        if order.sources.is_empty() {
            bail!("Choose some files first.");
        }
        if let Some(gone) = order.sources.iter().find(|s| !s.exists()) {
            bail!("{} was moved or deleted.", gone.display());
        }
        let name = naming::sanitize(order.name.trim());
        let end = if order.seven { ".7z" } else { ".zip" };
        let split = order.split.filter(|mb| *mb > 0).map(|mb| mb << 20);
        let name = match name.to_lowercase().strip_suffix(end) {
            Some(stem) => name[..stem.len()].to_owned(),
            None => name,
        };
        let name = if name.is_empty() { "Archive" } else { &name };
        let mut inner = self.lock();
        let path = free_name(&order.folder, &format!("{name}{end}"), |p| {
            inner.items.iter().any(|i| i.path == p) || pack::volume(p, 1).exists()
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
        let mut item = Item {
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
            remove: false,
            sources: order.sources,
            press: order.press,
            seven: order.seven,
            split,
            without: None,
            rescue: false,
            make: None,
            sealed,
            quality: None,
            torrent: None,
            queue: None,
            now: false,
            then: Then::Nothing,
            tune: Tune::default(),
            mine: false,
        };
        as_it_is(&mut item);
        inner.items.push(item);
        inner.changed = true;
        Ok(id)
    }

    /// Take the files and folders `without` out of the user's own ZIP at `path`, and put `sources`
    /// in. Returns the number it has in the list.
    pub fn change_zip(
        &self,
        path: PathBuf,
        without: Vec<String>,
        sources: Vec<PathBuf>,
        password: Option<String>,
    ) -> anyhow::Result<u64> {
        if !path.is_file() {
            bail!("The archive was moved or deleted.");
        }
        {
            let inner = self.lock();
            let changes = |i: &Item| {
                i.without.is_some()
                    && i.path == path
                    && (i.status == Status::Queued || inner.jobs.contains_key(&i.id))
            };
            if inner.items.iter().any(changes) {
                bail!("This ZIP is being changed already. Wait until that is done.");
            }
        }
        let folder = path.parent().unwrap_or(Path::new("/")).to_owned();
        let name = torrents::name_of(Path::new(path.file_name().unwrap_or_default()));
        if sources.is_empty() && without.is_empty() {
            bail!("Nothing would be changed.");
        }
        // As one that is made, but where the ZIP is.
        let order = PackOrder {
            sources: vec![path.clone()],
            name: name.clone(),
            folder,
            press: Press::Normal,
            password,
            seven: false,
            split: None,
        };
        let url = Url::from_file_path(&path).ok();
        self.pack_as(order, move |item| {
            (item.path, item.name, item.sources) = (path, name, sources);
            item.without = Some(without);
            item.url = url.unwrap_or(item.url.clone());
            // It is the user's: off the list, it isn't deleted.
            item.own = false;
        })
    }

    /// Make another of the finished download `id`, beside it. Returns its number in the list.
    pub fn convert(&self, id: u64, make: Make) -> anyhow::Result<u64> {
        if self.videos.ffmpeg().is_none() {
            bail!(videos::NO_TOOLS);
        }
        if let Make::Part { from, to } = make
            && !(from >= 0.0 && to > from)
        {
            bail!("The end has to come after the start.");
        }
        let path = self.whole(id).context("It isn't finished.")?;
        let from = player::film_in(&path).context("There is no video or song in it.")?;
        let folder = from.parent().context("It has no folder.")?.to_owned();
        let order = PackOrder {
            sources: vec![from.clone()],
            name: "a".into(),
            folder: folder.clone(),
            press: Press::Normal,
            password: None,
            seven: false,
            split: None,
        };
        let taken = |inner: &Inner, p: &Path| inner.items.iter().any(|i| i.path == p);
        let to = free_name(&folder, &make.name(&from), |p| taken(&self.lock(), p));
        let settings = self.settings();
        self.pack_as(order, move |item| {
            item.kind = Kind::Convert;
            item.name = torrents::name_of(Path::new(to.file_name().unwrap_or_default()));
            item.url = Url::from_file_path(&to).unwrap_or(item.url.clone());
            item.category = settings.category(&item.name, &item.url).to_owned();
            (item.path, item.make) = (to, Some(make));
        })
    }

    /// Whether `path` is a download's, or an archive's that is being extracted.
    pub fn is_its(&self, path: &Path) -> bool {
        let inner = self.lock();
        let its = |i: &Item| {
            i.path == path
                || i.archive.as_deref() == Some(path)
                || i.kind == Kind::Pack && its_files(i).iter().any(|p| p == path)
        };
        inner.items.iter().any(its)
    }

    /// What in the folders for downloads may not be needed any more.
    pub async fn tidy(&self) -> Vec<crate::tidy::Found> {
        let (folders, busy, some) = {
            let inner = self.lock();
            let s = &inner.settings;
            let folders = s
                .categories
                .iter()
                .map(|c| s.folder_of(&c.id))
                .chain([s.folder.clone()]);
            let runs = |i: &&Item| i.status != Status::Done || inner.jobs.contains_key(&i.id);
            let busy = inner.items.iter().filter(runs);
            let busy = busy
                .flat_map(|i| i.archive.iter().chain([&i.path]))
                .cloned();
            // Not all of these archives' files are out.
            let some = |i: &&Item| {
                i.kind == Kind::Extract && (i.picked.is_some() || !i.skipped.is_empty())
            };
            let some = inner.items.iter().filter(some).map(|i| i.path.clone());
            (
                folders.collect::<Vec<_>>(),
                busy.collect::<HashSet<_>>(),
                some.collect::<HashSet<_>>(),
            )
        };
        let look = move || crate::tidy::look(&folders, &busy, &some);
        tokio::task::spawn_blocking(look).await.unwrap_or_default()
    }

    /// Get out of the damaged ZIP at `path` what can still be had. Returns its number in the list.
    pub fn rescue(&self, path: &Path) -> anyhow::Result<u64> {
        let url = Url::from_file_path(path).map_err(|()| anyhow::anyhow!("It can't be opened"))?;
        let name = format!("{} (rescued)", flowzip_extract::base_name(path));
        self.add(Order {
            url,
            name,
            size: None,
            kind: Kind::Extract,
            category: "archive".into(),
            folder: None,
            picked: None,
            offer: None,
            local: true,
            here: false,
            remove: false,
            password: None,
            quality: None,
            torrent: None,
            queue: None,
            start: None,
            then: Then::Nothing,
            rescue: true,
        })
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
            i.now = false;
            inner.changed = true;
        }
    }

    /// Go on with a paused download, or try a failed one again. One whose queue doesn't run starts
    /// without it.
    pub fn resume(&self, id: u64) {
        let mut inner = self.lock();
        let stopped = |i: &Item| inner.queue_of(i).is_some_and(|q| !q.running);
        let now = inner.items.iter().any(|i| i.id == id && stopped(i));
        if let Some(i) = inner.items.iter_mut().find(|i| i.id == id)
            && (matches!(i.status, Status::Paused | Status::Failed)
                || i.status == Status::Queued && now)
        {
            i.now = now;
            i.status = Status::Queued;
            i.error = None;
            i.tries = 0;
            inner.waits.remove(&id);
            inner.changed = true;
        }
    }

    /// A new queue, and the number it has.
    pub fn queue_add(&self, name: &str, mode: Mode) -> anyhow::Result<u64> {
        let mut inner = self.lock();
        let name = inner.queue_name(name, None)?;
        let id = inner.queues.iter().map(|q| q.id).max().unwrap_or(0) + 1;
        inner.queues.push(Queue {
            id,
            name,
            mode,
            running: false,
            then: Then::Nothing,
            hours: None,
        });
        inner.changed = true;
        Ok(id)
    }

    /// Change what can be about the queue `new`: all but whether it runs.
    pub fn queue_set(&self, new: &Queue) -> anyhow::Result<()> {
        let mut inner = self.lock();
        let name = inner.queue_name(&new.name, Some(new.id))?;
        let q = inner.queues.iter_mut().find(|q| q.id == new.id);
        let q = q.context("That queue was deleted.")?;
        (q.name, q.mode, q.then) = (name, new.mode, new.then);
        q.hours = new.hours;
        inner.changed = true;
        Ok(())
    }

    /// Start the queue `id`, also with what was paused or failed in it, or stop it: what runs of it
    /// waits for the next time.
    pub fn queue_run(&self, id: u64, on: bool) -> anyhow::Result<()> {
        let mut inner = self.lock();
        inner.queue_run(id, on)?;
        match on {
            true => inner.halted.remove(&id),
            false => inner.halted.insert(id),
        };
        Ok(())
    }

    /// Start the queues whose hours have begun, stop those whose are over, and have the speed
    /// limit of this hour.
    fn by_the_clock(&self, inner: &mut Inner) {
        let (day, minute) = settings::clock();
        let is_in = |q: &Queue| q.hours.is_some_and(|h| h.has(day, minute));
        let now: HashSet<u64> = inner
            .queues
            .iter()
            .filter(|q| is_in(q))
            .map(|q| q.id)
            .collect();
        let before = std::mem::replace(&mut inner.in_hours, now.clone());
        // One the user stopped stays so until its next hours.
        inner
            .halted
            .retain(|id| now.contains(id) && before.contains(id));
        for q in inner
            .queues
            .iter_mut()
            .filter(|q| now.contains(&q.id) && !q.running)
        {
            let waits = |i: &Item| i.queue == Some(q.id) && i.status == Status::Queued;
            // What the user paused stays paused; what comes later in these hours starts too.
            if !inner.halted.contains(&q.id) && inner.items.iter().any(waits) {
                q.running = true;
                inner.changed = true;
            }
        }
        for id in before.difference(&now) {
            // Its hours may have been taken away, which is no reason to stop.
            if inner
                .queues
                .iter()
                .any(|q| q.id == *id && q.hours.is_some())
            {
                let _ = inner.queue_run(*id, false);
            }
        }
        let limit = inner.settings.limit_now();
        if inner.limited != Some(limit) {
            inner.limited = Some(limit);
            self.limiter.set(rate(limit));
            let (swarm, settings) = (self.swarm.clone(), inner.settings.clone());
            self.rt.spawn(async move { swarm.set(&settings).await });
        }
    }

    /// Delete the queue `id`. Its downloads stay in the list; those that waited in it are paused.
    pub fn queue_remove(&self, id: u64) {
        let mut guard = self.lock();
        let inner = &mut *guard;
        for i in inner.items.iter_mut().filter(|i| i.queue == Some(id)) {
            if i.status == Status::Queued && !i.now && !inner.jobs.contains_key(&i.id) {
                i.status = Status::Paused;
            }
            (i.queue, i.now) = (None, false);
        }
        inner.queues.retain(|q| q.id != id);
        inner.changed = true;
    }

    /// Put the download `id` into `queue`, or into none.
    pub fn assign(&self, id: u64, queue: Option<u64>) -> anyhow::Result<()> {
        let mut inner = self.lock();
        if queue.is_some() && !inner.queues.iter().any(|q| Some(q.id) == queue) {
            bail!("That queue was deleted.");
        }
        if let Some(i) = inner.items.iter_mut().find(|i| i.id == id) {
            // One that runs isn't stopped for it.
            i.now = queue.is_some() && i.status == Status::Active;
            i.queue = queue;
            inner.changed = true;
        }
        Ok(())
    }

    /// What is done once the download `id` is.
    pub fn set_then(&self, id: u64, then: Then) {
        let mut inner = self.lock();
        if let Some(i) = inner.items.iter_mut().find(|i| i.id == id) {
            i.then = then;
            inner.changed = true;
        }
    }

    /// How the download `id` is, for its page.
    pub async fn details(&self, id: u64) -> anyhow::Result<serde_json::Value> {
        let (item, snap) = {
            let inner = self.lock();
            let item = inner.items.iter().find(|i| i.id == id).cloned();
            let item = item.context("It is no longer in the list.")?;
            (item, inner.jobs.get(&id).map(|j| j.snap.clone()))
        };
        let torrent = match &item.torrent {
            Some((hash, _)) => Some(
                self.swarm
                    .details(hash, item.picked.as_deref(), &item.tune)
                    .await?,
            ),
            None => None,
        };
        let connections = snap.iter().flat_map(|s| &s.connections).map(|c| {
            use flowzip_engine::download::ConnStatus as Is;
            let how = match &c.status {
                Is::Connecting => "Connecting".to_owned(),
                Is::Receiving => "Receiving".to_owned(),
                Is::Finished => "Finished".to_owned(),
                Is::Retrying(e) => format!("Trying again: {}", said(e)),
                Is::Failed(e) => format!("Failed: {}", said(e)),
                Is::Retired { .. } | Is::Closed { .. } => "Closed".to_owned(),
            };
            (c.id, c.downloaded, c.speed, how)
        });
        let events = snap.iter().flat_map(|s| &s.events).map(|e| e.text.clone());
        Ok(serde_json::json!({
            "tune": item.tune, "connections": connections.collect::<Vec<_>>(),
            "events": events.collect::<Vec<_>>(), "torrent": torrent,
            "resumable": snap.as_ref().and_then(|s| s.resumable),
        }))
    }

    /// Set the download `id` to `tune`, also while it runs.
    pub async fn tune(&self, id: u64, tune: Tune) {
        let hash = {
            let mut inner = self.lock();
            inner.changed = true;
            let limit = rate(tune.limit);
            match inner.jobs.get(&id).map(|j| &j.work) {
                Some(Work::File(d)) => d.set_speed_limit(limit),
                Some(Work::Extract(x)) => x.fetch.set_speed_limit(limit),
                Some(Work::Video(v, _)) => v.set_speed_limit(limit),
                _ => {}
            }
            let Some(item) = inner.items.iter_mut().find(|i| i.id == id) else {
                return;
            };
            item.tune = tune.clone();
            item.torrent.as_ref().map(|t| t.0.clone())
        };
        if let Some(hash) = hash {
            self.swarm.tune(&hash, &tune).await;
        }
    }

    fn hash(&self, id: u64) -> anyhow::Result<String> {
        let inner = self.lock();
        let item = inner.items.iter().find(|i| i.id == id);
        let torrent = item.and_then(|i| i.torrent.clone());
        Ok(torrent.context("It is no longer in the list.")?.0)
    }

    /// Download only the files `picked` of the torrent `id` from now on.
    pub async fn pick(&self, id: u64, picked: Vec<String>) -> anyhow::Result<()> {
        self.swarm.pick(&self.hash(id)?, &picked).await?;
        let mut inner = self.lock();
        inner.changed = true;
        if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
            item.picked = Some(picked);
        }
        Ok(())
    }

    /// Something else about the torrent `id`: "check" what is there, "announce" it, or have it
    /// "ask" the trackers and peers in `text` too. What came of it.
    pub async fn about_torrent(&self, id: u64, what: &str, text: &str) -> anyhow::Result<usize> {
        let hash = self.hash(id)?;
        match what {
            "check" => self.swarm.check(&hash).await.map(|()| 0),
            "announce" => self.swarm.announce(&hash).await.map(|()| 0),
            _ => self.swarm.ask_too(&hash, text).await,
        }
    }

    /// Have nothing to do with the peer at `address` any more.
    pub async fn ban(&self, id: u64, address: &str) -> anyhow::Result<()> {
        let peer: std::net::SocketAddr = address.parse()?;
        let mut settings = self.settings();
        let ip = peer.ip().to_string();
        if !settings.banned.contains(&ip) {
            settings.banned.push(ip);
        }
        let hash = self.hash(id)?;
        self.swarm.set(&settings).await;
        self.set(settings)?;
        // It is let go of as the torrent begins anew, with what it has.
        self.swarm.again(&hash).await
    }

    /// Make a torrent of the user's own `from`, saved beside it, and give it to others from here
    /// on. Where the .torrent file is.
    pub async fn make_torrent(&self, from: &Path, trackers: &str) -> anyhow::Result<PathBuf> {
        let trackers = trackers.split_whitespace().map(str::to_owned).collect();
        let meta = Swarm::make(from, trackers).await?;
        let beside = from.parent().context("Choose a file or a folder.")?;
        let to = free_name(beside, &format!("{}.torrent", meta.name), |_| false);
        std::fs::write(&to, &meta.torrent).with_context(|| format!("{}", to.display()))?;
        self.swarm.keep(&meta)?;
        self.swarm
            .keep_mine(&meta, if from.is_dir() { from } else { beside })?;
        let url: Url = flowzip_torrent::magnet_link(&meta.torrent)
            .context("no link")?
            .parse()?;
        let mut inner = self.lock();
        let its = |i: &Item| {
            i.torrent
                .as_ref()
                .is_some_and(|(h, _)| *h == meta.info_hash)
        };
        if inner.items.iter().any(its) {
            return Ok(to);
        }
        // A folder's files are laid out in it, a single one in where it is.
        let inside = if from.is_dir() { from } else { beside };
        let id = inner.items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
        let size = meta.total();
        let category = inner.settings.category(&meta.name, &url).to_owned();
        inner.items.push(Item {
            id,
            url,
            name: meta.name.clone(),
            kind: Kind::Torrent,
            status: Status::Queued,
            path: from.to_owned(),
            size: Some(size),
            downloaded: 0,
            picked: None,
            files: 0,
            skipped: Vec::new(),
            error: None,
            added: now(),
            finished: None,
            category,
            own: false,
            tries: 0,
            archive: None,
            unpack: false,
            local: false,
            here: false,
            remove: false,
            sources: Vec::new(),
            press: Press::default(),
            seven: false,
            split: None,
            without: None,
            rescue: false,
            make: None,
            quality: None,
            sealed: false,
            torrent: Some((meta.info_hash.clone(), inside.to_owned())),
            queue: None,
            now: false,
            then: Then::Nothing,
            tune: Tune::default(),
            mine: true,
        });
        inner.changed = true;
        Ok(to)
    }

    /// What was about to be done with the computer: do it at once, or not at all.
    pub fn power(&self, go: bool) {
        let mut inner = self.lock();
        inner.power = inner
            .power
            .filter(|_| go)
            .map(|(what, _)| (what, Instant::now()));
        inner.changed = true;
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
            let unfinished = item.status != Status::Done && !sharing && !item.mine;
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
                Kind::Convert if item.status != Status::Done => {
                    let _ = std::fs::remove_file(convert::part(&item.path));
                    return Ok(());
                }
                Kind::Video if item.status != Status::Done => {
                    for file in videos::leftovers(&item.path) {
                        let _ = std::fs::remove_file(file);
                    }
                    return Ok(());
                }
                Kind::Torrent | Kind::Pack | Kind::Video | Kind::Convert => None,
                Kind::File => Some(&item.path),
                Kind::Extract => item.archive.as_ref(),
            };
            let unfinished = file.filter(|_| item.status != Status::Done && !item.unpack);
            if let Some(file) = unfinished {
                let _ = std::fs::remove_file(naming::part_path(file));
                let _ = std::fs::remove_file(state::state_path(file));
            } else if files && item.own && item.path.exists() {
                for file in its_files(&item) {
                    trash::delete(file)?;
                }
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
        self.limiter.set(rate(settings.limit_now()));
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

    /// Whether `url` is in the list.
    pub fn has(&self, url: &str) -> bool {
        self.lock().items.iter().any(|i| i.url.as_str() == url)
    }

    /// How large the file at `url` is, when its server says so.
    pub async fn size_of(&self, url: &str) -> Option<u64> {
        let url = Url::parse(url).ok()?;
        let opts = self.options(&self.settings(), &url);
        let client = flowzip_engine::download::http_client(&opts, &url).ok()?;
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

    /// What the finished download `id` left, to be dragged out of the window: a file, or a folder
    /// that is all its own.
    pub fn whole(&self, id: u64) -> Option<PathBuf> {
        let inner = self.lock();
        let item = inner.items.iter().find(|i| i.id == id)?;
        let sharing = inner.jobs.get(&id).is_some_and(|j| j.work.sharing());
        let own = item.kind != Kind::Extract || item.own;
        (own && (item.status == Status::Done || sharing)).then(|| item.path.clone())
    }

    /// What can be played of the download `id`, which is on its way, and the sound to play with it
    /// when that isn't in it.
    pub fn film(&self, id: u64) -> anyhow::Result<(Film, Option<Film>)> {
        const NONE: &str = "There is no video or song in it.";
        let mut inner = self.lock();
        let item = inner.items.iter().find(|i| i.id == id);
        let item = item.context("It is no longer in the list.")?;
        if item.status != Status::Active {
            bail!("Resume the download first.");
        }
        let mut span = (0.0, 1.0);
        let film = match (&item.torrent, item.kind) {
            (Some((hash, folder)), Kind::Torrent) => {
                let files = self.swarm.files(hash)?;
                let picked = |name: &String| item.picked.as_ref().is_none_or(|p| p.contains(name));
                let all: u64 = files.iter().map(|f| f.size).sum();
                let mut from = 0;
                let mut films = Vec::new();
                for (number, f) in files.iter().enumerate() {
                    let share = |n: u64| n as f64 / all.max(1) as f64;
                    let its = (share(from), share(from + f.size));
                    from += f.size;
                    let name = torrents::name_of(&f.path);
                    if !f.padding && f.size > 0 && picked(&name) {
                        films.push((number, name, f, its));
                    }
                }
                // As of a finished one: the largest video, else the first song by its name.
                let video = films.iter().filter(|f| player::is_video(&f.2.path));
                let song = films.iter().filter(|f| player::plays(&f.2.path));
                let film = video.max_by_key(|f| f.2.size);
                let (number, _, f, its) =
                    film.or_else(|| song.min_by_key(|f| &f.1)).context(NONE)?;
                span = *its;
                Film {
                    name: torrents::name_of(Path::new(f.path.file_name().unwrap_or_default())),
                    size: Some(f.size),
                    path: folder.join(&f.path),
                    of: Of::Torrent(*number),
                }
            }
            (_, Kind::File) if player::plays(&item.path) => Film {
                name: item.name.clone(),
                size: Some(item.size.filter(|size| *size > 0).context(
                    "Its server doesn't say how large it is, so it only plays once it is finished.",
                )?),
                path: item.path.clone(),
                of: Of::All,
            },
            (_, Kind::File) => bail!(NONE),
            (_, Kind::Video) => {
                let watch = match inner.jobs.get(&id).map(|j| &j.work) {
                    Some(Work::Video(v, _)) => v.watch(),
                    _ => None,
                };
                let watch = watch.context(
                    "It can't be played yet: its picture comes once its sound is there.",
                )?;
                let name = item.path.file_name().unwrap_or_default();
                let picture = Film {
                    name: torrents::name_of(Path::new(name)),
                    size: watch.size,
                    path: watch.path,
                    of: Of::Picture,
                };
                let sound = watch.sound.map(|path| {
                    anyhow::Ok(Film {
                        name: "sound".into(),
                        size: Some(std::fs::metadata(&path)?.len()),
                        path,
                        of: Of::Sound,
                    })
                });
                return Ok((picture, sound.transpose()?));
            }
            _ => bail!("It only plays once it is finished."),
        };
        inner.span = span;
        Ok((film, None))
    }

    /// Where what is played of the download `id` will be once it is finished.
    pub fn film_path(&self, id: u64) -> Option<PathBuf> {
        match self.film(id) {
            Ok((film, _)) if film.of != Of::Picture => Some(film.path),
            _ => self.path(id),
        }
    }

    /// Where `film`, which is what is played of the download `id`, has its bytes from `at` on.
    pub fn place(&self, id: u64, film: &Film, at: u64) -> Place {
        let inner = self.lock();
        let Some(item) = inner.items.iter().find(|i| i.id == id) else {
            return Place::Gone;
        };
        let job = inner.jobs.get(&id).map(|j| &j.work);
        let whole = item.status == Status::Done || job.is_some_and(Work::sharing);
        match (job, &item.torrent, film.of) {
            (_, _, Of::Sound) => Place::Kept,
            _ if whole && film.of == Of::Picture => Place::Kept,
            _ if whole => Place::Disk(film.path.clone(), film.size.unwrap_or(at) - at),
            (Some(Work::Video(v, _)), ..) => match (v.there(at), v.watch()) {
                (Some(there), _) => Place::Disk(film.path.clone(), there),
                (None, Some(watch)) if watch.whole => Place::Kept,
                _ => Place::Nowhere,
            },
            (Some(Work::File(d)), ..) => Place::Disk(film.path.clone(), d.there(at).unwrap_or(0)),
            (Some(Work::Torrent(..)), Some((hash, _)), Of::Torrent(number)) => {
                Place::Torrent(hash.clone(), number)
            }
            _ => Place::Nowhere,
        }
    }

    /// The download `id` is played, and what is wanted next of it is at `at`. A torrent knows by
    /// who reads it.
    pub fn watch_from(&self, id: u64, at: u64) {
        match self.lock().jobs.get(&id).map(|j| &j.work) {
            Some(Work::File(d)) => d.play_from(at),
            Some(Work::Video(v, _)) => v.play_from(Some(at)),
            _ => {}
        }
    }

    /// The download `id` is played no more.
    pub fn unwatch(&self, id: u64) {
        match self.lock().jobs.get(&id).map(|j| &j.work) {
            Some(Work::File(d)) => d.set_sequential(false),
            Some(Work::Video(v, _)) => v.play_from(None),
            _ => {}
        }
    }

    /// How the download `id`, which is played, is: what the player shows of it.
    pub fn watched(&self, id: u64) -> Option<(Status, Vec<(f64, f64)>)> {
        let inner = self.lock();
        let item = inner.items.iter().find(|i| i.id == id)?;
        let parts = match inner.jobs.get(&id).map(|j| &j.work) {
            Some(Work::Video(v, _)) => v.watch().map_or_else(Vec::new, |w| w.parts),
            Some(Work::Torrent(..)) => within(&inner.parts(item), inner.span),
            _ => inner.parts(item),
        };
        Some((item.status, parts))
    }

    /// The folder of a ZIP that is extracted as it downloads, when all there is in it is this
    /// one's: its finished files can be told then, also without the server ([`flowzip::ready`]).
    pub fn ready_in(&self, id: u64) -> Option<PathBuf> {
        let inner = self.lock();
        let item = inner.items.iter().find(|i| i.id == id)?;
        let zip = item.kind == Kind::Extract && item.archive.is_none();
        (zip && item.own).then(|| item.path.clone())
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
        flowzip_tools::proc::end_all();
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
    /// The queue `i` is in.
    fn queue_of(&self, i: &Item) -> Option<&Queue> {
        self.queues.iter().find(|q| Some(q.id) == i.queue)
    }

    /// [`Manager::queue_run`].
    fn queue_run(&mut self, id: u64, on: bool) -> anyhow::Result<()> {
        let inner = self;
        let q = inner.queues.iter_mut().find(|q| q.id == id);
        let q = q.context("That queue was deleted.")?;
        let mut any = false;
        for i in inner.items.iter_mut().filter(|i| i.queue == Some(id)) {
            let sharing = inner.jobs.get(&i.id).is_some_and(|j| j.work.sharing());
            if i.status == Status::Done || sharing {
                continue;
            }
            any = true;
            if on {
                if matches!(i.status, Status::Paused | Status::Failed) {
                    (i.status, i.error, i.tries) = (Status::Queued, None, 0);
                    inner.waits.remove(&i.id);
                }
                i.now = false;
            } else if i.status == Status::Active && !i.now {
                if let Some(job) = inner.jobs.get(&i.id) {
                    job.work.cancel();
                }
                i.status = Status::Queued;
            }
        }
        if on && !any {
            bail!("Nothing in this queue is left to download.");
        }
        q.running = on;
        inner.changed = true;
        Ok(())
    }

    /// The queue whose turns `i` waits for; None: those of all that are in none.
    fn lane(&self, i: &Item) -> Option<u64> {
        self.queue_of(i).filter(|_| !i.now).map(|q| q.id)
    }

    /// Whether `i` is still to be downloaded, without anyone asking for it.
    fn is_left(&self, i: &Item) -> bool {
        let shared = self.jobs.get(&i.id).is_some_and(|j| j.work.sharing());
        // Its queue isn't started.
        let parked = i.status == Status::Queued
            && !i.now
            && !self.jobs.contains_key(&i.id)
            && self.queue_of(i).is_some_and(|q| !q.running);
        matches!(i.status, Status::Active | Status::Queued) && !shared && !parked
    }

    /// `name` as a queue other than `of` can be called.
    fn queue_name(&self, name: &str, of: Option<u64>) -> anyhow::Result<String> {
        let name: String = name.trim().chars().take(40).collect();
        if name.is_empty() {
            bail!("A queue needs a name.");
        }
        let same = |q: &Queue| Some(q.id) != of && q.name.to_lowercase() == name.to_lowercase();
        if self.queues.iter().any(same) {
            bail!("There is a queue called {name} already.");
        }
        Ok(name)
    }

    /// See to what is to be done once the downloads that `ended`, each with whether it went well,
    /// or their queues are. Returns what is to be opened, or with true shown in its folder.
    fn settle(&mut self, ended: &[(u64, bool)]) -> Vec<(PathBuf, bool)> {
        let mut open = Vec::new();
        for (id, well) in ended {
            let Some(i) = self.items.iter_mut().find(|i| i.id == *id) else {
                continue;
            };
            // Nothing to open of one that failed: perhaps of its next try.
            if i.then.is_for_the_file() && !well {
                continue;
            }
            match std::mem::take(&mut i.then) {
                Then::Nothing => {}
                then if then.is_for_the_file() => open.push((i.path.clone(), then == Then::Folder)),
                then => self.after = then,
            }
        }
        for at in 0..self.queues.len() {
            let Queue { id, running, .. } = self.queues[at];
            let mut its = self.items.iter().filter(|i| i.queue == Some(id));
            if !running || its.any(|i| self.is_left(i)) {
                continue;
            }
            // It came to its end, unless the user holds something of it back or took all away.
            let mut its = self.items.iter().filter(|i| i.queue == Some(id)).peekable();
            let through = its.peek().is_some() && its.all(|i| i.status != Status::Paused);
            let q = &mut self.queues[at];
            q.running = false;
            if through && q.then != Then::Nothing {
                self.after = std::mem::take(&mut q.then);
            }
            self.changed = true;
        }
        open
    }

    /// What is to be done now that nothing is `left`. What turns the computer off is announced first,
    /// and not done when something is downloaded again meanwhile.
    fn countdown(&mut self, left: bool) -> Then {
        if left {
            self.changed |= self.power.take().is_some();
            return Then::Nothing;
        }
        match std::mem::take(&mut self.after) {
            Then::Nothing => {}
            Then::Quit => return Then::Quit,
            what => self.power = Some((what, Instant::now() + queues::NOTICE)),
        }
        match self.power {
            Some((what, at)) if at <= Instant::now() => {
                self.power = None;
                self.changed = true;
                what
            }
            _ => Then::Nothing,
        }
    }

    /// Take over what the running downloads came to: each that stopped, with its number, its
    /// name and whether it went well if that was for good.
    fn update(&mut self) -> Vec<Option<(u64, String, bool)>> {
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
            // Until the ZIP's table was read, what is there of it isn't known: without a
            // connection, what the last run had still holds.
            let known = match &job.work {
                Work::Extract(_) => !snap.connections.is_empty(),
                _ => true,
            };
            if let Work::Unpack(u, _) = &job.work {
                item.files = u.files();
            }
            if let Work::Torrent(t, _) = &job.work {
                job.speed = t.now().down as f64;
            }
            if let Work::Extract(x) = &job.work
                && known
            {
                let (here, here_bytes) = x.here();
                item.files = here + x.fetch.done_count() as u64;
                // Without ranges the numbers are the archive's own.
                if snap.resumable != Some(false) {
                    size = size.map(|s| s + here_bytes);
                    downloaded += here_bytes;
                }
            }
            item.size = size.or(item.size);
            if snap.state != State::Probing && known {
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
                        Work::Convert(..) => {
                            item.size = std::fs::metadata(&item.path).ok().map(|m| m.len());
                            item.downloaded = item.size.unwrap_or(0);
                        }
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
                                let first = pack::volume(&item.path, 1);
                                if item.split.is_some() && !item.path.exists() && first.exists() {
                                    item.path = first;
                                }
                                let parts = its_files(item);
                                let sizes = parts.iter().filter_map(|p| std::fs::metadata(p).ok());
                                item.size = Some(sizes.map(|m| m.len()).sum());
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
                    Some((*id, name, true))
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
                            Some((*id, name, false))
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

    /// What is there of `item`: ranges from 0 to 1.
    fn parts(&self, item: &Item) -> Vec<(f64, f64)> {
        let share = |n: u64| n as f64 / item.size.unwrap_or(0).max(1) as f64;
        match self.jobs.get(&item.id) {
            Some(Job {
                work: Work::Torrent(t, _),
                ..
            }) if !t.now().parts.is_empty() => t.now().parts,
            Some(j) if matches!(j.work, Work::File(_)) && j.snap.segments.len() > 1 => {
                let there = j.snap.segments.iter().filter(|s| s.cursor > s.start);
                there.map(|s| (share(s.start), share(s.cursor))).collect()
            }
            _ if item.status == Status::Done => vec![(0.0, 1.0)],
            _ => vec![(0.0, share(item.downloaded).min(1.0))],
        }
    }

    fn view(&self) -> View<'_> {
        let items = self.items.iter().map(|item| {
            let job = self.jobs.get(&item.id);
            let torrent = job.and_then(|j| match &j.work {
                Work::Torrent(t, _) => Some(t.now()),
                _ => None,
            });
            Row {
                item,
                speed: job.map_or(0, |j| j.speed as u64),
                up: torrent.as_ref().map_or(0, |t| t.up),
                uploaded: torrent.as_ref().map_or(0, |t| t.uploaded),
                early: job.is_some_and(|j| match &j.work {
                    Work::Video(v, _) => v.watch().is_some(),
                    _ => false,
                }),
                // Not before its numbers are in the item too ([`Inner::update`]).
                doing: match job.map(|j| &j.work) {
                    Some(Work::Video(v, _)) => videos::doing(v),
                    _ => None,
                },
                sharing: torrent.as_ref().is_some_and(|t| t.sharing)
                    && item.size.is_some_and(|size| item.downloaded >= size),
                connections: torrent.as_ref().map(|t| t.peers).unwrap_or_else(|| {
                    job.map_or(0, |j| {
                        use flowzip_engine::download::ConnStatus::Receiving;
                        let open = j.snap.connections.iter();
                        open.filter(|c| matches!(c.status, Receiving)).count()
                    })
                }),
                parts: self.parts(item),
            }
        });
        View {
            items: items.collect(),
            settings: &self.settings,
            free: self.free,
            queues: &self.queues,
            power: self.power.map(|(what, at)| {
                let left = at.saturating_duration_since(Instant::now());
                (what, left.as_secs_f32().ceil() as u64)
            }),
        }
    }
}

/// Of `parts`, what is in `from..to`, as ranges of that from 0 to 1.
fn within(parts: &[(f64, f64)], (from, to): (f64, f64)) -> Vec<(f64, f64)> {
    let its = |at: f64| ((at - from) / (to - from)).clamp(0.0, 1.0);
    let parts = parts.iter().map(|(a, b)| (its(*a), its(*b)));
    parts.filter(|(a, b)| a < b).collect()
}

#[test]
fn a_films_parts_are_those_of_it_alone() {
    let parts = [(0.0, 0.375), (0.5, 0.625), (0.75, 1.0)];
    assert_eq!(within(&parts, (0.25, 0.75)), [(0.0, 0.25), (0.5, 0.75)]);
    assert_eq!(within(&parts, (0.0, 1.0)), parts);
    assert!(within(&parts, (0.375, 0.5)).is_empty());
}

/// What the finished `item` left: all the parts of an archive that was cut up.
fn its_files(item: &Item) -> Vec<PathBuf> {
    match item.kind == Kind::Pack && item.split.is_some() {
        true => unpack::volumes(&item.path),
        false => vec![item.path.clone()],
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

/// Whether `path` (an address's, or a file's name) is an HLS or DASH stream's playlist, which only
/// the video tools put together into a video.
fn is_stream(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    path.ends_with(".m3u8") || path.ends_with(".mpd")
}

/// A site that is about videos: its pages' links are no files.
fn is_video_site(url: &Url) -> bool {
    let host = url
        .host_str()
        .unwrap_or_default()
        .trim_start_matches("www.");
    [
        "youtube.com",
        "youtu.be",
        "vimeo.com",
        "tiktok.com",
        "twitch.tv",
        "dailymotion.com",
    ]
    .contains(&host)
}

/// What the file `link` leads to is called, if it looks like leading to one and not to a page.
fn file_link(link: &Url) -> Option<(String, String)> {
    const PAGES: [&str; 9] = [
        "html", "htm", "php", "asp", "aspx", "jsp", "cgi", "xhtml", "shtml",
    ];
    if link.scheme() == "magnet" {
        let name = link
            .query_pairs()
            .find(|(k, _)| k == "dn")
            .map(|(_, v)| v.into_owned());
        return Some((name.unwrap_or_else(|| "Torrent".into()), link.to_string()));
    }
    let last = link.path_segments()?.next_back()?.to_owned();
    let name = url::form_urlencoded::parse(format!("n={}", last.replace('+', "%2B")).as_bytes())
        .next()?
        .1
        .into_owned();
    let end = name.rsplit_once('.')?.1.to_lowercase();
    let file = (1..=9).contains(&end.len()) && end.chars().all(|c| c.is_ascii_alphanumeric());
    (file && !PAGES.contains(&end.as_str())).then(|| (name, link.to_string()))
}

/// An address as typed or pasted.
fn address(text: &str) -> anyhow::Result<Url> {
    let text = text.trim();
    let url = Url::parse(text).or_else(|_| Url::parse(&format!("https://{text}")));
    match url {
        Ok(u) if matches!(u.scheme(), "http" | "https" | "ftp" | "ftps") && u.has_host() => Ok(u),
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

pub fn now() -> u64 {
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    since.unwrap_or_default().as_secs()
}
