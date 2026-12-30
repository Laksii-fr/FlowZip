//! What takes up room in the folders for downloads and may not be needed any more, for the user to look
//! through; and a folder whose new archives are extracted by themselves.

use std::collections::{HashMap, HashSet};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use flowzip::unpack::{first_volume, is_archive, volumes};
use flowzip_extract::OnDisk;
use serde::Serialize;

use crate::manager::Manager;

/// Folders below the ones for downloads that are looked into, and files looked at, at most.
const DEEP: usize = 3;
const MOST: usize = 50_000;
/// An installer is old after so many days.
const OLD: u64 = 14;
/// Two files that are the same are worth a word from this size on.
const LARGE: u64 = 1 << 20;
const INSTALLERS: &[&str] = &["exe", "msi", "dmg", "pkg", "deb", "rpm", "appimage"];

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Found {
    pub path: PathBuf,
    pub size: u64,
    /// `installer`, `extracted` or `twice`.
    pub why: &'static str,
    /// What it is the same as, or where its files are.
    pub other: Option<PathBuf>,
}

/// A file, its size, and when it was changed.
type Seen = (PathBuf, u64, Option<SystemTime>);

/// Whether the files `a` and `b` have the same in them.
fn same(a: &Path, b: &Path) -> std::io::Result<bool> {
    let (mut a, mut b) = (std::fs::File::open(a)?, std::fs::File::open(b)?);
    let (mut x, mut y) = (vec![0; 1 << 20], vec![0; 1 << 20]);
    loop {
        let n = a.read(&mut x)?;
        if n == 0 {
            return Ok(b.read(&mut y)? == 0);
        }
        if b.read_exact(&mut y[..n]).is_err() || x[..n] != y[..n] {
            return Ok(false);
        }
    }
}

/// Look through `folders`. What is in `busy` is still being downloaded or shared; of the archives
/// extracted into `some`, not everything is out. Installers and files that are there twice are only
/// looked for in the folders themselves: deeper, they may belong to a program.
pub fn look(folders: &[PathBuf], busy: &HashSet<PathBuf>, some: &HashSet<PathBuf>) -> Vec<Found> {
    // A folder may be there under two names, through a link: its files aren't there twice.
    let real = |p: &PathBuf| std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
    let busy: HashSet<_> = busy.iter().map(real).collect();
    let some: HashSet<_> = some.iter().map(real).collect();
    let folders: Vec<_> = folders.iter().map(real).collect();
    let top = |p: &Path| p.parent().is_some_and(|d| folders.iter().any(|f| f == d));
    let mut files: Vec<Seen> = Vec::new();
    let mut todo: Vec<_> = folders.iter().map(|f| (f.clone(), 0)).collect();
    let mut been = HashSet::new();
    while let Some((dir, depth)) = todo.pop() {
        if !been.insert(dir.clone()) || files.len() > MOST {
            continue;
        }
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let (path, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
            let Ok(kind) = e.file_type() else { continue };
            // A Mac's programs are folders.
            if name.starts_with('.') || busy.contains(&path) || name.ends_with(".app") {
                continue;
            } else if kind.is_dir() && depth < DEEP {
                todo.push((path, depth + 1));
            } else if kind.is_file() && !name.contains(".fzp") {
                let meta = e.metadata().ok();
                files.push((
                    path,
                    meta.as_ref().map_or(0, |m| m.len()),
                    meta.and_then(|m| m.modified().ok()),
                ));
            }
        }
    }
    files.sort();
    let mut found = Vec::new();
    let mut told = HashSet::new();
    for (path, size, time) in &files {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let end = name
            .rsplit_once('.')
            .map(|(_, e)| e.to_lowercase())
            .unwrap_or_default();
        let age = time.and_then(|t| t.elapsed().ok()).unwrap_or_default();
        if is_archive(&name) && first_volume(path) == *path {
            // Its files are beside it, in a folder of its name.
            let folder = path.with_file_name(flowzip_extract::base_name(path));
            if !some.contains(&folder)
                && std::fs::read_dir(&folder).is_ok_and(|mut d| d.next().is_some())
            {
                for part in volumes(path) {
                    let size = std::fs::metadata(&part).map_or(0, |m| m.len());
                    told.insert(part.clone());
                    found.push(Found {
                        path: part,
                        size,
                        why: "extracted",
                        other: Some(folder.clone()),
                    });
                }
            }
        } else if top(path)
            && INSTALLERS.contains(&end.as_str())
            && age > Duration::from_secs(OLD * 86400)
        {
            told.insert(path.clone());
            found.push(Found {
                path: path.clone(),
                size: *size,
                why: "installer",
                other: None,
            });
        }
    }
    let mut sizes: HashMap<u64, Vec<&Seen>> = HashMap::new();
    for f in files
        .iter()
        .filter(|f| f.1 >= LARGE && top(&f.0) && !told.contains(&f.0))
    {
        sizes.entry(f.1).or_default().push(f);
    }
    for (size, mut all) in sizes.into_iter().filter(|(_, all)| all.len() > 1) {
        // The oldest is the one that stays.
        all.sort_by_key(|f| (f.2, f.0.clone()));
        let mut kept: Vec<&PathBuf> = Vec::new();
        for (path, ..) in all {
            match kept.iter().find(|k| same(k, path).unwrap_or(false)) {
                Some(first) => found.push(Found {
                    path: path.clone(),
                    size,
                    why: "twice",
                    other: Some((*first).clone()),
                }),
                None => kept.push(path),
            }
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.size));
    found
}

