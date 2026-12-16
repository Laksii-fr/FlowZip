//! Other programs: looked up, installed, updated and removed by the system's own package manager,
//! which knows where each maker publishes its installer and checks it: winget on Windows,
//! Homebrew on a Mac, Flatpak on Linux. FlowZip runs it, one program at a time, and only for what
//! is in `catalog.json`.

use std::collections::HashMap;
use std::io::{BufRead as _, BufReader, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use anyhow::{Context as _, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A program there is.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct App {
    pub id: String,
    pub category: String,
    pub name: String,
    /// Who makes it.
    pub by: String,
    pub about: String,
    /// Its maker's page.
    pub page: String,
    /// In `ui/logos`.
    pub logo: String,
    #[serde(default, skip_serializing)]
    winget: String,
    #[serde(default, skip_serializing)]
    brew: String,
    #[serde(default, skip_serializing)]
    flatpak: String,
}

pub fn catalog() -> Vec<App> {
    serde_json::from_str(include_str!("catalog.json")).expect("the catalogue is right")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Winget,
    Brew,
    Flatpak,
}

/// The package manager.
#[derive(Clone, Debug)]
pub struct Tool {
    pub kind: Kind,
    pub program: PathBuf,
}

/// What is known of a program here.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Facts {
    /// The package manager has it. If not, there is its maker's page.
    pub offered: bool,
    pub installed: bool,
    /// The version installed, where it is known.
    pub has: Option<String>,
    /// The newest one.
    pub version: Option<String>,
    pub update: bool,
    /// Installed some other way: it looks after itself.
    pub apart: bool,
    /// Where its installer comes from, its size, what it is for, and whether its checksum is
    /// published.
    pub url: Option<String>,
    pub size: Option<u64>,
    pub arch: Option<&'static str>,
    pub checked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Act {
    Install,
    Update,
    Uninstall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Waiting,
    Running,
    Done,
    Failed,
}

#[derive(Clone, Debug, Serialize)]
pub struct Task {
    pub id: String,
    pub act: Act,
    pub stage: Stage,
    /// What went wrong.
    pub why: Option<String>,
}

#[derive(Default)]
struct Inner {
    tool: Option<Tool>,
    facts: HashMap<String, Facts>,
    tasks: Vec<Task>,
    working: bool,
    looked: bool,
}

pub struct Hub {
    apps: Vec<App>,
    inner: Mutex<Inner>,
    /// Told when there is something else to show.
    changed: Box<dyn Fn() + Send + Sync>,
}

#[derive(Serialize)]
pub struct View {
    /// None: there is no package manager.
    tool: Option<Kind>,
    /// It was asked what is installed.
    looked: bool,
    apps: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    #[serde(flatten)]
    app: App,
    facts: Facts,
    task: Option<Task>,
}

impl Tool {
    /// The one this system has.
    pub fn find() -> Option<Tool> {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let on_path = |name: &str| {
            std::env::split_paths(&path)
                .map(|d| d.join(name))
                .find(|p| p.symlink_metadata().is_ok())
        };
        let (kind, program) = if cfg!(windows) {
            (Kind::Winget, on_path("winget.exe"))
        } else if cfg!(target_os = "macos") {
            // A program started from the Finder has a short PATH.
            let usual = ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"];
            let usual = usual.iter().map(PathBuf::from).find(|p| p.is_file());
            (Kind::Brew, usual.or_else(|| on_path("brew")))
        } else {
            (Kind::Flatpak, on_path("flatpak"))
        };
        program.map(|program| Tool { kind, program })
    }

    fn package<'a>(&self, app: &'a App) -> Option<&'a str> {
        let name = match self.kind {
            Kind::Winget => &app.winget,
            Kind::Brew => &app.brew,
            Kind::Flatpak => &app.flatpak,
        };
        (!name.is_empty()).then_some(name.as_str())
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(&self.program);
        c.args(args).stdin(Stdio::null());
        if self.kind == Kind::Brew {
            c.env("HOMEBREW_NO_ENV_HINTS", "1")
                .env("HOMEBREW_NO_ASK", "1")
                .env("NONINTERACTIVE", "1");
            // Its helpers are beside it, and the system's.
            let dir = self.program.parent().unwrap_or(Path::new("/"));
            let path = format!("{}:/usr/bin:/bin:/usr/sbin:/sbin", dir.display());
            c.env("PATH", path);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            const NO_WINDOW: u32 = 0x0800_0000;
            c.creation_flags(NO_WINDOW);
        }
        c
    }

    /// What it says when asked with `args`, and whether it went well.
    fn ask(&self, args: &[&str]) -> anyhow::Result<(bool, String, String)> {
        let out = self.command(args).output().context("it can't be started")?;
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        Ok((out.status.success(), text(&out.stdout), text(&out.stderr)))
    }

    /// What there is of `apps`, by ID.
    fn look(&self, apps: &[App]) -> anyhow::Result<HashMap<String, Facts>> {
        let mine: Vec<(&App, &str)> = apps
            .iter()
            .filter_map(|a| Some((a, self.package(a)?)))
            .collect();
        match self.kind {
            Kind::Winget => self.look_winget(&mine),
            Kind::Brew => self.look_brew(&mine),
            Kind::Flatpak => self.look_flatpak(&mine),
        }
    }

    fn look_winget(&self, apps: &[(&App, &str)]) -> anyhow::Result<HashMap<String, Facts>> {
        // Its lists are for people, in their language: what is installed is asked for as a file.
        let file = std::env::temp_dir().join(format!("flowzip-apps-{}.json", std::process::id()));
        let name = file.to_string_lossy();
        let mut args = vec!["export", "--output", &name, "--include-versions"];
        args.extend(["--source", "winget"]);
        args.extend(QUIET);
        self.ask(&args)?;
        let installed = std::fs::read(&file);
        let _ = std::fs::remove_file(&file);
        let installed = exported(&installed.context("winget didn't say what is installed")?)?;
        let mut args = vec!["upgrade", "--include-unknown", "--source", "winget"];
        args.extend(QUIET);
        let (_, updates, _) = self.ask(&args)?;
        Ok(apps
            .iter()
            .map(|(app, package)| {
                let has = installed.get(&package.to_lowercase());
                let newer = update_in(&updates, package);
                let facts = Facts {
                    offered: true,
                    installed: has.is_some(),
                    has: has.cloned().flatten(),
                    update: has.is_some() && newer.is_some(),
                    version: newer,
                    ..Facts::default()
                };
                (app.id.clone(), facts)
            })
            .collect())
    }

    fn look_brew(&self, apps: &[(&App, &str)]) -> anyhow::Result<HashMap<String, Facts>> {
        let mut names: Vec<&str> = apps.iter().map(|a| a.1).collect();
        let said = loop {
            let mut args = vec!["info", "--json=v2", "--cask"];
            args.extend(&names);
            let (well, out, err) = self.ask(&args)?;
            if well {
                break out;
            }
            // One that Homebrew no longer has keeps it from saying anything of the others.
            let before = names.len();
            names.retain(|n| !err.contains(&format!("'{n}'")));
            if names.len() == before || names.is_empty() {
                bail!("{}", complaint(&err, &out));
            }
        };
        let said: Value = serde_json::from_str(&said).context("Homebrew's answer isn't clear")?;
        let casks = said["casks"].as_array().cloned().unwrap_or_default();
        Ok(apps
            .iter()
            .filter_map(|(app, package)| {
                let cask = casks.iter().find(|c| c["token"] == *package)?;
                Some((app.id.clone(), cask_facts(cask)))
            })
            .collect())
    }

    fn look_flatpak(&self, apps: &[(&App, &str)]) -> anyhow::Result<HashMap<String, Facts>> {
        let columns = "--columns=application,version";
        let (_, installed, _) = self.ask(&["list", "--app", columns])?;
        let (_, updates, _) = self.ask(&["remote-ls", "--updates", "--app", columns])?;
        let find = |list: &str, package: &str| {
            let mut lines = list.lines().map(|l| l.split('\t'));
            lines.find_map(|mut l| {
                (l.next()?.trim() == package).then(|| l.next().unwrap_or_default().to_owned())
            })
        };
        let some = |v: String| (!v.is_empty()).then_some(v);
        Ok(apps
            .iter()
            .map(|(app, package)| {
                let (has, newer) = (find(&installed, package), find(&updates, package));
                let facts = Facts {
                    offered: true,
                    installed: has.is_some(),
                    update: has.is_some() && newer.is_some(),
                    has: has.and_then(some),
                    version: newer.and_then(some),
                    // Flatpak checks all it downloads.
                    checked: true,
                    ..Facts::default()
                };
                (app.id.clone(), facts)
            })
            .collect())
    }

    /// What winget says of one package only when asked for it.
    fn show(&self, package: &str) -> Option<Shown> {
        let mut args = vec!["show", "--id", package, "--exact", "--source", "winget"];
        args.extend(QUIET);
        let (well, out, _) = self.ask(&args).ok()?;
        well.then(|| shown(&out, package))
    }

    fn act(&self, act: Act, package: &str) -> anyhow::Result<()> {
        let args = self.args(act, package);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if self.kind == Kind::Flatpak && act == Act::Install {
            // Not every Linux comes with it.
            const REPO: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";
            let add = ["remote-add", "--user", "--if-not-exists", "flathub", REPO];
            self.ask(&add)?;
        }
        let mut child = self
            .command(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("it can't be started")?;
        let err = child.stderr.take();
        let err = std::thread::spawn(move || {
            let mut all = Vec::new();
            let _ = err.map(|mut e| e.read_to_end(&mut all));
            String::from_utf8_lossy(&all).into_owned()
        });
        let mut said = String::new();
        if let Some(out) = child.stdout.take() {
            for line in BufReader::new(out).split(b'\n').map_while(Result::ok) {
                said.push_str(&String::from_utf8_lossy(&line));
                said.push('\n');
            }
        }
        let status = child.wait()?;
        let err = err.join().unwrap_or_default();
        if status.success() || self.kind == Kind::Winget && already(status.code()) {
            return Ok(());
        }
        if let Some(why) = status
            .code()
            .filter(|_| self.kind == Kind::Winget)
            .and_then(winget_says)
        {
            bail!("{why}");
        }
        bail!("{}", complaint(&err, &said))
    }

    fn args(&self, act: Act, package: &str) -> Vec<String> {
        let words: Vec<&str> = match (self.kind, act) {
            (Kind::Winget, act) => {
                let what = match act {
                    Act::Install => "install",
                    Act::Update => "upgrade",
                    Act::Uninstall => "uninstall",
                };
                let mut args = vec![what, "--id", package, "--exact", "--source", "winget"];
                args.push("--silent");
                if act != Act::Uninstall {
                    args.push("--accept-package-agreements");
                }
                args.extend(QUIET);
                args
            }
            (Kind::Brew, Act::Install) => vec!["install", "--cask", package],
            // Greedy: also those that could update themselves, as this one was asked for.
            (Kind::Brew, Act::Update) => vec!["upgrade", "--cask", "--greedy", package],
            (Kind::Brew, Act::Uninstall) => vec!["uninstall", "--cask", package],
            (Kind::Flatpak, Act::Install) => {
                vec!["install", "--user", "--noninteractive", "flathub", package]
            }
            (Kind::Flatpak, Act::Update) => vec!["update", "--noninteractive", package],
            (Kind::Flatpak, Act::Uninstall) => vec!["uninstall", "--noninteractive", package],
        };
        words.into_iter().map(str::to_owned).collect()
    }
}

/// How long what was installed or removed may take to show.
const SETTLES: Duration = Duration::from_secs(30);

/// winget never asks, and takes its source's terms as read.
const QUIET: [&str; 2] = ["--accept-source-agreements", "--disable-interactivity"];

/// What a `winget export` file says is installed: versions by package, its name in lower case.
fn exported(file: &[u8]) -> anyhow::Result<HashMap<String, Option<String>>> {
    let file = file.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(file);
    let said: Value = serde_json::from_slice(file)?;
    let sources = said["Sources"].as_array().into_iter().flatten();
    let packages = sources.flat_map(|s| s["Packages"].as_array().into_iter().flatten());
    Ok(packages
        .filter_map(|p| {
            let id = p["PackageIdentifier"].as_str()?.to_lowercase();
            Some((id, p["Version"].as_str().map(Into::into)))
        })
        .collect())
}

/// The version `package` can be updated to, from winget's table: name, ID, version, available,
/// source. Its headings are in the user's language and long IDs are cut short.
fn update_in(table: &str, package: &str) -> Option<String> {
    let is = |word: &str| match word.strip_suffix('…') {
        Some(start) => start.len() >= 8 && package.starts_with(start),
        None => word.eq_ignore_ascii_case(package),
    };
    table.lines().find_map(|line| {
        let mut words = line.split_whitespace().skip_while(|w| !is(w)).skip(1);
        // An unknown version is said as "< 1.2".
        let has = words.next()?;
        if matches!(has, "<" | ">") {
            words.next()?;
        }
        let new = words.next()?;
        new.starts_with(|c: char| c.is_ascii_digit() || c == 'v')
            .then(|| new.to_owned())
    })
}

#[derive(Debug, Default, PartialEq)]
struct Shown {
    version: Option<String>,
    url: Option<String>,
    checked: bool,
}

/// `winget show`, whose words are in the user's language: the version is the first line after the
/// name's, and the installer's address and checksum are further in than the rest.
fn shown(out: &str, package: &str) -> Shown {
    let named = format!("[{package}]").to_lowercase();
    let mut lines = out
        .lines()
        .skip_while(|l| !l.to_lowercase().contains(&named))
        .skip(1);
    let value = |l: &str| Some(l.split_once([':', '：'])?.1.trim().to_owned());
    let version = lines.next().and_then(value).filter(|v| !v.is_empty());
    let inner: Vec<String> = lines
        .filter(|l| l.starts_with("  "))
        .filter_map(value)
        .collect();
    let hash = |v: &String| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit());
    let checked = inner.iter().position(hash);
    // Before the checksum: the notes may have links too.
    let until = checked.unwrap_or(inner.len());
    let url = inner[..until].iter().rev().find(|v| v.starts_with("http"));
    Shown {
        version,
        url: url.cloned(),
        checked: checked.is_some(),
    }
}

