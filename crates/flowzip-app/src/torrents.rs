//! Torrents: FlowZip's engine for them (`flowzip_torrent`, on librqbit) behind what the list needs. One
//! session runs them all, started with the first. What it remembers is only how far each is: the
//! list says which of them run.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context as _, anyhow, bail};
use flowzip_torrent::{Config, Encryption, Meta, Phase, PieceOrder, Source, Torrents};
use serde::{Deserialize, Serialize};

use crate::settings::Settings;

/// How long others may take to send a magnet link's file list.
const FILE_LIST: Duration = Duration::from_secs(90);

/// What a session is started with. Another one needs another session.
#[derive(Clone, Debug, PartialEq)]
struct Way {
    proxy: Option<String>,
    listen: bool,
    port: u16,
    blocklist: Option<PathBuf>,
}

/// What the user set for one download alone.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tune {
    /// KB/s down, and given to others; 0: no limit but the one for all.
    pub limit: u64,
    pub up: u64,
    /// Of a torrent's files, by their number: 0 normal, 1 high, 2 first.
    pub levels: Vec<u8>,
    /// A torrent's pieces from the start on, not the rarest first.
    pub in_order: bool,
}

/// A torrent as its page shows it.
#[derive(Debug, Default, Serialize)]
pub struct Details {
    /// Name, size, how much is there, level, and whether it is wanted; by their number, those
    /// that only fill up pieces left out.
    pub files: Vec<(usize, String, u64, u64, u8, bool)>,
    /// Address, program, bytes from it, bytes to it, encrypted.
    pub peers: Vec<(String, String, u64, u64, bool)>,
    pub seen: usize,
    pub seeds: u32,
    pub trackers: Vec<String>,
    pub web_seeds: Vec<String>,
    pub pieces: (usize, usize),
    pub uploaded: u64,
    pub hash: String,
    pub magnet: Option<String>,
}

impl Way {
    /// Refused where torrents would go around the proxy: it is there for a reason.
    fn of(settings: &Settings) -> anyhow::Result<Way> {
        let proxy = match settings.proxy.as_str() {
            "none" => None,
            "manual" if settings.proxy_url.starts_with("socks5") => {
                Some(settings.proxy_url.clone())
            }
            _ => bail!(
                "Torrents only work through a SOCKS5 proxy, and would go around yours. Change it in Settings, under Network"
            ),
        };
        Ok(Way {
            proxy,
            listen: settings.torrent_listen,
            port: settings.torrent_port,
            blocklist: settings.blocklist.clone(),
        })
    }
}

/// The session, started when it is first needed.
pub struct Swarm {
    /// Where it keeps what it remembers, and each torrent's file.
    dir: PathBuf,
    session: tokio::sync::Mutex<Option<(Way, Arc<Torrents>)>>,
    /// Tests: this computer alone, these peers.
    #[cfg(test)]
    pub lab: Option<Vec<std::net::SocketAddr>>,
}

impl Swarm {
    pub fn new(data: &Path) -> Swarm {
        Swarm {
            dir: data.join("torrents"),
            session: Default::default(),
            #[cfg(test)]
            lab: None,
        }
    }

    async fn session(&self, settings: &Settings) -> anyhow::Result<Arc<Torrents>> {
        let way = Way::of(settings)?;
        let mut session = self.session.lock().await;
        if let Some((as_it_is, running)) = session.as_ref() {
            if *as_it_is == way {
                return Ok(running.clone());
            }
            running.stop().await;
            *session = None;
        }
        let blocklist = match &way.blocklist {
            Some(list) => Some(self.blocked(list)?),
            None => None,
        };
        let config = Config {
            port: (way.port > 0).then_some(way.port),
            blocklist,
            banned: banned(settings),
            encryption: encryption(settings),
            // Each torrent is given a folder or a name that was free ([`place`]).
            require_authorization: false,
            listen: way.listen,
            upnp: way.listen,
            proxy: way.proxy.clone(),
            ..Config::new(self.dir.join("session"))
        };
        #[cfg(test)]
        let config = match self.lab.clone() {
            Some(lab_peers) => Config {
                offline: true,
                upnp: false,
                dht: false,
                lsd: false,
                lab_peers,
                ..config
            },
            None => config,
        };
        self.without_mine()?;
        let new = Arc::new(Torrents::start(config).await?);
        // Those it remembers wait for the list to ask for them.
        for hash in new.hashes() {
            let _ = new.pause(&hash).await;
        }
        limit(&new, settings);
        *session = Some((way, new.clone()));
        Ok(new)
    }