/// Extract the archives that come into the folder the settings name, once they are there whole.
pub async fn watch(manager: Arc<Manager>) {
    let mut folder = None;
    // How large each was when it was last looked at; those that were there before are done with.
    let mut seen: HashMap<PathBuf, Option<u64>> = HashMap::new();
    loop {
        tokio::time::sleep(Duration::from_secs(4)).await;
        let wanted = manager.settings().watch;
        let new = wanted != folder;
        folder = wanted;
        let Some(dir) = folder.clone() else {
            seen.clear();
            continue;
        };
        let there = std::fs::read_dir(&dir).into_iter().flatten().flatten();
        let there: Vec<_> = there
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .map(|e| e.path())
            .collect();
        if new {
            seen = there.into_iter().map(|p| (p, None)).collect();
            continue;
        }
        seen.retain(|p, _| there.contains(p));
        for path in there {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            if !is_archive(&name) || name.starts_with('.') || manager.is_its(&path) {
                continue;
            }
            let size = std::fs::metadata(&path).map_or(0, |m| m.len());
            match seen.get(&path) {
                Some(None) => continue,
                // It isn't growing any more.
                Some(Some(before)) if *before == size && size > 0 => {}
                _ => {
                    seen.insert(path, Some(size));
                    continue;
                }
            }
            let whole = matches!(flowzip_extract::on_disk(&path), Ok(OnDisk::Complete { .. }));
            if whole {
                seen.insert(path.clone(), None);
                if first_volume(&path) == path {
                    // One with a password waits for the user.
                    let _ = manager.extract(&path, false).await;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_isnt_needed_any_more_is_found() {
        let tmp =
            tempfile::tempdir_in(std::fs::canonicalize(std::env::temp_dir()).unwrap()).unwrap();
        let put = |name: &str, data: &[u8], days: u64| {
            let path = tmp.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, data).unwrap();
            let time = SystemTime::now() - Duration::from_secs(days * 86400);
            std::fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(time)
                .unwrap();
            path
        };
        let big = vec![7; 2 << 20];
        let mut other = big.clone();
        other[1 << 20] = 8;
        let old = put("setup.EXE", b"x", 30);
        put("new.dmg", b"x", 1);
        let first = put("film.mkv", &big, 9);
        let copy = put("Video/film (1).mkv", &big, 2);
        put("Video/other.mkv", &other, 2);
        let zip = put("photos.zip", b"zip", 1);
        put("photos/1.jpg", b"1", 1);
        put("alone.zip", b"zip", 1);
        let busy = put("busy.exe", b"x", 30);
        // A program's own, however old, and an archive only some of which is out.
        put("Tool/tool.exe", b"x", 900);
        put("Tool/a.bin", &big, 900);
        put("half.zip", b"zip", 1);
        let half = put("half/1.jpg", b"1", 1).parent().unwrap().to_owned();
        put("small.txt", b"same", 1);
        put("small2.txt", b"same", 1);
        let found = look(
            &[tmp.path().into(), tmp.path().join("Video")],
            &HashSet::from([busy]),
            &HashSet::from([half]),
        );
        // The same folder under another name.
        #[cfg(unix)]
        {
            let link = tmp.path().join("link");
            std::os::unix::fs::symlink(tmp.path().join("Video"), &link).unwrap();
            assert_eq!(
                look(
                    &[tmp.path().join("Video"), link],
                    &HashSet::new(),
                    &HashSet::new()
                ),
                []
            );
        }
        let find = |path: &Path| found.iter().find(|f| f.path == path).cloned();
        assert_eq!(found.len(), 3, "{found:#?}");
        assert_eq!(find(&old).unwrap().why, "installer");
        assert_eq!(find(&copy).unwrap().other, Some(first));
        assert_eq!(find(&zip).unwrap().other, Some(tmp.path().join("photos")));
    }
}
