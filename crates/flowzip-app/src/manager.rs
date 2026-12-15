//! The downloads: started, paused, kept between runs and shown to the window. Each is the
//! engine's own (`mdm_engine::Download`) or a ZIP extracted as it arrives
//! (`flowzip::Extraction`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context as _, bail};
use flowzip::Extraction;
use flowzip::unpack::{End, Unpacking, can_unpack};
use mdm_engine::download::{FileHook, Snapshot, State, download_retry_wait};
use mdm_engine::limiter::Limiter;
use mdm_engine::remotezip::{self, Problem};
use mdm_engine::{Destination, Download, Error, Options, Request, disk, naming, state};
use reqwest::header::{COOKIE, HeaderMap, HeaderValue, REFERER};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::browser::Ask;
use crate::settings::{Settings, is_junk};

/// How often a running download's numbers are written down.
const SAVE_EVERY: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Saved as it is.
    File,
    /// An archive whose files are saved instead of it.
    Extract,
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
}

impl Work {
    fn snapshot(&self) -> Snapshot {
        match self {
            Work::File(d) => d.snapshot(),
            Work::Extract(x) => x.fetch.snapshot(),
            Work::Unpack(u, url) => unpacking(u, url),
        }
    }

    fn cancel(&self) {
        match self {
            Work::File(d) => d.cancel(),
            Work::Extract(x) => x.fetch.cancel(),
            Work::Unpack(u, _) => u.stop(),
        }
    }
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
    asks: HashMap<u64, Ask>,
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
        Ok(Manager {
            limiter: Arc::new(Limiter::new(rate(saved.settings.limit))),
            inner: Mutex::new(Inner {
                items: saved.items,
                settings: saved.settings,
                changed: true,
                ..Inner::default()
            }),
            file,
            rt,
        })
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
        let running = inner.jobs.len();
        let next: Vec<u64> = inner
            .items
            .iter()
            .filter(|i| i.status == Status::Queued && !inner.jobs.contains_key(&i.id))
            .filter(|i| inner.waits.get(&i.id).is_none_or(|t| *t <= Instant::now()))
            .map(|i| i.id)
            .take(inner.settings.at_once.saturating_sub(running))
            .collect();
        for id in &next {
            self.start(&mut inner, *id);
        }
        let structural =
            std::mem::take(&mut inner.changed) || !ended.is_empty() || !next.is_empty();
        let due = running > 0 && inner.saved_at.is_none_or(|t| t.elapsed() > SAVE_EVERY);
        if structural || due {
            inner.free = disk::volume_of(&inner.settings.folder).map(|v| v.free);
            self.save(&mut inner);
        }
        let mut left = inner.items.iter();
        let left = left.any(|i| matches!(i.status, Status::Active | Status::Queued));
        let ended: Vec<_> = ended.into_iter().flatten().collect();
        Tick {
            changed: structural || running > 0,
            running: !inner.jobs.is_empty(),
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
                Unpacking::start(
                    archive.clone(),
                    item.path.clone(),
                    keep,
                    Box::new(crate::mark::from_the_web),
                ),
                item.url.clone(),
            )),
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
    pub async fn look(&self, url: &str) -> anyhow::Result<Look> {
        self.look_as(url, None).await
    }

    /// What the browser's download is, for FlowZip to take it over: refused with why when it
    /// isn't the same file here, so that the browser keeps it.
    pub async fn offer(&self, ask: Ask) -> anyhow::Result<Look> {
        let mut look = self.look_as(&ask.url, Some(&ask)).await?;
        if let (Some(theirs), Some(ours)) = (ask.size, look.size)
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
            url: look.url.clone(),
            name: look.name.clone(),
            size: look.size.filter(|_| !(extract && look.zip)),
            kind: match extract {
                true => Kind::Extract,
                false => Kind::File,
            },
            category: look.category.clone(),
            folder: None,
            picked: None,
            offer: look.offer,
        }
    }

    async fn look_as(&self, url: &str, ask: Option<&Ask>) -> anyhow::Result<Look> {
        let url = address(url)?;
        let settings = self.settings();
        let mut opts = self.options(&settings, &url);
        let headers = as_the_browser(ask, &mut opts);
        let again = self.lock().items.iter().any(|i| i.url == url);
        let info = mdm_engine::probe(url.clone(), headers.clone(), &opts)
            .await
            .map_err(|e| anyhow::anyhow!(said(&e)))?;
        if info.web_page {
            bail!(
                "That link opens a web page, not a file. Copy the address of the download itself."
            );
        }
        let mut look = Look {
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
        let mut inner = self.lock();
        let settings = &mut inner.settings;
        if settings.remember_folder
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
        let folder = order
            .folder
            .unwrap_or_else(|| settings.folder_of(&order.category));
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
        let later = order.kind == Kind::Extract && can_unpack(&name);
        let archive = later.then(|| free(&name));
        let path = match order.kind {
            Kind::File => free(&name),
            Kind::Extract if !own && !later => folder.clone(),
            Kind::Extract => {
                let stem = Path::new(&name).file_stem().unwrap_or_default();
                let path = free_name(&folder, &stem.to_string_lossy(), |p| {
                    inner.items.iter().any(|i| i.path == p)
                });
                std::fs::create_dir(&path).with_context(|| format!("{}", path.display()))?;
                path
            }
        };
        let id = inner.items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
        if let Some(ask) = order.offer.and_then(|o| inner.offers.remove(&o)) {
            inner.asks.insert(id, ask);
        }
        inner.items.push(Item {
            id,
            url: order.url,
            name,
            kind: order.kind,
            status: match start_now {
                true => Status::Queued,
                false => Status::Paused,
            },
            category: order.category,
            own: own || later || order.kind == Kind::File,
            archive,
            unpack: false,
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
            (inner.items.remove(at), inner.jobs.remove(&id))
        };
        if let Some(job) = job {
            job.work.cancel();
            while !ended(job.work.snapshot().state) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
        tokio::task::spawn_blocking(move || {
            let file = match item.kind {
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
            if let Some(archive) = item.archive.as_ref().filter(|a| files && a.exists()) {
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
        inner.settings = settings;
        inner.changed = true;
        Ok(())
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
            if passed >= 0.5 {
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
                    item.tries = 0;
                    item.finished = Some(now());
                    item.downloaded = item.size.unwrap_or(item.downloaded);
                    match &job.work {
                        Work::File(_) => item.path = snap.file.clone().unwrap_or(item.path.clone()),
                        Work::Unpack(u, _) => {
                            if let Some(End::Done(left_out)) = u.end() {
                                item.skipped = left_out;
                            }
                            (item.archive, item.unpack) = (None, false);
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
            let parts = match job {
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
                connections: job.map_or(0, |j| {
                    use mdm_engine::download::ConnStatus::Receiving;
                    let open = j.snap.connections.iter();
                    open.filter(|c| matches!(c.status, Receiving)).count()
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