fn cask_facts(cask: &Value) -> Facts {
    let text = |v: &Value| v.as_str().map(str::to_owned);
    let artifacts = || cask["artifacts"].as_array().into_iter().flatten();
    // Apple's installer asks for an administrator's password, which isn't FlowZip's to ask for.
    let by_hand = artifacts().any(|a| a.get("pkg").is_some() || a.get("installer").is_some());
    let gone = cask["deprecated"] == true || cask["disabled"] == true;
    let has = text(&cask["installed"]);
    let there = || {
        let mut at = artifacts().filter(|a| a.get("app").is_some());
        at.any(|a| a["target"].as_str().is_some_and(|t| Path::new(t).exists()))
    };
    let apart = has.is_none() && there();
    let version = text(&cask["version"]).map(|v| v.split(',').next().unwrap_or(&v).to_owned());
    let url = text(&cask["url"]);
    Facts {
        offered: !by_hand && !gone || has.is_some(),
        installed: has.is_some() || apart,
        update: has.is_some() && has != text(&cask["version"]),
        has: has.map(|v| v.split(',').next().unwrap_or(&v).to_owned()),
        apart,
        version,
        arch: url.as_deref().and_then(arch_of),
        url,
        size: None,
        checked: cask["sha256"].as_str().is_some_and(|s| s.len() == 64),
    }
}

