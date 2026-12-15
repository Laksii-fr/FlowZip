//! The bytes of a ZIP's files fetched over several connections at once: neighbouring files are
//! put together into one [`Job`], each job's bytes are asked for in [`PIECE`]s side by side, and
//! [`Pieces`] hands them on in order (a Deflate stream can only be unpacked from its start).
//!
//! Memory: a piece holds one of [`Pool`]'s slots from before it is asked for until its last byte
//! was read, so at most `slots * PIECE` bytes wait to be unpacked, however slow the disk is. A
//! job takes its slots in the order its pieces are read in: whoever holds one can always go on,
//! so jobs waiting for slots never wait for each other.

use std::io::{self, Read};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use bytes::Bytes;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use super::{Entry, LOCAL_FIXED, Listing, Server};
use crate::download::{
    ConnStatus, ConnView, Error, Snapshot, cancellable, keep_trying, retry_wait,
};
use crate::limiter::Limiter;

/// The most one request asks for.
pub(super) const PIECE: u64 = 4 << 20;
/// Small files are put together up to this many bytes and files.
const JOB_BYTES: u64 = 8 << 20;
const JOB_FILES: usize = 512;
/// Bytes nobody asked for that are fetched anyway rather than ending a job.
const GAP: u64 = 64 << 10;
/// The most pieces held at once, whatever the connections: 128 MiB.
const MAX_SLOTS: usize = 32;

/// Files that lie close together, fetched as one run of bytes and unpacked one after another.
#[derive(Debug)]
pub(super) struct Job {
    pub start: u64,
    pub end: u64,
    /// In the order they lie in.
    pub files: Vec<Entry>,
}

/// `files` as jobs, in the order they lie in.
pub(super) fn plan(mut files: Vec<Entry>) -> Vec<Job> {
    files.sort_by_key(|e| e.offset);
    let mut jobs: Vec<Job> = Vec::new();
    for e in files {
        // Its header (the fixed part, its name and an extra field as long as one can be) and its
        // data, never past the next entry.
        let len = (LOCAL_FIXED + e.raw_name.len() + 0xFFFF) as u64;
        let end = (e.offset + len).saturating_add(e.compressed).min(e.limit);
        match jobs.last_mut() {
            Some(j)
                if e.offset.saturating_sub(j.end) <= GAP
                    && end - j.start <= JOB_BYTES
                    && j.files.len() < JOB_FILES =>
            {
                j.end = end;
                j.files.push(e);
            }
            _ => jobs.push(Job {
                start: e.offset,
                end,
                files: vec![e],
            }),
        }
    }
    jobs
}

/// Wait before asking `server` again after `e`, the `failures`th in a row since `since`; `e` when
/// that won't help. Any connection that broke is worth it: one that breaks off within an answer's
/// body is told as a body that can't be read, which [`Error::transient`] doesn't count.
pub(super) async fn again(
    server: &Server,
    failures: u32,
    e: Error,
    since: Instant,
) -> Result<(), Error> {
    let opts = &server.opts;
    let passing = e.transient() || matches!(e, Error::Http(_));
    if !passing || !keep_trying(opts, failures, &e, Some(since)) {
        return Err(e);
    }
    let wait = retry_wait(opts, failures, &e).unwrap_or_default();
    cancellable(&server.cancel, async {
        tokio::time::sleep(wait).await;
        Ok(())
    })
    .await
}

/// What every job of a run shares: the connections, the memory and the limits.
pub(super) struct Pool {
    server: Arc<Server>,
    listing: Arc<Listing>,
    /// Permits for the requests open at once.
    connections: Semaphore,
    /// How many of those there are: a busy server lowers it.
    allowed: AtomicU32,
    slots: Arc<Semaphore>,
    limiter: Arc<Limiter>,
    view: Arc<Mutex<Snapshot>>,
    /// The view's connections nobody has now.
    idle: Mutex<Vec<usize>>,
}

impl Pool {
    pub fn new(
        server: Arc<Server>,
        listing: Arc<Listing>,
        limiter: Arc<Limiter>,
        view: Arc<Mutex<Snapshot>>,
    ) -> Arc<Pool> {
        // Half as many again as there are connections: each has its next piece to go on with.
        let slots = (server.opts.connections() as usize * 3).div_ceil(2);
        let slots = slots.min(MAX_SLOTS);
        let connections = server.opts.connections().min(slots as u32);
        Arc::new(Pool {
            connections: Semaphore::new(connections as usize),
            allowed: AtomicU32::new(connections),
            slots: Arc::new(Semaphore::new(slots)),
            idle: Mutex::new((0..connections as usize).rev().collect()),
            server,
            listing,
            limiter,
            view,
        })
    }