    /// The user's `list` of addresses to have nothing to do with, as the session reads it.
    fn blocked(&self, list: &Path) -> anyhow::Result<PathBuf> {
        let bytes =
            std::fs::read(list).with_context(|| format!("the blocklist {}", list.display()))?;
        let read = flowzip_torrent::blocklist::convert(&bytes);
        let read = read.with_context(|| format!("{} isn't a blocklist", list.display()))?;
        std::fs::create_dir_all(&self.dir)?;
        let to = self.dir.join("blocklist.p2p");
        std::fs::write(&to, read.text)?;
        Ok(to)
    }

    /// How the user's own files of the torrent `hash` were when it was made of them.
    fn mine(&self, hash: &str) -> PathBuf {
        self.dir.join(format!("{hash}.mine"))
    }

    /// Remember that the torrent `meta` is of the user's own files in `folder`.
    pub fn keep_mine(&self, meta: &Meta, folder: &Path) -> anyhow::Result<()> {
        let now = as_they_are(folder, &meta.files)?;
        std::fs::write(self.mine(&meta.info_hash), serde_json::to_vec(&now)?)?;
        Ok(())
    }

    /// Refuse to go near the user's own files once they aren't as they were: the session would make
    /// them so again. Whether the torrent `hash` is of such files.
    fn untouched(&self, hash: &str) -> anyhow::Result<bool> {
        let Ok(bytes) = std::fs::read(self.mine(hash)) else {
            return Ok(false);
        };
        let before: Vec<(PathBuf, u64, u64)> = serde_json::from_slice(&bytes)?;
        for (path, size, time) in before {
            if as_it_is(&path).ok() != Some((size, time)) {
                bail!(
                    "{} was changed since the torrent was made of it. Make a new one",
                    path.display()
                );
            }
        }
        Ok(true)
    }

