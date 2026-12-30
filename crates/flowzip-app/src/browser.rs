//! Downloads handed over by a browser's extension (`extension/`). The browser starts this program
//! as its "native messaging host" for each message ([`serve`]); Safari passes it on from the app's
//! own extension (`extension/safari`). Either leaves it as a file in a folder of the user's alone
//! ([`Inbox`]), where the running app finds it and leaves its answer: no port is open that a web
//! page could knock at. Without an answer the request is taken back, and the browser goes on with
//! the download itself.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[cfg(windows)]
use crate::filetypes::{ARCHIVE_ICON, FILE_TYPES, MUSIC_ICON, TORRENT_ICON, VIDEO_ICON};

/// What browsers know this program by.
const HOST: &str = "io.github.laksii_fr.flowzip";
/// The app's own identifier (tauri.conf.json), which its data folder is named after.
const APP: &str = "io.github.laksii-fr.flowzip";
/// The extension's IDs: loaded unpacked (extension/unpacked-key.txt), and the ones the Chrome,
/// Edge and Opera stores give it, to be added once it is there.
const CHROMIUM_IDS: &[&str] = &["gaceemliilpmdiblpidpbjmihhfladgk"];
const FIREFOX_ID: &str = "flowzip@laksii-fr.github.io";
/// The longest message a browser may send.
const LONGEST: u32 = 1 << 20;
/// How long the app may take to look at a download before the browser keeps it.
const PATIENCE: Duration = Duration::from_secs(25);
/// How long until the app is taken not to be running, and started, though it says it is.
const ASLEEP: Duration = Duration::from_millis(1500);
/// The file the running app touches now and again ([`Inbox::beat`]), beside the inbox.
const AWAKE: &str = "awake";
/// How often it does, and how old the file may be while the app still runs.
pub const BEAT: Duration = Duration::from_millis(1000);
const FRESH: Duration = Duration::from_millis(3500);

/// A download as the browser has it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Ask {
    pub url: String,
    /// Where its redirects ended.
    pub final_url: Option<String>,
    pub referrer: Option<String>,
    /// A `Cookie` header's value.
    pub cookies: Option<String>,
    pub agent: Option<String>,
    pub size: Option<u64>,
}

/// What the extension asks of the running app.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Request {
    /// Take a download over.
    Download(Ask),
    /// Show an address in the window, to choose how it is to be had: a page's video, a magnet
    /// link.
    Show(String),
    /// Download all of these.
    Links(Vec<String>),
    /// Say what there is.
    List,
    Pause(u64),
    Resume(u64),
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Message {
    hello: bool,
    /// Which browser says it.
    browser: Option<String>,
    open: bool,
    download: Option<Ask>,
    show: Option<String>,
    links: Option<Vec<String>>,
    list: bool,
    pause: Option<u64>,
    resume: Option<u64>,
}

/// How many links are taken at once.
const MOST_LINKS: usize = 500;

/// Whether `url` is one a page may have FlowZip look at: never a file of this computer's.
fn fine(url: &str) -> bool {
    let url = url.trim_start().to_ascii_lowercase();
    ["http://", "https://", "magnet:?"]
        .iter()
        .any(|s| url.starts_with(s))
}

impl Request {
    /// As it may be done, or not at all: it comes from a page, in the end.
    fn checked(self) -> Option<Request> {
        match self {
            Request::Show(url) => fine(&url).then_some(Request::Show(url)),
            Request::Links(mut links) => {
                links.retain(|l| fine(l));
                links.truncate(MOST_LINKS);
                Some(Request::Links(links))
            }
            other => Some(other),
        }
    }
}

impl Message {
    fn request(self) -> Option<Request> {
        if let Some(ask) = self.download {
            return Some(Request::Download(ask));
        }
        if let Some(request) = self.show.map(Request::Show) {
            return request.checked();
        }
        if let Some(request) = self.links.map(Request::Links) {
            return request.checked();
        }
        let pause = self.pause.map(Request::Pause);
        let resume = self.resume.map(Request::Resume);
        pause.or(resume).or(self.list.then_some(Request::List))
    }
}

