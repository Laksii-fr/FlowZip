//! A ZIP taken out front to back, from a server that sends no parts of it: one connection, each
//! file unpacked as it arrives, what isn't wanted read past. Without the table at the archive's
//! end, each file is what its own local header says. A writer that didn't know a file's size
//! beforehand (a data descriptor: bit 3 of its flags) says it after the data: Deflate ends by
//! itself, so it is checked then; stored data doesn't, and is refused ([`Problem::Unsized`]).
//!
//! Only the table knows which entries are symbolic links: one is written as a small file holding
//! its target, never as a link.

use std::io::{self, BufRead, Read};
use std::sync::Arc;

use bytes::{Buf as _, Bytes, BytesMut};
use reqwest::{Response, StatusCode, header};
use tokio_util::sync::CancellationToken;

use super::{
    CENTRAL, Checked, END, END64, Entry, Failure, LOCAL, LOCAL_FIXED, MAX_ENTRIES, MAX_NAME,
    Problem, Run, Server, Unpack, Wanted, answered, blocking, decode_name, extra_field, failed,
    mismatch, plain_path, reason, u16_at, u32_at, u64_at, undecoded,
};
use crate::download::{ConnStatus, Error, cancellable, is_web_page};
use crate::limiter::Limiter;

/// What a data descriptor may begin with.
const DESCRIPTOR: &[u8; 4] = b"PK\x07\x08";

impl Run {
    /// Take everything `wanted` out of the archive as it arrives.
    pub(super) async fn stream(
        self: Arc<Self>,
        server: Arc<Server>,
        wanted: Wanted,
    ) -> Result<(), Error> {
        let resp = server.send(Default::default()).await?;
        if is_web_page(resp.headers()) {
            return Err(Error::GotWebPage);
        }
        if resp.status() != StatusCode::OK {
            answered(resp.status(), resp.headers())?;
        }
        let size = resp
            .headers()
            .get(header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok()?.parse().ok());
        // How much comes out isn't known: the view counts what comes in. Nothing to go on from.
        self.begin(size, 0, 1);
        {
            let mut v = self.view.lock().unwrap();
            v.resumable = Some(false);
            if let Some(c) = v.connections.first_mut() {
                c.status = ConnStatus::Receiving;
            }
        }
        let run = self.clone();
        let mut source = Source {
            rt: tokio::runtime::Handle::current(),
            resp,
            limiters: [Some(self.limiter.clone()), server.opts.global.clone()],
            cancel: server.cancel.clone(),
            failure: Failure::default(),
            run: self,
            have: BytesMut::new(),
            at: 0,
        };
        blocking(move || {
            let failure = source.failure.clone();
            run.entries(&mut source, &wanted)
                .map_err(|e| failure.lock().unwrap().take().unwrap_or(e))
        })
        .await
    }

    /// Every entry of the archive, until its table begins.
    fn entries(&self, source: &mut Source, Wanted(wanted): &Wanted) -> Result<(), Error> {
        for n in 0.. {
            let offset = source.at;
            let head = source.peek(4)?;
            if head == CENTRAL || head == END || head == END64 {
                return Ok(());
            }
            if head != LOCAL {
                return Err(match n {
                    0 => Problem::NotZip,
                    _ => Problem::Damaged("no header where a file ends"),
                }
                .into());
            }
            if n == MAX_ENTRIES {
                return Err(Problem::TooBig.into());
            }
            let found = Found::read(source, offset)?;
            let e = &found.entry;
            let safe = plain_path(&e.name);
            let wanted = safe && wanted(e);
            if !safe {
                self.report.lock().unwrap().left_out += 1;
            } else if wanted
                && !e.dir
                && let Some(why) = e.refused()
            {
                let skipped = (e.name.clone(), why);
                self.report.lock().unwrap().skipped.push(skipped);
            }
            let take = wanted && !e.dir && e.refused().is_none();
            if wanted && e.dir {
                (self.sink)(e, &mut io::empty())?;
            }
            let data_at = source.at;
            let failure = source.failure.clone();
            if found.ends_itself() {
                // Its size is known once it is unpacked, wanted or not.
                let mut data = Inflated {
                    inner: Some(flate2::bufread::DeflateDecoder::new(&mut *source)),
                    hasher: crc32fast::Hasher::new(),
                    count: 0,
                    data_at,
                    zip64: found.zip64,
                    failure: &failure,
                };
                if take {
                    self.put(e, &mut data, &failure)?;
                } else {
                    io::copy(&mut data, &mut io::sink()).map_err(|e| reason(&failure, e))?;
                }
                continue;
            }
            if take {
                let data = Unpack::new(&mut *source, e)?;
                let out = self.put(e, &mut Checked::new(data, e, &|_| {}, &failure), &failure);
                self.settle(e, out)?;
            }
            source.skip_to(data_at.saturating_add(e.compressed))?;
            if found.descriptor {
                descriptor(source, e.crc32, e.compressed, e.size, found.zip64)?;
            }
        }
        Ok(())
    }
}