    /// The torrents of the user's own files aren't among those the session begins with, as it would
    /// make changed files again what they were before anybody could look at them.
    fn without_mine(&self) -> anyhow::Result<()> {
        let db = self.dir.join("session").join("session/session.json");
        let Ok(bytes) = std::fs::read(&db) else {
            return Ok(());
        };
        let Ok(mut all) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            return Ok(());
        };
        let Some(torrents) = all["torrents"].as_object_mut() else {
            return Ok(());
        };
        let count = torrents.len();
        torrents.retain(|_, t| {
            !t["info_hash"]
                .as_str()
                .is_some_and(|h| self.mine(h).exists())
        });
        if torrents.len() < count {
            std::fs::write(&db, serde_json::to_vec(&all)?)?;
        }
        Ok(())
    }

    /// The session, if it runs.
    async fn running(&self) -> anyhow::Result<Arc<Torrents>> {
        let session = self.session.lock().await;
        session
            .as_ref()
            .map(|s| s.1.clone())
            .context("Resume the torrent first.")
    }

    /// The torrent `hash` as its page shows it: what is only known while it runs is left empty.
    pub async fn details(
        &self,
        hash: &str,
        picked: Option<&[String]>,
        tune: &Tune,
    ) -> anyhow::Result<Details> {
        let bytes = std::fs::read(self.file(hash)).context("the torrent's file is gone")?;
        let session = self.running().await.ok();
        let seen = session.as_ref().and_then(|s| s.seen(hash));
        let swarm = session
            .as_ref()
            .map(|s| s.seen_swarm(hash))
            .unwrap_or_default();
        let files = flowzip_torrent::files_from_bytes(&bytes)?
            .into_iter()
            .enumerate();
        let files = files.filter(|(_, f)| !f.padding).map(|(n, f)| {
            let name = name_of(&f.path);
            let wanted = picked.is_none_or(|p| p.contains(&name));
            let there = seen
                .as_ref()
                .and_then(|s| s.file_done.get(n))
                .copied()
                .unwrap_or(0);
            (
                n,
                name,
                f.size,
                there,
                tune.levels.get(n).copied().unwrap_or(0),
                wanted,
            )
        });
        Ok(Details {
            files: files.collect(),
            peers: swarm
                .peers
                .into_iter()
                .map(|p| {
                    let client = p.client.unwrap_or_default();
                    (p.addr, client, p.fetched, p.uploaded, p.encrypted)
                })
                .collect(),
            seen: seen.as_ref().map_or(0, |s| s.peers_seen),
            seeds: seen.as_ref().map_or(0, |s| s.other_seeds),
            uploaded: seen.as_ref().map_or(0, |s| s.uploaded),
            trackers: match swarm.trackers.is_empty() {
                true => flowzip_torrent::trackers::listed(&bytes),
                false => swarm.trackers,
            },
            web_seeds: swarm.web_seeds.into_iter().map(|w| w.url).collect(),
            pieces: (
                swarm.pieces.iter().filter(|p| **p).count(),
                swarm.pieces.len(),
            ),
            hash: hash.to_owned(),
            magnet: flowzip_torrent::magnet_link(&bytes),
        })
    }

    /// Set the running torrent `hash` to `tune`. One that doesn't run is as it starts.
    pub async fn tune(&self, hash: &str, tune: &Tune) {
        if let Ok(session) = self.running().await
            && session.has(hash)
        {
            tuned(&session, hash, tune);
        }
    }

    /// Download only the files `picked` of the torrent `hash` from now on.
    pub async fn pick(&self, hash: &str, picked: &[String]) -> anyhow::Result<()> {
        let files = numbers(&std::fs::read(self.file(hash))?, picked)?;
        if files.is_empty() {
            bail!("Keep at least one file.");
        }
        if let Ok(session) = self.running().await
            && session.has(hash)
        {
            session.choose(hash, &files.into_iter().collect()).await?;
        }
        Ok(())
    }

    /// Have the torrent `hash` ask the trackers and peers in `text`, a line each, too. How many
    /// were new.
    pub async fn ask_too(&self, hash: &str, text: &str) -> anyhow::Result<usize> {
        let (mut trackers, mut peers) = (Vec::new(), Vec::new());
        for line in text.split_whitespace() {
            match (line.parse::<std::net::SocketAddr>(), url::Url::parse(line)) {
                (Ok(peer), _) => peers.push(peer),
                (_, Ok(u)) if matches!(u.scheme(), "http" | "https" | "udp") => {
                    trackers.push(line.to_owned())
                }
                _ => bail!(
                    "“{line}” is neither a tracker's address, such as udp://tracker.example:1337, nor a peer's, such as 1.2.3.4:6881"
                ),
            }
        }
        self.untouched(hash)?;
        let mut bytes = std::fs::read(self.file(hash))?;
        let session = self.running().await.ok().filter(|s| s.has(hash));
        let mut new = 0;
        if !trackers.is_empty() {
            let have = flowzip_torrent::trackers::listed(&bytes);
            trackers.retain(|t| !have.contains(t));
            new += trackers.len();
            if new > 0 {
                bytes = flowzip_torrent::trackers::add(&bytes, &trackers)
                    .context("the torrent is damaged")?;
                std::fs::write(self.file(hash), &bytes)?;
                if let Some(session) = &session {
                    session.readd(hash, &bytes, false).await?;
                }
            }
        }
        if !peers.is_empty() {
            let session = session.context("Resume the torrent first.")?;
            new += session.add_peers(hash, &bytes, &peers).await?;
        }
        Ok(new)
    }

    /// Read all that is there of the torrent `hash` again, and see whether it is right.
    pub async fn check(&self, hash: &str) -> anyhow::Result<()> {
        self.untouched(hash)?;
        let session = self.running().await?;
        Ok(session
            .readd(hash, &std::fs::read(self.file(hash))?, true)
            .await?)
    }

    /// Begin the torrent `hash` anew, with the pieces it has.
    pub async fn again(&self, hash: &str) -> anyhow::Result<()> {
        self.untouched(hash)?;
        let session = self.running().await?;
        Ok(session
            .readd(hash, &std::fs::read(self.file(hash))?, false)
            .await?)
    }

    /// Ask the trackers of the torrent `hash` now.
    pub async fn announce(&self, hash: &str) -> anyhow::Result<()> {
        Ok(self.running().await?.reannounce(hash).await?)
    }

    /// Make a torrent of the file or folder `from`, for others to have it from here.
    pub async fn make(from: &Path, trackers: Vec<String>) -> anyhow::Result<Meta> {
        use flowzip_torrent::librqbit;
        let name = from
            .file_name()
            .context("Choose a file or a folder.")?
            .to_string_lossy()
            .into_owned();
        let options = librqbit::CreateTorrentOptions {
            name: Some(&name),
            trackers,
            piece_length: None,
        };
        let spawner = librqbit::spawn_utils::BlockingSpawner::new(2);
        let made = librqbit::create_torrent(from, options, &spawner).await?;
        let torrent = made.as_bytes()?.to_vec();
        let files = flowzip_torrent::files_from_bytes(&torrent)?;
        if files.is_empty() {
            bail!("There is nothing in that folder.");
        }
        let link = flowzip_torrent::magnet_link(&torrent).context("the torrent can't be read")?;
        let info_hash =
            flowzip_torrent::trackers::magnet_hash(&link).context("the torrent can't be read")?;
        Ok(Meta {
            name,
            info_hash,
            files,
            torrent,
            piece_length: 0,
            peers: Vec::new(),
        })
    }

    /// What the magnet link or .torrent file `source` holds.
    pub async fn look(&self, source: &Source, settings: &Settings) -> anyhow::Result<Meta> {
        let session = self.session(settings).await?;
        let meta = session.metadata(source, FILE_LIST, None).await;
        meta.map_err(|e| match e {
            flowzip_torrent::TorrentError::MetadataTimeout => anyhow!(
                "Nobody who has this torrent answered. It may have no one left sharing it: try again later"
            ),
            e => e.into(),
        })
    }

    /// Set the limits to what `settings` say now.
    pub async fn set(&self, settings: &Settings) {
        if let Some((_, session)) = self.session.lock().await.as_ref() {
            limit(session, settings);
        }
    }

    /// Whether `settings` need another session than the one there.
    pub fn outdated(&self, settings: &Settings) -> bool {
        let session = self.session.try_lock();
        session.is_ok_and(|s| {
            s.as_ref()
                .is_some_and(|(way, _)| Way::of(settings).ok().as_ref() != Some(way))
        })
    }

    /// The torrent `hash`'s file number `file` from byte `at` on, to be read while it downloads.
    pub async fn read(
        &self,
        hash: &str,
        file: usize,
        at: u64,
    ) -> anyhow::Result<impl tokio::io::AsyncRead + Unpin + Send + use<>> {
        let session = self.session.lock().await.as_ref().map(|s| s.1.clone());
        let session = session.context("no torrent runs")?;
        Ok(session.read(hash, file, at).await?)
    }

    /// The files of the torrent `hash`, kept by [`Swarm::keep`].
    pub fn files(&self, hash: &str) -> anyhow::Result<Vec<flowzip_torrent::FileEntry>> {
        Ok(flowzip_torrent::files_from_bytes(&std::fs::read(
            self.file(hash),
        )?)?)
    }

    fn file(&self, hash: &str) -> PathBuf {
        self.dir.join(format!("{hash}.torrent"))
    }

    pub fn keep(&self, meta: &Meta) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        std::fs::write(self.file(&meta.info_hash), &meta.torrent)
    }

    /// Forget the torrent `hash`; with `files`, what there is of it goes too.
    pub async fn forget(&self, hash: &str, files: bool) {
        if let Some((_, session)) = self.session.lock().await.as_ref()
            && session.has(hash)
        {
            let _ = session.remove(hash, files).await;
        }
        let _ = std::fs::remove_file(self.file(hash));
        let _ = std::fs::remove_file(self.mine(hash));
    }

    pub async fn stop(&self) {
        if let Some((_, session)) = self.session.lock().await.take() {
            session.stop().await;
        }
    }
}

