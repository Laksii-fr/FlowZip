//! How far each film was watched, so that it goes on from there; and what is played after it.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// The ones watched last are kept, this many.
const MOST: usize = 200;
/// Less than this many seconds of a film is no start, and so much of its end is its credits.
const START: f64 = 20.0;
const END: f64 = 0.95;
/// Shorter ones, as most songs, begin anew each time.
const SHORT: f64 = 300.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seen {
    pub path: PathBuf,
    /// Seconds.
    pub at: f64,
    pub length: f64,
    /// Seconds since 1970.
    pub when: u64,
}

impl Seen {
    /// Whether there is something to go on with.
    fn unfinished(&self) -> bool {
        self.length >= SHORT && self.at >= START && self.at < self.length * END
    }
}

pub struct History {
    file: PathBuf,
    all: Mutex<Vec<Seen>>,
}

impl History {
    pub fn open(data: &Path) -> History {
        let file = data.join("watched.json");
        let all = std::fs::read(&file).ok();
        let all = all.and_then(|bytes| serde_json::from_slice(&bytes).ok());
        History {
            file,
            all: Mutex::new(all.unwrap_or_default()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Seen>> {
        self.all.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, all: &[Seen]) {
        let new = self.file.with_extension("new.json");
        let bytes = serde_json::to_vec(all).unwrap_or_default();
        if std::fs::write(&new, bytes).is_ok() {
            let _ = std::fs::rename(new, &self.file);
        }
    }

    /// Where `path` is gone on with, in seconds.
    pub fn at(&self, path: &Path) -> Option<f64> {
        let all = self.lock();
        let seen = all.iter().find(|s| s.path == path && s.unfinished())?;
        Some(seen.at)
    }

    /// `path`, `length` seconds long, was watched as far as `at`.
    pub fn note(&self, path: &Path, at: f64, length: f64) {
        if !at.is_finite() || !length.is_finite() || length < SHORT {
            return;
        }
        let when = SystemTime::now().duration_since(UNIX_EPOCH);
        let seen = Seen {
            path: path.to_owned(),
            at,
            length,
            when: when.unwrap_or_default().as_secs(),
        };
        let mut all = self.lock();
        all.retain(|s| s.path != path);
        all.insert(0, seen);
        all.truncate(MOST);
        self.save(&all);
    }

    /// Those to go on with that are still there, the last first.
    pub fn unfinished(&self) -> Vec<Seen> {
        let all: Vec<_> = self
            .lock()
            .iter()
            .filter(|s| s.unfinished())
            .cloned()
            .collect();
        all.into_iter().filter(|s| s.path.is_file()).collect()
    }

    /// Forget `path`, or all of them.
    pub fn forget(&self, path: Option<&Path>) {
        let mut all = self.lock();
        all.retain(|s| path.is_some_and(|p| p != s.path));
        self.save(&all);
    }
}

/// As people sort names: without regard to case, and a number in them as a number.
pub fn by_name(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    let number = |s: &mut std::iter::Peekable<std::str::Chars>| {
        let mut digits = String::new();
        while let Some(c) = s.next_if(char::is_ascii_digit) {
            digits.push(c);
        }
        let digits = digits.trim_start_matches('0').to_owned();
        (digits.len(), digits)
    };
    loop {
        let order = match (a.peek(), b.peek()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                number(&mut a).cmp(&number(&mut b))
            }
            _ => {
                let low = |c: Option<char>| c.map(|c| c.to_lowercase().to_string());
                low(a.next()).cmp(&low(b.next()))
            }
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}

/// What is in `film`'s folder and is of its kind, as `kind` tells, in the order of their names.
pub fn beside(film: &Path, kind: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    let name = |p: &Path| {
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    let folder = film.parent().map(std::fs::read_dir);
    let there = folder.into_iter().flatten().flatten().flatten();
    let mut all: Vec<_> = there
        .map(|e| e.path())
        .filter(|p| !name(p).starts_with('.') && kind(p) && p.is_file())
        .collect();
    all.sort_by(|a, b| by_name(&name(a), &name(b)));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_goes_on_where_it_was_left() {
        let tmp = tempfile::tempdir().unwrap();
        let film = tmp.path().join("film.mkv");
        std::fs::write(&film, "x").unwrap();
        let h = History::open(tmp.path());
        assert_eq!(h.at(&film), None);
        h.note(&film, 5.0, 3600.0);
        assert_eq!(h.at(&film), None, "it was hardly begun");
        h.note(&film, 700.5, 3600.0);
        h.note(Path::new("/gone.mkv"), 900.0, 3600.0);
        h.note(Path::new("/song.mp3"), 100.0, 200.0);
        let h = History::open(tmp.path());
        assert_eq!(h.at(&film), Some(700.5));
        assert_eq!(h.at(Path::new("/song.mp3")), None);
        let left: Vec<_> = h.unfinished().into_iter().map(|s| s.path).collect();
        assert_eq!(left, std::slice::from_ref(&film), "only what is there");
        h.note(&film, 3500.0, 3600.0);
        assert_eq!(h.at(&film), None, "it was watched");
        h.forget(None);
        assert!(History::open(tmp.path()).lock().is_empty());
    }

    #[test]
    fn episodes_come_in_their_order() {
        let tmp = tempfile::tempdir().unwrap();
        for name in [
            "Show 10.mkv",
            "show 2.mkv",
            "Show 1.mkv",
            "Show 02b.mkv",
            "a.txt",
            ".x.mkv",
        ] {
            std::fs::write(tmp.path().join(name), "x").unwrap();
        }
        let all = beside(&tmp.path().join("Show 1.mkv"), |p| {
            p.extension() == Some("mkv".as_ref())
        });
        let names: Vec<_> = all
            .iter()
            .map(|p| p.file_name().unwrap().to_str().unwrap())
            .collect();
        assert_eq!(
            names,
            ["Show 1.mkv", "show 2.mkv", "Show 02b.mkv", "Show 10.mkv"]
        );
    }
}
