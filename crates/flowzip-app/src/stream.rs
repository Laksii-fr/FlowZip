//! A video or a song played while it downloads: mpv reads it from a small server here, which gives
//! what is on the disk already and waits for the rest, having the download bring that first.
//!
//! It listens on 127.0.0.1 only, on a port the system picks, and answers only under a random name of
//! its own, for the downloads that were asked to be played.

use std::collections::HashMap;
use std::fs::File;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use flowzip_engine::naming;
use flowzip_tools::partserve::{Asked, closed, parse_request, random_name, read_head, reply};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use url::Url;

use crate::manager::{Film, Manager, Place};

/// How much is read and given at once.
const CHUNK: u64 = 256 << 10;
/// How often it is looked whether what is waited for has come.
const LOOK: Duration = Duration::from_millis(100);
/// The usual order is gone back to when nobody has read for this long: a player that skips closes
/// one connection and opens another.
const LEFT: Duration = Duration::from_secs(3);

/// What is played, and its file, open for as long as it may be: a web page's video is removed once
/// it is made into another.
#[derive(Clone)]
struct Shown {
    film: Film,
    file: Arc<Mutex<Option<Arc<File>>>>,
}

impl Shown {
    async fn new(film: Film) -> Shown {
        let file = open(&film.path).await;
        Shown {
            film,
            file: Arc::new(Mutex::new(file)),
        }
    }

    fn keep(&self, file: &Arc<File>) {
        *lock(&self.file) = Some(file.clone());
    }

    /// The player is at `at`. Of a sound, which is there, that says nothing.
    fn want(&self, manager: &Manager, id: u64, at: u64) {
        if !self.film.is_sound() {
            manager.watch_from(id, at);
        }
    }

    fn kept(&self) -> Option<Arc<File>> {
        lock(&self.file).clone()
    }
}

struct Inner {
    manager: Arc<Manager>,
    token: String,
    /// By their download, and whether they are the sound beside it. Of one download at a time.
    films: Mutex<HashMap<(u64, bool), Shown>>,
    /// How many read each.
    readers: Mutex<HashMap<u64, usize>>,
}

/// The server, started with the first that is played.
#[derive(Default)]
pub struct Streams(tokio::sync::Mutex<Option<(SocketAddr, Arc<Inner>)>>);

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(|e| e.into_inner())
}

impl Streams {
    /// The address to play the download `id` at while it is on its way, and that of the sound to
    /// play with it.
    pub async fn url(&self, manager: &Arc<Manager>, id: u64) -> anyhow::Result<(Url, Option<Url>)> {
        let (film, sound) = manager.film(id)?;
        let mut there = self.0.lock().await;
        if there.is_none() {
            let listener = TcpListener::bind("127.0.0.1:0").await?;
            let inner = Arc::new(Inner {
                manager: manager.clone(),
                token: random_name()?,
                films: Default::default(),
                readers: Default::default(),
            });
            let at = listener.local_addr()?;
            tokio::spawn(accept(listener, inner.clone()));
            *there = Some((at, inner));
        }
        let (at, inner) = there.as_ref().expect("made above");
        let url = |name: &str, sound: bool| -> anyhow::Result<Url> {
            let mut url = Url::parse(&format!("http://{at}"))?;
            let kind = if sound { "sound" } else { "film" };
            url.path_segments_mut().expect("it has a path").extend([
                &inner.token,
                &id.to_string(),
                kind,
                name,
            ]);
            Ok(url)
        };
        let urls = (
            url(&film.name, false)?,
            sound.as_ref().map(|s| url(&s.name, true)).transpose()?,
        );
        let mut films = HashMap::from([((id, false), Shown::new(film).await)]);
        if let Some(sound) = sound {
            films.insert((id, true), Shown::new(sound).await);
        }
        *lock(&inner.films) = films;
        Ok(urls)
    }

    /// Nothing is played any more: let go of its files.
    pub async fn forget(&self) {
        if let Some((_, inner)) = self.0.lock().await.as_ref() {
            lock(&inner.films).clear();
        }
    }
}

async fn accept(listener: TcpListener, inner: Arc<Inner>) {
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                tokio::spawn(serve(stream, inner.clone()));
            }
            Err(_) => tokio::time::sleep(LOOK).await,
        }
    }
}

/// Counted among those who read a download for as long as it is there.
struct Reader(Arc<Inner>, u64);

impl Reader {
    fn new(inner: &Arc<Inner>, id: u64) -> Reader {
        *lock(&inner.readers).entry(id).or_default() += 1;
        Reader(inner.clone(), id)
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        let (inner, id) = (self.0.clone(), self.1);
        tokio::spawn(async move {
            tokio::time::sleep(LEFT).await;
            let mut readers = lock(&inner.readers);
            let left = readers.entry(id).or_insert(1);
            *left -= 1;
            if *left == 0 {
                readers.remove(&id);
                inner.manager.unwatch(id);
            }
        });
    }
}