/// A file's size, and when it was changed in nanoseconds since 1970.
fn as_it_is(path: &Path) -> std::io::Result<(u64, u64)> {
    let meta = std::fs::metadata(path)?;
    let time = meta.modified()?.duration_since(std::time::UNIX_EPOCH);
    Ok((meta.len(), time.map_or(0, |t| t.as_nanos() as u64)))
}

fn as_they_are(
    folder: &Path,
    files: &[flowzip_torrent::FileEntry],
) -> std::io::Result<Vec<(PathBuf, u64, u64)>> {
    let all = files.iter().filter(|f| !f.padding).map(|f| {
        let path = folder.join(&f.path);
        let (size, time) = as_it_is(&path)?;
        Ok((path, size, time))
    });
    all.collect()
}

fn rate(kb: u64) -> Option<u64> {
    (kb > 0).then(|| (kb * 1024).max(flowzip_torrent::MIN_RATE))
}

fn banned(settings: &Settings) -> Vec<std::net::IpAddr> {
    settings
        .banned
        .iter()
        .filter_map(|ip| ip.parse().ok())
        .collect()
}

fn encryption(settings: &Settings) -> Encryption {
    match settings.encryption.as_str() {
        "off" => Encryption::Disabled,
        "always" => Encryption::Require,
        _ => Encryption::Prefer,
    }
}