/// What an installer is for, as its address says; None: it doesn't.
fn arch_of(url: &str) -> Option<&'static str> {
    let url = url.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| url.contains(w));
    match () {
        () if has(&["universal"]) => Some("Universal"),
        () if has(&["arm64", "aarch64", "apple-silicon"]) => Some("ARM64"),
        () if has(&[
            "x64", "x86_64", "x86-64", "amd64", "win64", "64bit", "64-bit",
        ]) =>
        {
            Some("x64")
        }
        () => None,
    }
}

/// winget's ways of saying that there was nothing to do.
fn already(code: Option<i32>) -> bool {
    // No update to install; installed already.
    matches!(
        code.map(|c| c as u32),
        Some(0x8A15_002B | 0x8A15_0061 | 0x8A15_010D)
    )
}

/// Its errors that happen to people, in words.
fn winget_says(code: i32) -> Option<&'static str> {
    Some(match code as u32 {
        0x8A15_0011 => {
            "The installer isn't the one its maker published, so it wasn't run. Try again later"
        }
        0x8A15_0014 => "winget no longer has it. Get it from its own page",
        0x8A15_0010 => "There is no installer for this kind of computer",
        0x8A15_0101 | 0x8A15_0103 => "It is running. Close it and try again",
        0x8A15_0102 => "Another installation is going on. Try again when it is done",
        0x8A15_0105 => "There isn't enough disk space",
        0x8A15_0107 => "There is no internet connection",
        0x8A15_0109 | 0x8A15_010A => "Restart the computer to finish, or to try again",
        0x8A15_010C | 0x8007_04C7 | 1223 => "It was cancelled",
        _ => return None,
    })
}