/// The folder requests are left in.
#[derive(Clone)]
pub struct Inbox(PathBuf);

impl Inbox {
    pub fn new(data: &Path) -> io::Result<Inbox> {
        let dir = data.join("inbox");
        std::fs::create_dir_all(&dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
        }
        Ok(Inbox(dir))
    }

    /// Leave `what` as the file `name`, whole at once, for this user's eyes only (it can hold
    /// cookies).
    fn leave(&self, name: &str, what: &impl Serialize) -> io::Result<PathBuf> {
        let (path, part) = (self.0.join(name), self.0.join(format!("{name}.part")));
        let mut new = std::fs::File::options();
        new.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut new, 0o600);
        new.open(&part)?.write_all(&serde_json::to_vec(what)?)?;
        std::fs::rename(&part, &path)?;
        Ok(path)
    }

    /// The requests there, each with the name its answer goes by.
    pub fn take(&self) -> Vec<(String, Request)> {
        let Ok(dir) = std::fs::read_dir(&self.0) else {
            return Vec::new();
        };
        let mut asks = Vec::new();
        for path in dir.flatten().map(|e| e.path()) {
            let old = std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .is_ok_and(|t| {
                    SystemTime::now()
                        .duration_since(t)
                        .is_ok_and(|d| d > PATIENCE * 2)
                });
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let Some(id) = name.strip_suffix(".ask").map(str::to_owned) else {
                if old {
                    let _ = std::fs::remove_file(&path);
                }
                continue;
            };
            let ask = std::fs::read(&path)
                .ok()
                .and_then(|b| serde_json::from_slice::<Request>(&b).ok())
                .and_then(Request::checked);
            // Whoever removes it has it: the browser's side takes back what isn't answered.
            if std::fs::remove_file(&path).is_ok()
                && !old
                && let Some(ask) = ask
            {
                asks.push((id, ask));
            }
        }
        asks
    }

    fn awake_file(&self) -> PathBuf {
        self.0.with_file_name(AWAKE)
    }

    /// Say that the app runs and takes requests: done every [`BEAT`] while it does.
    pub fn beat(&self) {
        let _ = std::fs::write(self.awake_file(), std::process::id().to_string());
    }

    /// Say that it no longer does.
    pub fn asleep(&self) {
        let _ = std::fs::remove_file(self.awake_file());
    }

    /// Whether the app has said lately that it runs.
    fn awake(&self) -> bool {
        let at = std::fs::metadata(self.awake_file()).and_then(|m| m.modified());
        at.is_ok_and(|at| {
            SystemTime::now()
                .duration_since(at)
                .is_ok_and(|d| d < FRESH)
        })
    }

    pub fn answer(&self, id: &str, answer: &Value) {
        if let Err(e) = self.leave(&format!("{id}.answer"), answer) {
            eprintln!("No answer to the browser: {e}");
        }
    }

    /// Hand `ask` to the app and wait for its answer. The app is started with `start` when it
    /// doesn't take it; without one, it is taken not to be running.
    fn hand_over(&self, ask: &Request, start: Option<impl FnOnce()>) -> io::Result<Value> {
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        let id = format!(
            "{}-{}",
            std::process::id(),
            now.unwrap_or_default().as_nanos()
        );
        let request = self.leave(&format!("{id}.ask"), ask)?;
        let answer = self.0.join(format!("{id}.answer"));
        let (began, mut start) = (Instant::now(), start);
        let wakes = start.is_some();
        // Not running: started now, not after waiting to see whether it is.
        if !self.awake() {
            if !wakes && std::fs::remove_file(&request).is_ok() {
                return Ok(json!({ "ok": false, "why": "asleep" }));
            }
            start.take().into_iter().for_each(|start| start());
        }
        loop {
            if let Ok(bytes) = std::fs::read(&answer) {
                let _ = std::fs::remove_file(&answer);
                return Ok(serde_json::from_slice(&bytes)?);
            }
            if began.elapsed() > ASLEEP && request.exists() {
                if !wakes && std::fs::remove_file(&request).is_ok() {
                    return Ok(json!({ "ok": false, "why": "asleep" }));
                }
                start.take().into_iter().for_each(|start| start());
            }
            if began.elapsed() > PATIENCE {
                // Taken back: were it taken just now, its answer is too late all the same.
                let _ = std::fs::remove_file(&request);
                return Ok(json!({ "ok": false, "why": "FlowZip didn't answer" }));
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    }
}

/// Where the app keeps its data, as Tauri has it.
fn data_dir() -> Option<PathBuf> {
    let var = |name| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if let Some(dir) = var("FLOWZIP_DATA") {
        return Some(dir);
    }
    let base = if cfg!(windows) {
        var("APPDATA")?
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support")
    } else {
        var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))?
    };
    Some(base.join(APP))
}