async fn serve(mut stream: TcpStream, inner: Arc<Inner>) {
    let head = tokio::time::timeout(Duration::from_secs(10), read_head(&mut stream)).await;
    let Ok(Some(head)) = head else { return };
    let Some(asked) = parse_request(&head) else {
        return reply(&mut stream, "400 Bad Request").await;
    };
    let Some((id, sound, shown)) = named(&inner, &asked) else {
        return reply(&mut stream, "404 Not Found").await;
    };
    let (start, end) = asked.range.unwrap_or((0, None));
    let head = match shown.film.size {
        Some(size) if start >= size => {
            return reply(&mut stream, "416 Range Not Satisfiable").await;
        }
        Some(size) => {
            let last = end.map_or(size - 1, |e| e.min(size - 1));
            let (status, range) = match asked.range {
                Some(_) => (
                    "206 Partial Content",
                    format!("Content-Range: bytes {start}-{last}/{size}\r\n"),
                ),
                None => ("200 OK", String::new()),
            };
            format!(
                "HTTP/1.1 {status}\r\nAccept-Ranges: bytes\r\n{range}Content-Length: {}\r\n",
                last + 1 - start
            )
        }
        // It is over when the connection is.
        None if start > 0 => return reply(&mut stream, "416 Range Not Satisfiable").await,
        None => "HTTP/1.1 200 OK\r\nAccept-Ranges: none\r\n".into(),
    };
    let head = format!("{head}Content-Type: application/octet-stream\r\nConnection: close\r\n\r\n");
    if stream.write_all(head.as_bytes()).await.is_err() || asked.head_only {
        return;
    }
    let end = match (shown.film.size, end) {
        (Some(size), Some(end)) => size.min(end.saturating_add(1)),
        (Some(size), None) => size,
        (None, _) => u64::MAX,
    };
    // All of the sound is there: where it is read says nothing.
    let _reader = (!sound).then(|| Reader::new(&inner, id));
    let (mut rd, mut wr) = stream.split();
    // The player closes it as soon as it reads elsewhere, also while this waits.
    tokio::select! {
        () = closed(&mut rd) => {}
        _ = give(&mut wr, &inner.manager, id, &shown, start, end) => {}
    }
}

/// The download `asked` names, and whether it is the sound of it.
fn named(inner: &Inner, asked: &Asked) -> Option<(u64, bool, Shown)> {
    let mut parts = asked.path.trim_start_matches('/').splitn(4, '/');
    if parts.next()? != inner.token {
        return None;
    }
    let id = parts.next()?.parse().ok()?;
    let sound = parts.next()? == "sound";
    Some((id, sound, lock(&inner.films).get(&(id, sound))?.clone()))
}

/// Write the bytes from `at` to `end` of the download `id`, each once it is there.
async fn give(
    to: &mut (impl tokio::io::AsyncWrite + Unpin),
    manager: &Manager,
    id: u64,
    shown: &Shown,
    mut at: u64,
    end: u64,
) -> std::io::Result<()> {
    let film = &shown.film;
    // Opened anew after each wait: the file may have got its name meanwhile, or been begun again.
    let mut file = None;
    let mut torrent = None;
    shown.want(manager, id, at);
    while at < end {
        let most = (end - at).min(CHUNK);
        let read = match manager.place(id, film, at) {
            Place::Gone => return Ok(()),
            Place::Disk(path, there) if there > 0 => {
                if file.is_none() {
                    file = open(&path).await;
                    if let Some(file) = &file {
                        shown.keep(file);
                    }
                }
                match &file {
                    Some(f) => read_at(f, at, most.min(there)).await.ok(),
                    None => None,
                }
            }
            Place::Kept => match shown.kept() {
                Some(f) => match read_at(&f, at, most).await {
                    // Its size wasn't known before.
                    Ok(some) if some.is_empty() => break,
                    some => some.ok(),
                },
                None => return Ok(()),
            },
            Place::Torrent(hash, number) => {
                if torrent.is_none() {
                    torrent = manager.swarm.read(&hash, number, at).await.ok();
                }
                match &mut torrent {
                    Some(t) => {
                        let mut buf = vec![0; most as usize];
                        let some = t.read(&mut buf);
                        match tokio::time::timeout(Duration::from_secs(1), some).await {
                            Ok(Ok(n)) if n > 0 => {
                                buf.truncate(n);
                                Some(buf)
                            }
                            // Not there yet; it may be paused or finished meanwhile.
                            Err(_) => continue,
                            Ok(_) => None,
                        }
                    }
                    None => None,
                }
            }
            Place::Disk(..) | Place::Nowhere => None,
        };
        let Some(some) = read.filter(|some| !some.is_empty()) else {
            (file, torrent) = (None, None);
            tokio::time::sleep(LOOK).await;
            shown.want(manager, id, at);
            continue;
        };
        to.write_all(&some).await?;
        at += some.len() as u64;
    }
    to.flush().await
}

/// The file that is to be `path`, or is it already.
async fn open(path: &Path) -> Option<Arc<File>> {
    let path = path.to_owned();
    let open = move || File::open(naming::part_path(&path)).or_else(|_| File::open(&path));
    let file = tokio::task::spawn_blocking(open).await.ok()?;
    Some(Arc::new(file.ok()?))
}

/// At most `most` bytes of `file` from `at` on; others read it too.
async fn read_at(file: &Arc<File>, at: u64, most: u64) -> std::io::Result<Vec<u8>> {
    let file = file.clone();
    let read = move || {
        let mut buf = vec![0; most as usize];
        #[cfg(unix)]
        let n = std::os::unix::fs::FileExt::read_at(&*file, &mut buf, at)?;
        #[cfg(windows)]
        let n = std::os::windows::fs::FileExt::seek_read(&*file, &mut buf, at)?;
        buf.truncate(n);
        Ok(buf)
    };
    tokio::task::spawn_blocking(read).await?
}
