//! Torrents: MDM's engine for them (`mdm_torrent`, on librqbit) behind what the list needs. One
//! session runs them all, started with the first. What it remembers is only how far each is: the
//! list says which of them run.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context as _, anyhow, bail};
use mdm_torrent::{Config, Meta, Phase, Source, Torrents};

use crate::settings::Settings;

/// How long others may take to send a magnet link's file list.
const FILE_LIST: Duration = Duration::from_secs(90);

/// What a session is started with. Another one needs another session.
#[derive(Clone, Debug, PartialEq)]
struct Way {
    proxy: Option<String>,
    listen: bool,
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
        let config = Config {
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
        let new = Arc::new(Torrents::start(config).await?);
        // Those it remembers wait for the list to ask for them.
        for hash in new.hashes() {
            let _ = new.pause(&hash).await;
        }
        limit(&new, settings);
        *session = Some((way, new.clone()));
        Ok(new)
    }

    /// What the magnet link or .torrent file `source` holds.
    pub async fn look(&self, source: &Source, settings: &Settings) -> anyhow::Result<Meta> {
        let session = self.session(settings).await?;
        let meta = session.metadata(source, FILE_LIST, None).await;
        meta.map_err(|e| match e {
            mdm_torrent::TorrentError::MetadataTimeout => anyhow!(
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
    pub fn files(&self, hash: &str) -> anyhow::Result<Vec<mdm_torrent::FileEntry>> {
        Ok(mdm_torrent::files_from_bytes(&std::fs::read(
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
    }

    pub async fn stop(&self) {
        if let Some((_, session)) = self.session.lock().await.take() {
            session.stop().await;
        }
    }
}

fn limit(session: &Torrents, settings: &Settings) {
    let rate = |kb: u64| (kb > 0).then(|| (kb * 1024).max(mdm_torrent::MIN_RATE));
    session.set_download_limit(rate(settings.limit));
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
    ) -> Transfer {
        let (now, stop) = (
            Arc::new(Mutex::new(Now::default())),
            Arc::new(AtomicBool::new(false)),
        );
        let (n, s) = (now.clone(), stop.clone());
        tokio::spawn(async move {
            let end = run(&swarm, &hash, &folder, picked, &settings, &n, &s).await;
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
    settings: &Settings,
    now: &Mutex<Now>,
    stop: &AtomicBool,
) -> anyhow::Result<End> {
    let session = swarm.session(settings).await?;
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
        session
            .add(&torrent, folder, files, Vec::new(), false)
            .await?;
    }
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
            session.pause(hash).await?;
            return Ok(End::Stopped);
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// `picked`'s numbers among the files of `torrent`.
fn numbers(torrent: &[u8], picked: &[String]) -> anyhow::Result<Vec<usize>> {
    let picked: std::collections::HashSet<&String> = picked.iter().collect();
    let files = mdm_torrent::files_from_bytes(torrent)?;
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
