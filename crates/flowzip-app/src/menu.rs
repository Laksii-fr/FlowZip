//! FlowZip in the right-click menu of Windows' File Explorer, and what was clicked there. Each file
//! of a selection comes as a program start of its own, which the running FlowZip is handed.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// What was chosen for a file or folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Click {
    /// Its files beside it.
    Here,
    /// Its files in a folder of their own.
    Folder,
    /// A ZIP of it.
    Zip,
}

impl Click {
    const ALL: [(&str, Click); 3] = [
        ("--extract-here", Click::Here),
        ("--extract", Click::Folder),
        ("--zip", Click::Zip),
    ];

    /// What `args` ask for, and of what; None: they are only to be opened.
    pub fn of(args: &[String], cwd: &Path) -> Option<(Click, Vec<PathBuf>)> {
        let (flag, paths) = args.split_first()?;
        let click = Self::ALL.iter().find(|(f, _)| f == flag)?.1;
        Some((click, paths.iter().map(|p| cwd.join(p)).collect()))
    }
}

/// The clicks so far, until no more of the same selection can be expected.
#[derive(Default)]
pub struct Clicks {
    all: Vec<(Click, PathBuf)>,
    last: Option<Instant>,
}

impl Clicks {
    const QUIET: Duration = Duration::from_millis(600);

    pub fn add(&mut self, click: Click, paths: Vec<PathBuf>) {
        for path in paths.into_iter().filter(|p| p.exists()) {
            // The volumes of an archive are one archive.
            let path = match click {
                Click::Zip => path,
                _ => flowzip::unpack::first_volume(&path),
            };
            if !self.all.contains(&(click, path.clone())) {
                self.all.push((click, path));
            }
        }
        self.last = Some(Instant::now());
    }

    pub fn take(&mut self) -> Vec<(Click, PathBuf)> {
        match self.last {
            Some(at) if at.elapsed() >= Self::QUIET => {
                self.last = None;
                std::mem::take(&mut self.all)
            }
            _ => Vec::new(),
        }
    }
}

/// The entries: each one's key, its words, and what FlowZip is started with. windows/hooks.nsh and
/// windows/menu.wxs delete the same keys when FlowZip is uninstalled.
#[cfg(any(windows, test))]
const ENTRIES: [(&str, &str, &str); 4] = [
    (r"*\shell\FlowZip.1", "Open with FlowZip", ""),
    (
        r"*\shell\FlowZip.2",
        "Extract here with FlowZip",
        "--extract-here ",
    ),
    (
        r"*\shell\FlowZip.3",
        "Extract to a folder with FlowZip",
        "--extract ",
    ),
    (
        r"AllFilesystemObjects\shell\FlowZip.Zip",
        "Create ZIP with FlowZip",
        "--zip ",
    ),
];

/// Have the entries there, or not.
#[cfg(windows)]
pub fn show(on: bool) -> windows_registry::Result<()> {
    let program = std::env::current_exe()?;
    let program = program.display();
    // As Windows' search has it.
    let archives = flowzip::unpack::TYPES.map(|t| format!("System.FileName:\"*.{t}\""));
    let archives = archives.join(" OR ");
    for (key, words, flag) in ENTRIES {
        let key = format!(r"Software\Classes\{key}");
        if !on {
            if windows_registry::CURRENT_USER.open(&key).is_ok() {
                windows_registry::CURRENT_USER.remove_tree(&key)?;
            }
            continue;
        }
        let entry = windows_registry::CURRENT_USER.create(&key)?;
        entry.set_string("", words)?;
        entry.set_string("Icon", format!("{program},0"))?;
        // More than fifteen files at once, and never what a double click does.
        entry.set_string("MultiSelectModel", "Player")?;
        entry.set_string("NeverDefault", "")?;
        if key.contains('*') {
            entry.set_string("AppliesTo", &archives)?;
        }
        let command = format!("\"{program}\" {flag}\"%1\"");
        entry.create("command")?.set_string("", command)?;
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn show(_: bool) -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selection_is_one_and_so_are_the_volumes_of_an_archive() {
        let tmp = tempfile::tempdir().unwrap();
        for name in ["a.part1.rar", "a.part2.rar", "b c.zip"] {
            std::fs::write(tmp.path().join(name), "").unwrap();
        }
        let mut clicks = Clicks::default();
        let mut click = |flag: &str, name: &str| {
            let of = Click::of(&[flag.into(), name.into()], tmp.path());
            let (click, paths) = of.unwrap();
            clicks.add(click, paths);
        };
        for name in ["a.part2.rar", "a.part1.rar", "b c.zip", "gone.zip"] {
            click("--extract-here", name);
        }
        click("--zip", "b c.zip");
        assert!(clicks.take().is_empty());
        std::thread::sleep(Clicks::QUIET);
        let at = |name: &str| tmp.path().join(name);
        let all = vec![
            (Click::Here, at("a.part1.rar")),
            (Click::Here, at("b c.zip")),
            (Click::Zip, at("b c.zip")),
        ];
        assert_eq!(clicks.take(), all);
        assert!(clicks.take().is_empty());
        for args in [&["b c.zip".to_owned()][..], &[]] {
            assert_eq!(Click::of(args, tmp.path()), None);
        }
    }

    #[test]
    fn the_uninstallers_know_every_entry() {
        for (key, _, flag) in ENTRIES {
            let key = format!("\"Software\\Classes\\{key}\"");
            for list in [
                include_str!("../windows/hooks.nsh"),
                include_str!("../windows/menu.wxs"),
            ] {
                assert!(list.contains(&key), "{key}");
            }
            let known = Click::ALL.iter().any(|(f, _)| *f == flag.trim());
            assert!(known || flag.is_empty(), "{flag}");
        }
    }
}
