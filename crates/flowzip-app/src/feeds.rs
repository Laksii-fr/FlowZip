//! Feeds (RSS, Atom): what is new in them is downloaded by itself, or only what has certain words.
//! They are looked at now and then for as long as FlowZip runs, and kept in a file of their own.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use anyhow::{Context as _, bail};
use flowzip_engine::Options;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::manager::{Manager, now};

/// How often each is looked at.
const EVERY: u64 = 30 * 60;
/// A feed may be at most this long, and this many of what was in it are remembered.
const MOST: usize = 8 << 20;
const SEEN: usize = 5000;
/// What can't be downloaded is tried so often, each time the feed is looked at.
const TRIES: u32 = 6;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feed {
    pub id: u64,
    pub url: String,
    pub name: String,
    /// Words of which all have to be in a title, and of which none may be.
    pub with: String,
    pub without: String,
    pub on: bool,
    /// The queue its downloads go into.
    pub queue: Option<u64>,
    /// When it was last looked at (seconds since 1970), and what was wrong then.
    pub looked: Option<u64>,
    pub why: Option<String>,
    /// How many were downloaded, and the title of the last.
    pub got: u64,
    pub last: Option<String>,
    /// What was in it already.
    seen: Vec<String>,
    /// How often what couldn't be downloaded was tried.
    tried: HashMap<String, u32>,
}

/// One entry of a feed.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entry {
    pub key: String,
    pub title: String,
    pub link: String,
}

impl Feed {
    /// Whether what is called `title` is wanted.
    fn wants(&self, title: &str) -> bool {
        let title = title.to_lowercase();
        let has = |word: &str| title.contains(&word.to_lowercase());
        let some = |s: &str| s.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        some(&self.with).iter().all(|w| has(w)) && !some(&self.without).iter().any(|w| has(w))
    }
}

/// What is in the feed `bytes`: its name and its entries, the newest first as it has them.
pub fn read(bytes: &[u8]) -> anyhow::Result<(String, Vec<Entry>)> {
    let feed = feed_rs::parser::parse(bytes).context("That isn't a feed.")?;
    let name = feed.title.map(|t| t.content).unwrap_or_default();
    let entries = feed.entries.into_iter().filter_map(|e| {
        // The file it is about, else its page's link.
        let media = e.media.iter().flat_map(|m| &m.content);
        let file = media
            .filter_map(|c| c.url.as_ref())
            .map(Url::to_string)
            .next();
        let enclosed = e
            .links
            .iter()
            .find(|l| l.rel.as_deref() == Some("enclosure"));
        let magnet = e.links.iter().find(|l| l.href.starts_with("magnet:"));
        let link = magnet.or(enclosed).map(|l| l.href.clone()).or(file);
        let link = link.or_else(|| e.links.first().map(|l| l.href.clone()))?;
        let title = e.title.map(|t| t.content).unwrap_or_else(|| link.clone());
        let key = if e.id.is_empty() { link.clone() } else { e.id };
        Some(Entry {
            key,
            title: title.trim().to_owned(),
            link,
        })
    });
    Ok((name.trim().to_owned(), entries.collect()))
}

pub struct Feeds {
    file: PathBuf,
    all: Mutex<Vec<Feed>>,
}