    /// The connections a run may have at once, and so the jobs worth running side by side.
    pub fn connections(&self) -> u32 {
        self.allowed.load(Ordering::Relaxed)
    }

    /// Bytes `[start, end)` of the archive, fetched from now on.
    pub fn read(self: &Arc<Self>, start: u64, end: u64) -> Pieces {
        let (queue, pieces) = unbounded_channel();
        let pool = self.clone();
        tokio::spawn(async move {
            let mut at = start;
            while at < end {
                let len = PIECE.min(end - at);
                let slot = cancellable(&pool.server.cancel, async {
                    Ok(pool.slots.clone().acquire_owned().await)
                });
                let Ok(Ok(slot)) = slot.await else { return };
                let (tx, rx) = unbounded_channel();
                if queue.send(Piece { rx, _slot: slot }).is_err() {
                    return;
                }
                let (p, from) = (pool.clone(), at);
                tokio::spawn(async move { p.fetch(from, len, tx).await });
                at += len;
            }
        });
        Pieces {
            rt: tokio::runtime::Handle::current(),
            pool: self.clone(),
            queue: pieces,
            piece: None,
            chunk: Bytes::new(),
            at: start,
            end,
            failure: Arc::default(),
        }
    }

    /// Fetch bytes `[from, from + len)` into `to`, going on from where a connection that failed
    /// left off; the last thing sent is why it was given up, if it was.
    async fn fetch(&self, from: u64, len: u64, to: UnboundedSender<Result<Bytes, Error>>) {
        let (mut got, mut failures, mut since) = (0, 0, None);
        loop {
            let (before, open) = (got, self.connections());
            let Err(e) = self.ask(from, len, &mut got, &to).await else {
                return;
            };
            if got > before {
                (failures, since) = (0, None);
            }
            // A busy server is no failure while there are connections to give up ([`Pool::ask`]).
            if !(matches!(e, Error::Throttled(..)) && open > 1) {
                failures += 1;
            }
            let since = *since.get_or_insert_with(Instant::now);
            let e = match again(&self.server, failures, e, since).await {
                Ok(()) if to.is_closed() => return,
                Ok(()) => continue,
                Err(e) => e,
            };
            let _ = to.send(Err(e));
            return;
        }
    }

    /// One request of [`Pool::fetch`]: what is missing after `got` bytes.
    async fn ask(
        &self,
        from: u64,
        len: u64,
        got: &mut u64,
        to: &UnboundedSender<Result<Bytes, Error>>,
    ) -> Result<(), Error> {
        let cancel = &self.server.cancel;
        let permit = cancellable(cancel, async {
            Ok(self.connections.acquire().await.expect("never closed"))
        })
        .await?;
        let line = Line::take(self);
        let asked = self.server.ask(&self.listing, from + *got, len - *got);
        let mut resp = match asked.await {
            Ok(resp) => resp,
            Err(e) => {
                // A server with a limit on connections: one fewer from now on, until one is left.
                if matches!(e, Error::Throttled(..)) && self.one_fewer() {
                    permit.forget();
                }
                return Err(e);
            }
        };
        line.set(ConnStatus::Receiving);
        loop {
            let chunk = cancellable(cancel, async { Ok(resp.chunk().await?) }).await?;
            let Some(chunk) = chunk else { break };
            let n = chunk.len() as u64;
            if *got + n > len {
                return Err(Error::BadRange("more bytes than asked".into()));
            }
            self.pay(n).await?;
            *got += n;
            line.with(|c| c.downloaded += n);
            if to.send(Ok(chunk)).is_err() {
                // Nobody reads it any more.
                return Ok(());
            }
        }
        if *got < len {
            return Err(Error::ShortBody);
        }
        Ok(())
    }

    /// Wait until `n` more bytes fit under the download's limit and the global one.
    async fn pay(&self, n: u64) -> Result<(), Error> {
        cancellable(&self.server.cancel, async {
            self.limiter.acquire(n).await;
            if let Some(g) = &self.server.opts.global {
                g.acquire(n).await;
            }
            Ok(())
        })
        .await
    }

    /// One connection fewer for good; false when only one is left.
    fn one_fewer(&self) -> bool {
        self.allowed
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                (n > 1).then(|| n - 1)
            })
            .is_ok()
    }
}

/// One of the view's connections, while a request is open.
struct Line<'a> {
    pool: &'a Pool,
    id: Option<usize>,
}