// ---- The browser's side

/// Whether a browser started this program for its extension, and not a person.
pub fn called(args: &[String]) -> bool {
    // Chromium gives the extension's address first, Firefox its manifest and the extension's ID.
    let chromium = |a: &String| a.starts_with("chrome-extension://");
    args.get(1).is_some_and(chromium) || args.get(2).is_some_and(|a| a == FIREFOX_ID)
}

/// Answer the browser's messages until it has no more.
pub fn serve() -> io::Result<()> {
    let (mut from, mut to) = (io::stdin().lock(), io::stdout().lock());
    loop {
        let mut length = [0; 4];
        if from.read_exact(&mut length).is_err() {
            return Ok(());
        }
        let length = u32::from_ne_bytes(length);
        if length > LONGEST {
            return Err(io::Error::other("a message too long"));
        }
        let mut message = vec![0; length as usize];
        from.read_exact(&mut message)?;
        let answer = match serde_json::from_slice(&message) {
            Ok(m) => reply(m),
            Err(e) => json!({ "ok": false, "why": e.to_string() }),
        };
        let answer = serde_json::to_vec(&answer)?;
        to.write_all(&(answer.len() as u32).to_ne_bytes())?;
        to.write_all(&answer)?;
        to.flush()?;
    }
}

fn reply(m: Message) -> Value {
    let (open, hello) = (m.open, m.hello);
    if let (Some(browser), Some(data)) = (&m.browser, data_dir()) {
        crate::extension::saw(&data, browser);
    }
    if let Some(request) = m.request() {
        let wakes = !matches!(
            request,
            Request::List | Request::Pause(_) | Request::Resume(_)
        );
        let inbox = data_dir().ok_or(io::ErrorKind::NotFound.into());
        return inbox
            .and_then(|data| Inbox::new(&data))
            .and_then(|inbox| inbox.hand_over(&request, wakes.then_some(|| start_app(true))))
            .unwrap_or_else(|e| json!({ "ok": false, "why": e.to_string() }));
    }
    if open {
        start_app(false);
    }
    json!({ "ok": open || hello, "version": env!("CARGO_PKG_VERSION") })
}

/// This program as it is started again: an AppImage runs from a folder that goes away.
fn program() -> Option<PathBuf> {
    let image = std::env::var_os("APPIMAGE").map(PathBuf::from);
    image.or_else(|| std::env::current_exe().ok())
}

/// Start the app, which comes to the front where it runs already; or `quietly`, for what has a
/// small window of its own.
fn start_app(quietly: bool) {
    use std::process::{Command, Stdio};
    let Some(program) = program() else { return };
    let bundle = program
        .ancestors()
        .find(|p| p.extension().is_some_and(|e| e == "app"));
    let mut command = match bundle {
        Some(app) => {
            let mut open = Command::new("/usr/bin/open");
            // Quietly: not in front of the browser, either.
            open.args(quietly.then_some("-g")).arg(app);
            if quietly {
                open.args(["--args", crate::small::QUIETLY]);
            }
            open
        }
        None => {
            let mut app = Command::new(&program);
            app.args(quietly.then_some(crate::small::QUIETLY));
            app
        }
    };
    // Nothing of the browser's: not its pipes, and on Windows not the job it ends its hosts with.
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const DETACHED: u32 = 0x8;
        const OUT_OF_THE_JOB: u32 = 0x0100_0000;
        command.creation_flags(DETACHED | OUT_OF_THE_JOB);
        if command.spawn().is_ok() {
            return;
        }
        command.creation_flags(DETACHED);
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    if let Err(e) = command.spawn() {
        eprintln!("{}: {e}", program.display());
    }
}