/// An entry as its local header has it.
struct Found {
    entry: Entry,
    /// Its CRC-32 and sizes follow its data.
    descriptor: bool,
    /// Those sizes are 8 bytes long each.
    zip64: bool,
}

impl Found {
    /// The local header at `source`, which is `offset` bytes into the archive.
    fn read(source: &mut Source, offset: u64) -> Result<Found, Error> {
        let mut head = [0; LOCAL_FIXED];
        source.read_exact(&mut head)?;
        let field16 = |at| u16_at(&head, at).unwrap_or(0);
        let field32 = |at| u32_at(&head, at).unwrap_or(0);
        let (flags, method) = (field16(6), field16(8));
        let (name_len, extra_len) = (usize::from(field16(26)), usize::from(field16(28)));
        if name_len > MAX_NAME {
            return Err(Problem::Damaged("a name is too long").into());
        }
        let mut raw_name = vec![0; name_len];
        source.read_exact(&mut raw_name)?;
        let mut extra = vec![0; extra_len];
        source.read_exact(&mut extra)?;

        let (mut compressed, mut size) = (u64::from(field32(18)), u64::from(field32(22)));
        let wide = extra_field(&extra, 0x0001);
        let cut = Problem::Damaged("a ZIP64 field is cut short");
        let mut at = 0;
        for v in [&mut size, &mut compressed] {
            if *v == 0xFFFF_FFFF {
                *v = wide.and_then(|w| u64_at(w, at)).ok_or(cut.clone())?;
                at += 8;
            }
        }
        let name = decode_name(&raw_name, flags & (1 << 11) != 0).replace('\\', "/");
        let mut found = Found {
            descriptor: flags & 8 != 0,
            zip64: wide.is_some(),
            entry: Entry {
                dir: name.ends_with('/'),
                link: false,
                method,
                encrypted: flags & 0x41 != 0,
                crc32: field32(14),
                compressed,
                size,
                offset,
                limit: u64::MAX,
                dos_time: (field16(12), field16(10)),
                raw_name,
                name,
            },
        };
        if found.ends_itself() {
            found.entry.size = u64::MAX;
        } else if found.unsaid() {
            // Nothing in it (a folder, an empty file), if its descriptor is here already.
            let empty = source.peek(16)?;
            if &empty[..4] != DESCRIPTOR || empty[4..].iter().any(|b| *b != 0) {
                return Err(Problem::Unsized(found.entry.name).into());
            }
        }
        Ok(found)
    }

    /// Its header leaves its size to its descriptor.
    fn unsaid(&self) -> bool {
        self.descriptor && self.entry.compressed == 0
    }

    /// Its data says where it ends, and nothing before it does.
    fn ends_itself(&self) -> bool {
        self.unsaid() && self.entry.method == 8 && !self.entry.encrypted
    }
}