fn tuned(session: &Torrents, hash: &str, tune: &Tune) {
    session.set_priorities(hash, tune.levels.clone());
    let _ = session.set_torrent_limits(hash, rate(tune.limit), rate(tune.up));
    let order = match tune.in_order {
        true => PieceOrder::InOrder {
            first_and_last_first: true,
        },
        false => PieceOrder::RarestFirst,
    };
    let _ = session.set_order(hash, order);
}

fn limit(session: &Torrents, settings: &Settings) {
    session.set_banned(&banned(settings));
    session.set_encryption(encryption(settings));
    session.set_download_limit(rate(settings.limit_now()));
    session.set_upload_limit(rate(settings.upload_limit));
}

/// Where `meta`'s files go below `folder`: the folder to give the session, and what of it is the
/// torrent's alone. The session writes over what it finds, so neither may be there: `free` gives
/// the first name that isn't.
pub fn place(meta: &Meta, folder: &Path, free: impl Fn(&str) -> PathBuf) -> (PathBuf, PathBuf) {
    let its = meta.folder_in(folder);
    if its != folder {
        let name = its.file_name().unwrap_or_default().to_string_lossy();
        let its = free(&name);
        return (its.clone(), its);
    }
    let name = meta
        .files
        .iter()
        .find(|f| !f.padding)
        .map(|f| f.path.clone());
    let name = name.unwrap_or_default();
    let wanted = folder.join(&name);
    if free(&name.to_string_lossy()) == wanted {
        return (folder.to_owned(), wanted);
    }
    // Its name is taken, and can't be another: it gets a folder.
    let its = free(&name.file_stem().unwrap_or_default().to_string_lossy());
    (its.clone(), its)
}

/// How a transfer is.
#[derive(Clone, Debug, Default)]
pub struct Now {
    pub done: u64,
    /// None until the session has looked at what is there.
    pub total: Option<u64>,
    /// Bytes a second.
    pub down: u64,
    pub up: u64,
    pub uploaded: u64,
    pub peers: usize,
    /// All of it is here, and others are still given it.
    pub sharing: bool,
    /// What is there of it: ranges from 0 to 1.
    pub parts: Vec<(f64, f64)>,
    pub end: Option<End>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum End {
    Done,
    Stopped,
    Failed(String),
}

/// A torrent on its way.
pub struct Transfer {
    now: Arc<Mutex<Now>>,
    stop: Arc<AtomicBool>,
}

impl Transfer {
    /// Download the files `picked` (None: all) of the torrent `hash`, kept by [`Swarm::keep`],
    /// into `folder`. Must be called inside a Tokio runtime.
    pub fn start(
        swarm: Arc<Swarm>,
        hash: String,
        folder: PathBuf,
        picked: Option<Vec<String>>,
        settings: Settings,
        tune: Tune,
    ) -> Transfer {
        let (now, stop) = (
            Arc::new(Mutex::new(Now::default())),
            Arc::new(AtomicBool::new(false)),
        );
        let (n, s) = (now.clone(), stop.clone());
        tokio::spawn(async move {
            let end = run(&swarm, &hash, &folder, picked, (&settings, &tune), &n, &s).await;
            let mut now = n.lock().unwrap_or_else(|e| e.into_inner());
            (now.down, now.up, now.peers) = (0, 0, 0);
            now.end = Some(end.unwrap_or_else(|e| End::Failed(format!("{e:#}"))));
        });
        Transfer { now, stop }
    }