impl Feeds {
    pub fn open(data: &Path) -> Feeds {
        let file = data.join("feeds.json");
        let all = std::fs::read(&file).ok();
        let all = all.and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Feeds {
            file,
            all: Mutex::new(all.unwrap_or_default()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Feed>> {
        self.all.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, all: &[Feed]) {
        let new = self.file.with_extension("new.json");
        if std::fs::write(&new, serde_json::to_vec(all).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(new, &self.file);
        }
    }

    pub fn all(&self) -> Vec<Feed> {
        let mut all = self.lock().clone();
        for f in &mut all {
            // What it has seen is of no use to a window.
            f.seen.clear();
            f.tried.clear();
        }
        all
    }

    async fn fetch(url: &str, opts: &Options) -> anyhow::Result<(String, Vec<Entry>)> {
        let url = Url::parse(url.trim())
            .ok()
            .filter(|u| matches!(u.scheme(), "http" | "https"));
        let url = url.context("A feed's address starts with http:// or https://")?;
        let client = flowzip_engine::download::http_client(opts, &url)?;
        let asked = client.get(url).timeout(Duration::from_secs(30)).send();
        let mut answer = asked.await?.error_for_status()?;
        let mut bytes = Vec::new();
        while let Some(part) = answer.chunk().await? {
            bytes.extend_from_slice(&part);
            if bytes.len() > MOST {
                bail!("That feed is too large.");
            }
        }
        read(&bytes)
    }

    /// Add the feed at `url`. What is in it now is old: only what comes later is downloaded.
    /// Returns it with its entries.
    pub async fn add(&self, url: &str, opts: &Options) -> anyhow::Result<(Feed, Vec<Entry>)> {
        let url = url.trim().to_owned();
        if self.lock().iter().any(|f| f.url == url) {
            bail!("You have that feed already.");
        }
        let (name, entries) = Self::fetch(&url, opts).await?;
        let mut all = self.lock();
        let feed = Feed {
            id: all.iter().map(|f| f.id).max().unwrap_or(0) + 1,
            name: if name.is_empty() { url.clone() } else { name },
            url,
            on: true,
            looked: Some(now()),
            seen: entries.iter().map(|e| e.key.clone()).collect(),
            ..Feed::default()
        };
        all.push(feed.clone());
        self.save(&all);
        Ok((feed, entries))
    }

    /// Change what can be about the feed `new`.
    pub fn set(&self, new: Feed) {
        let mut all = self.lock();
        if let Some(f) = all.iter_mut().find(|f| f.id == new.id) {
            (f.name, f.with, f.without) = (new.name, new.with, new.without);
            (f.on, f.queue) = (new.on, new.queue);
        }
        self.save(&all);
    }

    pub fn remove(&self, id: u64) {
        let mut all = self.lock();
        all.retain(|f| f.id != id);
        self.save(&all);
    }

    /// Look at the feeds whose turn it is (`all`: at each), and download what is new and wanted.
    /// How many were.
    pub async fn look(&self, manager: &Arc<Manager>, all: bool) -> usize {
        let due = |f: &&Feed| f.on && (all || f.looked.is_none_or(|at| now() >= at + EVERY));
        let feeds: Vec<Feed> = self.lock().iter().filter(due).cloned().collect();
        let mut added = 0;
        for feed in feeds {
            let read = Self::fetch(&feed.url, &manager.net()).await;
            let mut got = Vec::new();
            let (mut keys, mut failed) = (Vec::new(), Vec::new());
            if let Ok((_, entries)) = &read {
                let seen: HashSet<_> = feed.seen.iter().collect();
                for e in entries.iter().rev().filter(|e| !seen.contains(&e.key)) {
                    if !feed.wants(&e.title) {
                        keys.push(e.key.clone());
                        continue;
                    }
                    match manager.add_from_feed(&e.link, feed.queue).await {
                        Ok(_) => {
                            got.push(e.title.clone());
                            keys.push(e.key.clone());
                        }
                        // The server may only be busy.
                        Err(_) => failed.push(e.key.clone()),
                    }
                }
            }
            added += got.len();
            let mut all = self.lock();
            if let Some(f) = all.iter_mut().find(|f| f.id == feed.id) {
                f.looked = Some(now());
                f.why = read.err().map(|e| format!("{e:#}"));
                f.got += got.len() as u64;
                f.last = got.pop().or(f.last.take());
                for key in failed {
                    let tries = f.tried.entry(key.clone()).or_default();
                    *tries += 1;
                    if *tries >= TRIES {
                        keys.push(key);
                    }
                }
                f.tried.retain(|key, _| !keys.contains(key));
                f.seen.extend(keys);
                let over = f.seen.len().saturating_sub(SEEN);
                f.seen.drain(..over);
            }
            self.save(&all);
        }
        added
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feeds_of_both_kinds_are_read() {
        let rss = br#"<?xml version="1.0"?><rss version="2.0"><channel><title> Shows </title>
            <item><title>Show S01E02 1080p</title><guid>b</guid><link>https://a.test/page</link><enclosure url="https://a.test/2.torrent" type="application/x-bittorrent" length="1"/></item>
            <item><title>Show S01E01 720p</title><link>magnet:?xt=urn:btih:aa</link></item></channel></rss>"#;
        let (name, all) = read(rss).unwrap();
        assert_eq!((name.as_str(), all.len()), ("Shows", 2));
        assert_eq!(
            (all[0].key.as_str(), all[0].link.as_str()),
            ("b", "https://a.test/2.torrent")
        );
        assert_eq!(all[1].link, "magnet:?xt=urn:btih:aa");
        let atom = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>News</title><id>x</id><updated>2026-01-01T00:00:00Z</updated>
            <entry><title>One</title><id>1</id><updated>2026-01-01T00:00:00Z</updated><link href="https://a.test/1.zip"/></entry></feed>"#;
        assert_eq!(read(atom).unwrap().1[0].link, "https://a.test/1.zip");
        assert!(read(b"<html>").is_err());
    }

    #[test]
    fn only_what_has_the_words_is_wanted() {
        let feed = Feed {
            with: "show 1080P".into(),
            without: "cam".into(),
            ..Feed::default()
        };
        assert!(feed.wants("The Show S01E02 1080p"));
        assert!(!feed.wants("The Show S01E02 720p") && !feed.wants("Show 1080p CAM"));
        assert!(Feed::default().wants("anything"));
    }
}