// ---- Making this program known to the browsers

/// Whose form of manifest a browser reads.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Family {
    Chromium,
    Firefox,
}

fn manifest(family: Family, program: &Path) -> Value {
    let mut m = json!({
        "name": HOST,
        "description": "Hands downloads to FlowZip",
        "path": program,
        "type": "stdio",
    });
    match family {
        Family::Chromium => {
            let origins = CHROMIUM_IDS
                .iter()
                .map(|id| format!("chrome-extension://{id}/"));
            m["allowed_origins"] = origins.collect();
        }
        Family::Firefox => m["allowed_extensions"] = json!([FIREFOX_ID]),
    }
    m
}

/// Where the browsers below `home` look for manifests, those that are there: each one's folder
/// and where in it.
#[cfg(not(windows))]
fn places(home: &Path) -> Vec<(PathBuf, Family)> {
    let (base, chromium, firefox): (_, &[&str], &[(&str, &str)]) = if cfg!(target_os = "macos") {
        (
            home.join("Library/Application Support"),
            &[
                "Google/Chrome",
                "Google/Chrome Beta",
                "Google/Chrome Dev",
                "Google/Chrome Canary",
                "Chromium",
                "Microsoft Edge",
                "Microsoft Edge Beta",
                "BraveSoftware/Brave-Browser",
                "Vivaldi",
                "com.operasoftware.Opera",
                "com.operasoftware.OperaGX",
                "Arc/User Data",
                "Dia/User Data",
                "Yandex/YandexBrowser",
            ],
            &[
                ("Firefox", "Mozilla/NativeMessagingHosts"),
                ("zen", "Mozilla/NativeMessagingHosts"),
                ("Waterfox", "Mozilla/NativeMessagingHosts"),
                ("LibreWolf", "LibreWolf/NativeMessagingHosts"),
            ],
        )
    } else {
        (
            home.to_owned(),
            &[
                ".config/google-chrome",
                ".config/google-chrome-beta",
                ".config/google-chrome-unstable",
                ".config/chromium",
                ".config/microsoft-edge",
                ".config/BraveSoftware/Brave-Browser",
                ".config/vivaldi",
                ".config/opera",
                ".config/yandex-browser",
            ],
            &[
                (".mozilla", ".mozilla/native-messaging-hosts"),
                (".config/mozilla", ".mozilla/native-messaging-hosts"),
                (".zen", ".mozilla/native-messaging-hosts"),
                (".waterfox", ".mozilla/native-messaging-hosts"),
                (".librewolf", ".librewolf/native-messaging-hosts"),
            ],
        )
    };
    let there = |dir: &&str| base.join(dir).is_dir();
    let chromium = chromium.iter().copied().filter(there);
    let chromium = chromium.map(|d| (base.join(d).join("NativeMessagingHosts"), Family::Chromium));
    let firefox = firefox.iter().filter(|(dir, _)| there(dir));
    let firefox = firefox.map(|(_, hosts)| (base.join(hosts), Family::Firefox));
    chromium.chain(firefox).collect()
}

/// Write `manifest` as `file`, if it isn't what is there.
fn write_manifest(file: &Path, manifest: &Value) -> io::Result<()> {
    let text = serde_json::to_string_pretty(manifest)?;
    if std::fs::read_to_string(file).is_ok_and(|there| there == text) {
        return Ok(());
    }
    std::fs::create_dir_all(file.parent().unwrap_or(Path::new("")))?;
    std::fs::write(file, text)
}