/// The data descriptor at `source`, which must say what its file came to. Its signature is
/// optional, and its sizes are 4 or 8 bytes long, whatever the header lets expect.
fn descriptor(
    source: &mut Source,
    crc32: u32,
    compressed: u64,
    size: u64,
    zip64: bool,
) -> Result<(), Error> {
    let wrong = || Error::from(Problem::Mismatch("its data descriptor says otherwise"));
    let mut word = [0; 4];
    source.read_exact(&mut word)?;
    if &word == DESCRIPTOR {
        source.read_exact(&mut word)?;
    }
    if u32::from_le_bytes(word) != crc32 {
        return Err(wrong());
    }
    let mut first = [0; 8];
    source.read_exact(&mut first)?;
    let short = [
        (compressed as u32).to_le_bytes(),
        (size as u32).to_le_bytes(),
    ]
    .concat();
    if !zip64 && first[..] == short[..] {
        return Ok(());
    }
    let mut second = [0; 8];
    if zip64 && first[..] == short[..] && first != compressed.to_le_bytes() {
        return Ok(());
    }
    source.read_exact(&mut second)?;
    if first != compressed.to_le_bytes() || second != size.to_le_bytes() {
        return Err(wrong());
    }
    Ok(())
}

/// A Deflate file whose size is known only at its end, its descriptor read and checked there.
struct Inflated<'a> {
    /// None once it ended.
    inner: Option<flate2::bufread::DeflateDecoder<&'a mut Source>>,
    hasher: crc32fast::Hasher,
    count: u64,
    data_at: u64,
    zip64: bool,
    failure: &'a Failure,
}

impl Read for Inflated<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let Some(inner) = self.inner.as_mut().filter(|_| !buf.is_empty()) else {
            return Ok(0);
        };
        let n = inner.read(buf).map_err(|e| undecoded(self.failure, e))?;
        if n > 0 {
            self.hasher.update(&buf[..n]);
            self.count += n as u64;
            return Ok(n);
        }
        let source = self.inner.take().expect("not ended yet").into_inner();
        let compressed = source.at - self.data_at;
        let crc32 = self.hasher.clone().finalize();
        match descriptor(source, crc32, compressed, self.count, self.zip64) {
            Ok(()) => Ok(0),
            Err(Error::Zip(Problem::Mismatch(why))) => Err(mismatch(self.failure, why)),
            Err(e) => Err(failed(self.failure, e)),
        }
    }
}

/// The archive as it arrives, on a thread that may wait: each byte paid for under the
/// download's limit and the global one, a cancel heard at every wait. Its end comes after its
/// table, so one before that is a connection that broke.
struct Source {
    rt: tokio::runtime::Handle,
    resp: Response,
    limiters: [Option<Arc<Limiter>>; 2],
    cancel: CancellationToken,
    failure: Failure,
    run: Arc<Run>,
    /// Arrived, not read yet.
    have: BytesMut,
    /// How far into the archive the next byte read is.
    at: u64,
}

impl Source {
    /// The next `n` bytes, left to be read.
    fn peek(&mut self, n: usize) -> io::Result<&[u8]> {
        while self.have.len() < n {
            let more = self.more()?;
            self.have.extend_from_slice(&more);
        }
        Ok(&self.have[..n])
    }

    fn more(&mut self) -> io::Result<Bytes> {
        let (resp, cancel, limiters) = (&mut self.resp, &self.cancel, &self.limiters);
        let chunk = self.rt.block_on(cancellable(cancel, async {
            let chunk = resp.chunk().await?.ok_or(Error::ShortBody)?;
            for l in limiters.iter().flatten() {
                l.acquire(chunk.len() as u64).await;
            }
            Ok(chunk)
        }));
        let chunk = chunk.map_err(|e| failed(&self.failure, e))?;
        self.run.progress(chunk.len() as u64);
        Ok(chunk)
    }

    fn skip_to(&mut self, offset: u64) -> io::Result<()> {
        while self.at < offset {
            let n = self.fill_buf()?.len() as u64;
            self.consume(n.min(offset - self.at) as usize);
        }
        Ok(())
    }
}

impl BufRead for Source {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        self.peek(1)?;
        Ok(&self.have)
    }

    fn consume(&mut self, n: usize) {
        self.have.advance(n);
        self.at += n as u64;
    }
}

impl Read for Source {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let n = self.fill_buf()?.read(buf)?;
        self.consume(n);
        Ok(n)
    }
}