impl<'a> Line<'a> {
    fn take(pool: &'a Pool) -> Self {
        let id = pool.idle.lock().unwrap().pop();
        let line = Line { pool, id };
        line.set(ConnStatus::Connecting);
        line
    }

    fn set(&self, status: ConnStatus) {
        self.with(|c| c.status = status);
    }

    fn with(&self, change: impl FnOnce(&mut ConnView)) {
        let mut v = self.pool.view.lock().unwrap();
        if let Some(c) = self.id.and_then(|id| v.connections.get_mut(id)) {
            change(c);
        }
    }
}

impl Drop for Line<'_> {
    fn drop(&mut self) {
        if let Some(id) = self.id {
            self.set(ConnStatus::Finished);
            self.pool.idle.lock().unwrap().push(id);
        }
    }
}

/// A piece on its way, and the memory it may take.
struct Piece {
    rx: UnboundedReceiver<Result<Bytes, Error>>,
    _slot: OwnedSemaphorePermit,
}

/// A run of the archive's bytes to read, on a thread that may wait.
pub(super) struct Pieces {
    rt: tokio::runtime::Handle,
    pool: Arc<Pool>,
    queue: UnboundedReceiver<Piece>,
    piece: Option<Piece>,
    chunk: Bytes,
    /// Where in the archive the next byte read lies, and where the run ends.
    at: u64,
    end: u64,
    /// Why a read failed, as the engine says it (a read's `io::Error` can't carry it whole).
    pub failure: super::Failure,
}

impl Pieces {
    /// Read past everything before `offset`; what was read already is not an error.
    pub fn skip_to(&mut self, offset: u64) -> io::Result<()> {
        let n = offset.saturating_sub(self.at);
        io::copy(&mut self.take(n), &mut io::sink()).map(drop)
    }

    /// The next bytes that arrived; None at the end of the run.
    fn next(&mut self) -> Result<Option<Bytes>, Error> {
        if self.at >= self.end {
            return Ok(None);
        }
        let (rt, pool) = (self.rt.clone(), self.pool.clone());
        rt.block_on(cancellable(&pool.server.cancel, async {
            loop {
                if let Some(p) = &mut self.piece {
                    match p.rx.recv().await {
                        Some(r) => return r.map(Some),
                        // All of it was read: its memory is given back.
                        None => self.piece = None,
                    }
                }
                self.piece = Some(self.queue.recv().await.ok_or(Error::Cancelled)?);
            }
        }))
    }
}

impl Read for Pieces {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        while self.chunk.is_empty() {
            match self.next() {
                Ok(Some(c)) => self.chunk = c,
                Ok(None) => return Ok(0),
                Err(e) => return Err(super::failed(&self.failure, e)),
            }
        }
        let n = buf.len().min(self.chunk.len());
        buf[..n].copy_from_slice(&self.chunk.split_to(n));
        self.at += n as u64;
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(offset: u64, compressed: u64, limit: u64) -> Entry {
        Entry {
            name: format!("f{offset}"),
            dir: false,
            link: false,
            method: 0,
            encrypted: false,
            crc32: 0,
            compressed,
            size: compressed,
            offset,
            limit,
            dos_time: (0, 0),
            raw_name: b"f".to_vec(),
        }
    }

    #[test]
    fn small_neighbours_share_a_job_and_a_large_file_has_its_own() {
        let mb = 1 << 20;
        let files = vec![
            entry(40 * mb, 100, 41 * mb),
            entry(0, 100, 131),
            entry(131, 100, 262),
            entry(262, 30 * mb, 262 + 31 + 30 * mb),
        ];
        let jobs = plan(files);
        let got: Vec<_> = jobs.iter().map(|j| (j.start, j.files.len())).collect();
        assert_eq!(got, [(0, 2), (262, 1), (40 * mb, 1)]);
        // Never past the next entry, nor further than a header can reach.
        assert_eq!(jobs[0].end, 262);
        assert_eq!(jobs[2].end, 40 * mb + 31 + 0xFFFF + 100);
        for j in &jobs {
            assert!(
                j.files
                    .iter()
                    .all(|e| j.start <= e.offset && e.offset < j.end)
            );
        }
    }

    #[test]
    fn a_job_holds_so_many_files() {
        let files = (0..1000).map(|i| entry(i * 40, 9, i * 40 + 40)).collect();
        let jobs = plan(files);
        assert_eq!(jobs.len(), 2);
        assert_eq!(jobs[0].files.len(), JOB_FILES);
        assert_eq!(jobs[0].end, jobs[1].start);
    }
}