/// Let every browser here know where this program is. Done at each start: it may have moved, and
/// browsers come and go.
#[cfg(not(windows))]
pub fn register(_: &Path) -> io::Result<()> {
    let (Some(home), Some(program)) = (std::env::var_os("HOME"), program()) else {
        return Ok(());
    };
    for (dir, family) in places(Path::new(&home)) {
        write_manifest(
            &dir.join(format!("{HOST}.json")),
            &manifest(family, &program),
        )?;
    }
    Ok(())
}

/// Have Windows list FlowZip among what can open archives, .torrent files, magnet links, videos and
/// songs, under "Open with" and in its settings. What opens them now stays until the user chooses another.
#[cfg(windows)]
fn offer_to_open(user: &windows_registry::Key, program: &Path) -> windows_registry::Result<()> {
    let set = |key: &str, name: &str, value: &str| {
        let key = user.create(format!("Software\\{key}"))?;
        key.set_string(name, value)
    };
    let command = format!("\"{}\" \"%1\"", program.display());
    let can = "FlowZip\\Capabilities";
    set(can, "ApplicationName", "FlowZip")?;
    set(
        can,
        "ApplicationDescription",
        "Opens archives, plays videos and music, and downloads files and torrents",
    )?;
    set(
        &format!("{can}\\URLAssociations"),
        "magnet",
        "FlowZip.Torrent",
    )?;
    let files = format!("{can}\\FileAssociations");
    set(&files, ".torrent", "FlowZip.Torrent")?;
    // Each type with an icon of its own. Who chose FlowZip for archives before that has chosen the
    // first of these, which stays for them.
    let any = ("Archive", "Archive", ARCHIVE_ICON, &[][..]);
    let torrent = ("Torrent", "Torrent", TORRENT_ICON, &[][..]);
    let mut all = vec![any, torrent];
    all.extend(FILE_TYPES);
    // Not without the player's library, which a build of one's own may lack.
    if program.with_file_name(crate::player::LIBRARY).is_file() {
        all.push(("Video", "Video", VIDEO_ICON, crate::player::VIDEOS));
        all.push(("Music", "Song", MUSIC_ICON, crate::player::SONGS));
    }
    let mut new = false;
    for (name, words, number, types) in all {
        let id = format!("FlowZip.{name}");
        let key = format!("Classes\\{id}");
        set(&key, "", words)?;
        set(&format!("{key}\\shell\\open\\command"), "", &command)?;
        let icon = format!("{},-{number}", program.display());
        let at = format!("{key}\\DefaultIcon");
        let there = user.open(format!("Software\\{at}"));
        new |= there.and_then(|k| k.get_string("")).ok().as_ref() != Some(&icon);
        set(&at, "", &icon)?;
        // To most who have .ts files they are programs, not videos.
        for ext in types.iter().filter(|ext| **ext != "ts") {
            set(&files, &format!(".{ext}"), &id)?;
            let with = format!("Software\\Classes\\.{ext}\\OpenWithProgids");
            let with = user.create(with)?;
            with.set_string(&id, "")?;
            // FlowZip isn't listed twice.
            let _ = with.remove_value("FlowZip.Archive");
        }
    }
    if new {
        icons_changed();
    }
    set(
        "RegisteredApplications",
        "FlowZip",
        &format!("Software\\{can}"),
    )
}

/// Have File Explorer look at the icons again, which it keeps.
#[cfg(windows)]
#[allow(unsafe_code)] // One call.
fn icons_changed() {
    use windows_sys::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
    let none = std::ptr::null;
    // SAFETY: of these it reads no pointers.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, none(), none()) }
}