    pub fn now(&self) -> Now {
        self.now.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Pause it, or end the sharing of one that is all here.
    pub fn stop(&self) {
        self.stop.store(true, Relaxed);
    }
}

async fn run(
    swarm: &Swarm,
    hash: &str,
    folder: &Path,
    picked: Option<Vec<String>>,
    (settings, tune): (&Settings, &Tune),
    now: &Mutex<Now>,
    stop: &AtomicBool,
) -> anyhow::Result<End> {
    let session = swarm.session(settings).await?;
    let mine = swarm.untouched(hash)?;
    if session.has(hash) {
        session.resume(hash).await?;
        // No tracker says again who has it, in a test.
        #[cfg(test)]
        if let Some(lab) = &swarm.lab {
            session
                .add_peers(hash, &std::fs::read(swarm.file(hash))?, lab)
                .await?;
        }
    } else {
        let torrent = std::fs::read(swarm.file(hash)).context("the torrent's file is gone")?;
        let files = match picked {
            None => None,
            Some(picked) => Some(numbers(&torrent, &picked)?),
        };
        std::fs::create_dir_all(folder)?;
        // Before it asks for its first piece.
        session.set_priorities(hash, tune.levels.clone());
        session
            .add(&torrent, folder, files, Vec::new(), false)
            .await?;
    }
    tuned(&session, hash, tune);
    loop {
        if let Some(s) = session.seen(hash) {
            let finished = s.phase == Phase::Finished;
            {
                let mut now = now.lock().unwrap_or_else(|e| e.into_inner());
                // While what is there is looked through, nothing is known of it.
                if s.phase != Phase::Checking {
                    (now.done, now.total) = (s.done, Some(s.total));
                }
                (now.down, now.up) = (s.down_speed as u64, s.up_speed as u64);
                (now.uploaded, now.peers, now.sharing) = (s.uploaded, s.peers_live, finished);
                now.parts = ranges(&session.seen_swarm(hash).pieces);
            }
            if let (Phase::Error, why) = (s.phase, s.error) {
                bail!(why.unwrap_or_else(|| "the torrent stopped".into()));
            }
            let shared = s.uploaded as f64 >= settings.share_ratio * s.total as f64;
            if finished && (stop.load(Relaxed) || settings.share_ratio >= 0.0 && shared) {
                session.remove(hash, false).await?;
                return Ok(End::Done);
            }
        }
        if stop.load(Relaxed) {
            if mine {
                // It begins anew once its files were looked at.
                session.remove(hash, false).await?;
                return Ok(End::Stopped);
            }
            session.pause(hash).await?;
            return Ok(End::Stopped);
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// `picked`'s numbers among the files of `torrent`.
fn numbers(torrent: &[u8], picked: &[String]) -> anyhow::Result<Vec<usize>> {
    let picked: std::collections::HashSet<&String> = picked.iter().collect();
    let files = flowzip_torrent::files_from_bytes(torrent)?;
    let its = files.iter().enumerate();
    let its = its.filter(|(_, f)| !f.padding && picked.contains(&name_of(&f.path)));
    Ok(its.map(|(n, _)| n).collect())
}

/// A file's path in its torrent, as it is shown and picked by.
pub fn name_of(path: &Path) -> String {
    let parts = path.components().map(|c| c.as_os_str().to_string_lossy());
    parts.collect::<Vec<_>>().join("/")
}

/// The runs of pieces that are there, at most some hundreds of them.
fn ranges(pieces: &[bool]) -> Vec<(f64, f64)> {
    const MOST: usize = 400;
    let cells = pieces.chunks(pieces.len().div_ceil(MOST).max(1));
    let (count, mut out) = (cells.len() as f64, Vec::<(f64, f64)>::new());
    for (n, cell) in cells.enumerate() {
        let there = cell.iter().filter(|p| **p).count() as f64 / cell.len() as f64;
        if there == 0.0 {
            continue;
        }
        let (from, to) = (n as f64 / count, (n as f64 + there) / count);
        match out.last_mut() {
            Some(last) if last.1 >= from => last.1 = to,
            _ => out.push((from, to)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_are_shown_as_runs() {
        assert!(ranges(&[]).is_empty());
        assert_eq!(
            ranges(&[true, true, false, true]),
            [(0.0, 0.5), (0.75, 1.0)]
        );
        assert_eq!(ranges(&vec![true; 100_000]), [(0.0, 1.0)]);
        assert!(ranges(&[true, false].repeat(50_000)).len() <= 400);
    }

    #[test]
    fn a_proxy_is_never_gone_around() {
        let with = |proxy: &str, url: &str| Settings {
            proxy: proxy.into(),
            proxy_url: url.into(),
            ..Settings::default()
        };
        assert_eq!(Way::of(&with("none", "")).unwrap().proxy, None);
        let socks = "socks5://127.0.0.1:1080";
        assert_eq!(
            Way::of(&with("manual", socks)).unwrap().proxy.as_deref(),
            Some(socks)
        );
        assert!(Way::of(&with("manual", "http://127.0.0.1:8080")).is_err());
        assert!(Way::of(&with("system", "")).is_err());
    }
}