/// What a program that failed says was wrong: its error, or the last thing it said.
fn complaint(err: &str, out: &str) -> String {
    let line = |text: &str| {
        let lines: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|l| l.chars().any(char::is_alphabetic))
            .collect();
        let error = lines.iter().find_map(|l| l.strip_prefix("Error: "));
        error.or(lines.last().copied()).map(str::to_owned)
    };
    let said = line(err).or_else(|| line(out));
    said.unwrap_or_else(|| "It failed without saying why".into())
}

impl Hub {
    pub fn new(changed: impl Fn() + Send + Sync + 'static) -> Hub {
        Hub::with(Tool::find(), changed)
    }

    fn with(tool: Option<Tool>, changed: impl Fn() + Send + Sync + 'static) -> Hub {
        Hub {
            apps: catalog(),
            inner: Mutex::new(Inner {
                tool,
                ..Inner::default()
            }),
            changed: Box::new(changed),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn view(&self) -> View {
        let inner = self.lock();
        View {
            tool: inner.tool.as_ref().map(|t| t.kind),
            looked: inner.looked || inner.tool.is_none(),
            apps: self
                .apps
                .iter()
                .map(|app| Row {
                    facts: inner.facts.get(&app.id).cloned().unwrap_or_default(),
                    task: inner.tasks.iter().find(|t| t.id == app.id).cloned(),
                    app: app.clone(),
                })
                .collect(),
        }
    }

    pub fn page(&self, id: &str) -> Option<&str> {
        let app = self.apps.iter().find(|a| a.id == id)?;
        Some(&app.page)
    }

    /// Ask the package manager what is installed and what is new. Takes seconds.
    pub fn look(&self) -> anyhow::Result<()> {
        let tool = self.lock().tool.clone().or_else(Tool::find);
        let Some(tool) = tool else { return Ok(()) };
        let mut facts = tool.look(&self.apps)?;
        let mut inner = self.lock();
        for (id, new) in &mut facts {
            // What was found out one by one stays known.
            if let Some(old) = inner.facts.get(id).cloned() {
                let same = new.version.is_none() || new.version == old.version;
                if same && old.url.is_some() {
                    new.version = old.version;
                    new.size = old.size;
                    new.arch = old.arch;
                    new.checked = old.checked;
                    new.url = old.url;
                }
            }
        }
        (inner.facts, inner.tool, inner.looked) = (facts, Some(tool), true);
        drop(inner);
        (self.changed)();
        Ok(())
    }

    /// Where the installer of `id` is, asked for where that isn't known yet.
    pub fn source(&self, id: &str) -> Option<String> {
        let (tool, known) = {
            let inner = self.lock();
            (inner.tool.clone()?, inner.facts.get(id).cloned()?)
        };
        if known.url.is_some() || tool.kind != Kind::Winget {
            return known.url;
        }
        let app = self.apps.iter().find(|a| a.id == id)?;
        let shown = tool.show(tool.package(app)?)?;
        let mut inner = self.lock();
        let facts = inner.facts.get_mut(id)?;
        facts.version = facts.version.take().or(shown.version);
        facts.arch = shown.url.as_deref().and_then(arch_of);
        facts.checked = shown.checked;
        facts.url = shown.url.clone();
        drop(inner);
        (self.changed)();
        shown.url
    }

    pub fn set_size(&self, id: &str, size: u64) {
        if let Some(facts) = self.lock().facts.get_mut(id) {
            facts.size = Some(size);
        }
        (self.changed)();
    }

    /// Have `act` done to each of `ids`, one after another: installers get in each other's way.
    pub fn run(self: &Arc<Self>, act: Act, ids: &[String]) {
        let mut inner = self.lock();
        for id in ids {
            let Some(facts) = inner.facts.get(id) else {
                continue;
            };
            let sense = match act {
                Act::Install => facts.offered && !facts.installed,
                Act::Update => facts.update,
                Act::Uninstall => facts.installed && !facts.apart,
            };
            let busy = |t: &Task| t.id == *id && matches!(t.stage, Stage::Waiting | Stage::Running);
            if !sense || inner.tasks.iter().any(busy) {
                continue;
            }
            inner.tasks.retain(|t| t.id != *id);
            inner.tasks.push(Task {
                id: id.clone(),
                act,
                stage: Stage::Waiting,
                why: None,
            });
        }
        if !inner.working && inner.tasks.iter().any(|t| t.stage == Stage::Waiting) {
            inner.working = true;
            let hub = self.clone();
            std::thread::spawn(move || hub.work());
        }
        drop(inner);
        (self.changed)();
    }

    /// Those that wait are left; one that is being installed is seen through.
    pub fn stop(&self) {
        self.lock().tasks.retain(|t| t.stage != Stage::Waiting);
        (self.changed)();
    }

    /// Whether the package manager says what `task` should have come to.
    fn shows(&self, task: &Task) -> bool {
        let inner = self.lock();
        let facts = inner.facts.get(&task.id);
        facts.is_none_or(|f| match task.act {
            Act::Install => f.installed,
            Act::Update => !f.update,
            Act::Uninstall => !f.installed,
        })
    }

    fn work(&self) {
        loop {
            let next = {
                let mut inner = self.lock();
                let tool = inner.tool.clone();
                let next = inner.tasks.iter_mut().find(|t| t.stage == Stage::Waiting);
                match (tool, next) {
                    (Some(tool), Some(task)) => {
                        task.stage = Stage::Running;
                        (tool, task.clone())
                    }
                    _ => {
                        inner.working = false;
                        return;
                    }
                }
            };
            (self.changed)();
            let (tool, task) = next;
            let app = self.apps.iter().find(|a| a.id == task.id);
            let package = app.and_then(|a| tool.package(a)).unwrap_or_default();
            let out = tool.act(task.act, package);
            // Even after a failure: some of it may be done.
            let _ = self.look();
            // Some of Windows' uninstallers say they are done and go on by themselves.
            let until = Instant::now() + SETTLES;
            while out.is_ok() && !self.shows(&task) && Instant::now() < until {
                std::thread::sleep(Duration::from_secs(1));
                let _ = self.look();
            }
            let mut inner = self.lock();
            if let Some(t) = inner.tasks.iter_mut().find(|t| t.id == task.id) {
                t.stage = match out {
                    Ok(()) => Stage::Done,
                    Err(_) => Stage::Failed,
                };
                t.why = out.err().map(|e| format!("{e:#}"));
            }
            drop(inner);
            (self.changed)();
        }
    }
}

#[cfg(test)]
mod tests;