/// As above: on Windows the manifests are in `data`, and the registry says so. Brave, Opera,
/// Vivaldi and the others look where Chrome does.
#[cfg(windows)]
pub fn register(data: &Path) -> io::Result<()> {
    let Some(program) = program() else {
        return Ok(());
    };
    offer_to_open(windows_registry::CURRENT_USER, &program).map_err(io::Error::other)?;
    for (family, name, browsers) in [
        (
            Family::Chromium,
            "chromium.json",
            &["Google\\Chrome", "Chromium", "Microsoft\\Edge"][..],
        ),
        (Family::Firefox, "firefox.json", &["Mozilla"][..]),
    ] {
        let file = data.join("browsers").join(name);
        write_manifest(&file, &manifest(family, &program))?;
        for browser in browsers {
            let key = format!("Software\\{browser}\\NativeMessagingHosts\\{HOST}");
            windows_registry::CURRENT_USER
                .create(key)
                .and_then(|key| key.set_string("", file.to_string_lossy().as_ref()))
                .map_err(io::Error::other)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(url: &str) -> Ask {
        Ask {
            url: url.into(),
            cookies: Some("a=b".into()),
            ..Ask::default()
        }
    }

    #[test]
    fn a_request_is_taken_once_and_answered() {
        let tmp = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(tmp.path()).unwrap();
        // It runs, and isn't started again.
        inbox.beat();
        let app = inbox.clone();
        let running = std::thread::spawn(move || {
            loop {
                if let Some((id, got)) = app.take().pop() {
                    assert!(app.take().is_empty());
                    app.answer(&id, &serde_json::to_value(&got).unwrap());
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        let request = Request::Download(ask("https://a.test/b.zip"));
        let answer = inbox.hand_over(&request, Some(|| panic!("it runs")));
        running.join().unwrap();
        assert_eq!(answer.unwrap(), serde_json::to_value(&request).unwrap());
        assert_eq!(
            std::fs::read_dir(tmp.path().join("inbox")).unwrap().count(),
            0
        );
    }

    #[test]
    fn a_running_app_is_known_at_once() {
        let tmp = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(tmp.path()).unwrap();
        assert!(!inbox.awake());
        inbox.beat();
        assert!(inbox.awake());
        inbox.asleep();
        assert!(!inbox.awake());
        // Not running: started at once, without the wait for it to take the request.
        let app = inbox.clone();
        let began = Instant::now();
        let start = move || {
            let (id, _) = app.take().pop().unwrap();
            app.answer(&id, &json!({ "ok": true }));
        };
        let answer = inbox.hand_over(&Request::Show("https://a.test/".into()), Some(start));
        assert_eq!(answer.unwrap(), json!({ "ok": true }));
        assert!(began.elapsed() < ASLEEP);
    }

    #[test]
    fn the_app_is_started_when_nobody_takes_a_request() {
        let tmp = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(tmp.path()).unwrap();
        let app = inbox.clone();
        let start = move || {
            let (id, _) = app.take().pop().unwrap();
            app.answer(&id, &json!({ "ok": true }));
        };
        let answer = inbox.hand_over(&Request::Show("https://a.test/".into()), Some(start));
        assert_eq!(answer.unwrap(), json!({ "ok": true }));
        // To say what there is, it isn't.
        let answer = inbox.hand_over(&Request::List, None::<fn()>).unwrap();
        assert_eq!(answer["why"], "asleep");
        assert!(inbox.take().is_empty());
    }

    #[test]
    fn a_page_gets_at_no_file_of_the_computers() {
        let asked = |text: &str| {
            let m: Message = serde_json::from_str(text).unwrap();
            m.request()
        };
        for text in [
            r#"{"show":"/Users/me/secret.zip"}"#,
            r#"{"show":"file:///etc/passwd"}"#,
            r#"{"hello":true}"#,
        ] {
            assert_eq!(asked(text), None, "{text}");
        }
        let links = r#"{"links":["https://a.test/1","C:\\a.zip","MAGNET:?xt=x","javascript:1"]}"#;
        let want = ["https://a.test/1", "MAGNET:?xt=x"].map(String::from);
        assert_eq!(asked(links), Some(Request::Links(want.to_vec())));
        assert_eq!(asked(r#"{"pause":3}"#), Some(Request::Pause(3)));
    }

    #[cfg(unix)]
    #[test]
    fn only_the_user_can_read_requests() {
        use std::os::unix::fs::PermissionsExt as _;
        let tmp = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(tmp.path()).unwrap();
        let file = inbox.leave("x.ask", &ask("https://a.test/")).unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(&file), mode(&inbox.0)), (0o600, 0o700));
    }

    #[test]
    fn each_type_of_archive_has_an_icon_and_the_uninstallers_know_all_types() {
        use crate::filetypes::FILE_TYPES;
        let mut types: Vec<_> = FILE_TYPES.iter().flat_map(|t| t.3).copied().collect();
        let mut all = flowzip::unpack::TYPES.to_vec();
        types.sort_unstable();
        all.sort_unstable();
        assert_eq!(types, all);
        let others = ["Archive", "Torrent", "Video", "Music"];
        for name in FILE_TYPES.iter().map(|t| t.0).chain(others) {
            let key = format!("\"Software\\Classes\\FlowZip.{name}\"");
            for list in [
                include_str!("../windows/hooks.nsh"),
                include_str!("../windows/menu.wxs"),
            ] {
                assert!(list.contains(&key), "{key}");
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_offers_flowzip_for_videos_where_there_is_a_player() {
        let tmp = tempfile::tempdir().unwrap();
        let program = tmp.path().join("flowzip-app.exe");
        // Not among the user's own.
        let place = format!("Software\\FlowZip-test-{}", std::process::id());
        let user = windows_registry::CURRENT_USER.create(&place).unwrap();
        let offers = |ext: &str| {
            let can = user.open("Software\\FlowZip\\Capabilities\\FileAssociations");
            let with = format!("Software\\Classes\\.{ext}\\OpenWithProgids");
            let id = can.unwrap().get_string(format!(".{ext}")).ok()?;
            user.open(with).unwrap().get_string(&id).unwrap();
            let opens = format!("Software\\Classes\\{id}\\shell\\open\\command");
            let opens = user.open(opens).unwrap().get_string("").unwrap();
            assert_eq!(opens, format!("\"{}\" \"%1\"", program.display()));
            Some(id)
        };
        offer_to_open(&user, &program).unwrap();
        let without = (offers("zip"), offers("mp4"));
        std::fs::write(program.with_file_name(crate::player::LIBRARY), "").unwrap();
        offer_to_open(&user, &program).unwrap();
        let with = ["zip", "mp4", "mkv", "mp3", "ts"].map(offers);
        windows_registry::CURRENT_USER.remove_tree(&place).unwrap();
        assert_eq!(without, (Some("FlowZip.zip".into()), None));
        let want = ["zip", "Video", "Video", "Music"].map(|n| Some(format!("FlowZip.{n}")));
        assert_eq!(with[..4], want);
        assert_eq!(with[4], None);
    }

    #[test]
    fn only_a_browser_gets_the_hosts_side() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(called(&args(&["flowzip", "chrome-extension://abc/"])));
        assert!(called(&args(&["flowzip", "/x/host.json", FIREFOX_ID])));
        assert!(!called(&args(&["flowzip"])));
        assert!(!called(&args(&[
            "flowzip",
            "/x/host.json",
            "another@addon"
        ])));
    }

    #[cfg(not(windows))]
    #[test]
    fn only_browsers_that_are_there_are_told() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(places(tmp.path()).is_empty());
        let (chrome, firefox) = match cfg!(target_os = "macos") {
            true => (
                "Library/Application Support/Google/Chrome",
                "Library/Application Support/Firefox",
            ),
            false => (".config/google-chrome", ".mozilla"),
        };
        std::fs::create_dir_all(tmp.path().join(chrome)).unwrap();
        std::fs::create_dir_all(tmp.path().join(firefox)).unwrap();
        let got = places(tmp.path());
        assert_eq!(got.len(), 2);
        assert_eq!(
            got[0],
            (
                tmp.path().join(chrome).join("NativeMessagingHosts"),
                Family::Chromium
            )
        );
        let m = manifest(Family::Firefox, Path::new("/x/flowzip"));
        assert_eq!(m["allowed_extensions"], json!([FIREFOX_ID]));
        assert!(m["allowed_origins"].is_null());
    }
}
