//! What can be set, kept with the downloads. Each is shown in `ui/` by its name here.

use std::path::{Path, PathBuf};

use anyhow::bail;
use flowzip_engine::dns::{Mode, Preset};
use flowzip_engine::{Options, Proxy, naming};
use serde::{Deserialize, Serialize};
use url::Url;

/// The category of whatever no other takes. It is always there, the last one.
pub const OTHER: &str = "other";

/// A kind of file, and where its downloads go.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
    /// One of the window's colours, by name.
    pub colour: String,
    /// File extensions, separated by spaces.
    pub types: String,
    /// Only from these sites and their subdomains, separated by spaces; empty: from anywhere.
    #[serde(default)]
    pub sites: String,
    /// None: a folder of its name in the main one (the main one itself for [`OTHER`]).
    #[serde(default)]
    pub folder: Option<PathBuf>,
}

impl Category {
    fn new(id: &str, name: &str, colour: &str, types: &str) -> Self {
        Category {
            id: id.into(),
            name: name.into(),
            colour: colour.into(),
            types: types.into(),
            sites: String::new(),
            folder: None,
        }
    }

    fn takes(&self, name: &str, url: &Url) -> bool {
        let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
        let mut types = words(&self.types).peekable();
        let mut sites = words(&self.sites).peekable();
        if types.peek().is_none() && sites.peek().is_none() {
            return false;
        }
        let type_fits = types.peek().is_none() || types.any(|t| t.eq_ignore_ascii_case(ext));
        type_fits && (sites.peek().is_none() || sites.any(|s| on_site(url, s)))
    }
}

/// The words of a list as typed: "mp3, *.flac .ogg".
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split([' ', ',', ';', '\n'])
        .map(|w| w.trim_start_matches(['*', '.']))
        .filter(|w| !w.is_empty())
}

/// Whether `url` is on `site` or a subdomain of it.
fn on_site(url: &Url, site: &str) -> bool {
    let (host, site) = (url.host_str().unwrap_or(""), site.to_lowercase());
    host.strip_suffix(site.as_str())
        .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

/// A number of connections of a site's own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SiteRule {
    pub site: String,
    pub connections: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // Saving
    pub folder: PathBuf,
    /// Each category in its own folder.
    pub by_category: bool,
    /// A folder chosen for a download becomes its category's.
    pub remember_folder: bool,
    pub categories: Vec<Category>,
    // ZIPs
    /// Offer to extract ZIPs as they download.
    pub extract: bool,
    /// Offer to extract RAR and 7z files once they are downloaded.
    pub unpack: bool,
    /// Leave those where they are when their files are out.
    pub keep_archive: bool,
    /// Delete the user's own archives once every file in them is out: ticked from the start in
    /// the window that extracts one, and what the right-click menu does.
    pub remove_archive: bool,
    /// Into a folder named after the ZIP, not straight into the one for saving.
    pub own_folder: bool,
    /// Leave out what macOS and Windows add for themselves (`__MACOSX`, `.DS_Store`...).
    pub skip_junk: bool,
    /// FlowZip in the right-click menu. Only on Windows.
    pub menu: bool,
    // Downloads
    /// Downloads running at once.
    pub at_once: usize,
    /// Start a download as it is added, not when asked to.
    pub start_now: bool,
    /// Go on with what was unfinished when FlowZip opens.
    pub continue_on_open: bool,
    /// How often a download that failed for a passing reason is started again by itself.
    pub retries: u32,
    /// Date files as their server does, not when they were downloaded.
    pub server_time: bool,
    /// Go on with a download though the server dates its file anew.
    pub ignore_mtime: bool,
    pub confirm_remove: bool,
    /// Show what the browser hands over before it is downloaded: where to, which files.
    pub ask_browser: bool,
    /// Offer to download the links the user copies.
    pub copied: bool,
    /// Archives that come into this folder are extracted by themselves.
    pub watch: Option<PathBuf>,
    // Torrents
    /// Go on giving a torrent to others until this many times its size went out; below 0: until
    /// told to stop. 0: no longer than it takes to download.
    pub share_ratio: f64,
    /// KB/s given to others, for all torrents together; 0: no limit.
    pub upload_limit: u64,
    /// Let others connect first, asking the router to let them through.
    pub torrent_listen: bool,
    /// The port others connect to; 0: one that is free.
    pub torrent_port: u16,
    /// Connections to others: `prefer` encrypted ones, have them `always` so, or `off`.
    pub encryption: String,
    /// A list of addresses to have nothing to do with.
    pub blocklist: Option<PathBuf>,
    /// Addresses the user banned.
    pub banned: Vec<String>,
    // Network
    pub connections: u32,
    pub sites: Vec<SiteRule>,
    /// KB/s for all downloads together; 0: no limit.
    pub limit: u64,
    /// Another limit at certain hours.
    pub quiet: Quiet,
    /// Empty: the one the engine chooses.
    pub agent: String,
    /// `system`, or the id of one of the engine's presets, asked over HTTPS.
    pub dns: String,
    /// `none`, `system` or `manual`.
    pub proxy: String,
    pub proxy_url: String,
    // The app
    /// The page for a phone is there, under this name ([`crate::remote`]).
    pub remote: Option<String>,
    pub notify: bool,
    /// A small window says that a download is finished.
    pub show_done: bool,
    pub keep_awake: bool,
    /// Closing the window leaves FlowZip running.
    pub keep_running: bool,
    pub open_at_login: bool,
    pub quit_when_done: bool,
    /// Speeds in Mbit/s.
    pub bits: bool,
    /// `system`, `light` or `dark`.
    pub theme: String,
    /// The colour that stands out: one of [`ACCENTS`].
    pub accent: String,
    /// Look for new versions of FlowZip now and then.
    pub updates: bool,
}

/// Hours of the week, and the speed limit at them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quiet {
    pub on: bool,
    pub hours: Hours,
    /// KB/s; 0: no limit, though there is one at other hours.
    pub limit: u64,
}

impl Default for Quiet {
    fn default() -> Self {
        Quiet {
            on: false,
            hours: Hours::default(),
            limit: 500,
        }
    }
}

/// From one minute of the day to another, on some days of the week.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hours {
    pub from: u32,
    pub to: u32,
    /// Monday first.
    pub days: [bool; 7],
}

impl Default for Hours {
    fn default() -> Self {
        Hours {
            from: 9 * 60,
            to: 17 * 60,
            days: [true, true, true, true, true, false, false],
        }
    }
}

impl Hours {
    /// Whether `minute` of the day `day` (0: Monday) is in them. Those past midnight belong to the
    /// day they begin on.
    pub fn has(&self, day: usize, minute: u32) -> bool {
        let on = |day: usize| self.days[day % 7];
        match self.from <= self.to {
            true => on(day) && (self.from..self.to).contains(&minute),
            false => on(day) && minute >= self.from || on(day + 6) && minute < self.to,
        }
    }
}

/// The day of the week (0: Monday) and the minute of the day it is here.
pub fn clock() -> (usize, u32) {
    use chrono::{Datelike as _, Timelike as _};
    let now = chrono::Local::now();
    (
        now.weekday().num_days_from_monday() as usize,
        now.hour() * 60 + now.minute(),
    )
}

/// Their colours are in `ui/style.css`.
const ACCENTS: [&str; 8] = [
    "blue", "purple", "pink", "red", "orange", "green", "teal", "graphite",
];

impl Default for Settings {
    fn default() -> Self {
        Settings {
            folder: PathBuf::new(),
            by_category: true,
            remember_folder: false,
            categories: categories(),
            extract: true,
            unpack: true,
            keep_archive: false,
            remove_archive: false,
            own_folder: true,
            skip_junk: false,
            menu: true,
            at_once: 3,
            start_now: true,
            continue_on_open: true,
            retries: 3,
            server_time: false,
            ignore_mtime: false,
            confirm_remove: true,
            ask_browser: true,
            copied: false,
            watch: None,
            remote: None,
            share_ratio: 0.0,
            upload_limit: 0,
            torrent_listen: true,
            torrent_port: 0,
            encryption: "prefer".into(),
            blocklist: None,
            banned: Vec::new(),
            connections: 8,
            sites: Vec::new(),
            limit: 0,
            quiet: Quiet::default(),
            agent: String::new(),
            dns: "system".into(),
            proxy: "none".into(),
            proxy_url: String::new(),
            notify: true,
            show_done: true,
            keep_awake: true,
            keep_running: false,
            open_at_login: true,
            quit_when_done: false,
            bits: false,
            theme: "system".into(),
            accent: "blue".into(),
            updates: true,
        }
    }
}

fn categories() -> Vec<Category> {
    let c = Category::new;
    vec![
        c(
            "archive",
            "Archives",
            "tan",
            "zip rar 7z tar gz tgz xz bz2 zst iso",
        ),
        c("video", "Video", "rose", "mp4 mkv webm mov avi m4v wmv mpg"),
        c(
            "music",
            "Music",
            "green",
            "mp3 flac wav m4a aac ogg opus wma",
        ),
        c(
            "image",
            "Images",
            "purple",
            "jpg jpeg png gif webp svg bmp tif tiff heic avif psd",
        ),
        c(
            "document",
            "Documents",
            "blue",
            "pdf doc docx xls xlsx ppt pptx txt md csv epub odt rtf json",
        ),
        c(
            "program",
            "Programs",
            "teal",
            "exe msi dmg pkg deb rpm appimage apk jar bat sh",
        ),
        c(OTHER, "Other", "sand", ""),
    ]
}

impl Settings {
    /// KB/s for all downloads together at this hour; 0: no limit.
    pub fn limit_now(&self) -> u64 {
        let (day, minute) = clock();
        match self.quiet.on && self.quiet.hours.has(day, minute) {
            true => self.quiet.limit,
            false => self.limit,
        }
    }

    /// Mended where they can be, refused with why where they can't.
    pub fn checked(mut self) -> anyhow::Result<Settings> {
        if !self.folder.is_absolute() {
            bail!("Choose a folder to save into.");
        }
        if !["system", "light", "dark"].contains(&self.theme.as_str()) {
            self.theme = "system".into();
        }
        if !ACCENTS.contains(&self.accent.as_str()) {
            self.accent = "blue".into();
        }
        if !["prefer", "always", "off"].contains(&self.encryption.as_str()) {
            self.encryption = "prefer".into();
        }
        self.banned
            .retain(|ip| ip.parse::<std::net::IpAddr>().is_ok());
        self.quiet.hours.from %= 24 * 60;
        self.quiet.hours.to %= 24 * 60;
        self.connections = self.connections.clamp(1, 32);
        self.at_once = self.at_once.clamp(1, 20);
        self.retries = self.retries.min(50);
        if !self.share_ratio.is_finite() {
            self.share_ratio = 0.0;
        }
        for rule in &mut self.sites {
            rule.site = site_of(&rule.site)?;
            rule.connections = rule.connections.clamp(1, 32);
        }
        let mut seen = std::collections::HashSet::new();
        for c in &mut self.categories {
            c.name = c.name.trim().to_owned();
            if c.name.is_empty() {
                bail!("A category needs a name.");
            }
            if !seen.insert(c.id.clone()) || c.folder.as_ref().is_some_and(|f| !f.is_absolute()) {
                bail!("The category {} isn't set up right.", c.name);
            }
            c.types = words(&c.types).collect::<Vec<_>>().join(" ").to_lowercase();
            let sites: anyhow::Result<Vec<_>> = words(&c.sites).map(site_of).collect();
            c.sites = sites?.join(" ");
        }
        // The one for the rest is last, and takes nothing by itself.
        let other = match self.categories.iter().position(|c| c.id == OTHER) {
            Some(at) => self.categories.remove(at),
            None => categories().pop().expect("it is there"),
        };
        self.categories.push(Category {
            types: String::new(),
            sites: String::new(),
            ..other
        });
        self.agent = self.agent.trim().to_owned();
        if !self.agent.is_ascii() || self.agent.chars().any(|c| c.is_control()) {
            bail!("The User-Agent can only have plain letters, numbers and signs.");
        }
        if self.dns != "system" && Preset::by_id(&self.dns).is_none() {
            bail!("There is no DNS service called {}.", self.dns);
        }
        self.proxy_url = self.proxy_url.trim().to_owned();
        if self.proxy == "manual" {
            let url = Url::parse(&self.proxy_url).ok();
            let fits = |u: &Url| {
                matches!(u.scheme(), "http" | "https" | "socks5" | "socks5h") && u.has_host()
            };
            match url.filter(fits) {
                None => bail!(
                    "The proxy's address should look like http://host:8080 or socks5://host:1080"
                ),
                Some(u) if !u.username().is_empty() || u.password().is_some() => {
                    bail!("Proxies with a login aren't supported yet: leave it out of the address.")
                }
                Some(_) => {}
            }
        }
        Ok(self)
    }

    /// The category `name` from `url` belongs to: those for certain sites are asked first.
    pub fn category(&self, name: &str, url: &Url) -> &str {
        let mut order: Vec<&Category> = self.categories.iter().collect();
        order.sort_by_key(|c| c.sites.is_empty());
        let found = order.into_iter().find(|c| c.takes(name, url));
        found.map_or(OTHER, |c| &c.id)
    }

    /// Where downloads of the category `id` go.
    pub fn folder_of(&self, id: &str) -> PathBuf {
        match self.categories.iter().find(|c| c.id == id) {
            Some(c) if self.by_category => match &c.folder {
                Some(f) => f.clone(),
                None if c.id == OTHER => self.folder.clone(),
                None => self.folder.join(naming::sanitize(&c.name)),
            },
            _ => self.folder.clone(),
        }
    }

    /// Set `opts` up for a download from `url`.
    pub fn apply(&self, opts: &mut Options, url: &Url) {
        let rule = self.sites.iter().find(|r| on_site(url, &r.site));
        opts.max_connections = rule.map_or(self.connections, |r| r.connections);
        opts.server_time = self.server_time;
        opts.ignore_mtime = self.ignore_mtime;
        if !self.agent.is_empty() {
            opts.speak_as(self.agent.clone());
        }
        if let Some(p) = Preset::by_id(&self.dns) {
            opts.dns = p.choice(Mode::Https, "", false, p.name.into());
        }
        opts.proxy = match self.proxy.as_str() {
            "system" => Proxy::System,
            "manual" => Proxy::Manual {
                url: self.proxy_url.clone(),
                login: None,
                http: true,
                https: true,
            },
            _ => Proxy::None,
        };
    }
}

/// Whether a ZIP's file is only there for the system that made it.
pub fn is_junk(name: &str) -> bool {
    let last = Path::new(name).file_name().unwrap_or_default();
    name.starts_with("__MACOSX/")
        || [".DS_Store", "Thumbs.db", "desktop.ini"]
            .iter()
            .any(|j| last == *j)
}

/// A site as typed, or an address on it, as its name alone.
fn site_of(text: &str) -> anyhow::Result<String> {
    let text = text.trim().trim_start_matches("*.");
    let full = if text.contains("://") {
        text.to_owned()
    } else {
        format!("https://{text}")
    };
    match Url::parse(&full) {
        Ok(u) if u.has_host() => Ok(u.host_str().unwrap_or_default().to_owned()),
        _ => bail!("“{text}” isn't a site's name, such as example.com"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings {
            folder: std::env::temp_dir(),
            ..Settings::default()
        }
    }

    fn url(u: &str) -> Url {
        u.parse().unwrap()
    }

    #[test]
    fn files_go_to_their_categorys_folder() {
        let mut s = settings();
        let any = url("https://example.com/x");
        for (name, want) in [
            ("a.MP4", "video"),
            ("b.tar.gz", "archive"),
            ("c", OTHER),
            ("d.xyz", OTHER),
        ] {
            assert_eq!(s.category(name, &any), want, "{name}");
        }
        assert_eq!(s.folder_of("video"), s.folder.join("Video"));
        assert_eq!(s.folder_of(OTHER), s.folder);
        assert_eq!(s.folder_of("gone"), s.folder);
        let films = std::env::temp_dir().join("films");
        s.categories[1].folder = Some(films.clone());
        assert_eq!(s.folder_of("video"), films);
        s.by_category = false;
        assert_eq!(s.folder_of("video"), s.folder);
    }

    #[test]
    fn a_category_for_a_site_comes_first() {
        let mut s = settings();
        let mut work = Category::new("work", "Work", "blue", "*.ZIP, .pdf");
        work.sites = "https://files.example.com/a *.example.org".into();
        s.categories.push(work);
        let mut all = Category::new("all", "All of it", "blue", "");
        all.sites = "cdn.test".into();
        s.categories.push(all);
        let s = s.checked().unwrap();
        assert_eq!(s.categories.last().unwrap().id, OTHER);
        assert_eq!(
            s.category("a.zip", &url("https://files.example.com/a.zip")),
            "work"
        );
        assert_eq!(s.category("a.pdf", &url("https://x.example.org/a")), "work");
        assert_eq!(
            s.category("a.zip", &url("https://badexample.org/a")),
            "archive"
        );
        assert_eq!(s.category("a.mp3", &url("https://example.org/a")), "music");
        assert_eq!(s.category("a.mp3", &url("https://cdn.test/a")), "all");
    }

    #[test]
    fn what_cant_be_is_refused_and_numbers_are_mended() {
        let bad: [fn(&mut Settings); 6] = [
            |s| s.folder = "relative".into(),
            |s| s.categories[0].name = "  ".into(),
            |s| s.categories[1].id = "archive".into(),
            |s| s.dns = "nobody".into(),
            |s| (s.proxy, s.proxy_url) = ("manual".into(), "host:8080".into()),
            |s| (s.proxy, s.proxy_url) = ("manual".into(), "http://me:pw@host:1".into()),
        ];
        for (n, change) in bad.iter().enumerate() {
            let mut s = settings();
            change(&mut s);
            assert!(s.checked().is_err(), "{n}");
        }
        let mut s = settings();
        (s.connections, s.at_once) = (900, 0);
        (s.theme, s.accent) = ("pink".into(), "dark".into());
        s.categories.pop();
        let s = s.checked().unwrap();
        assert_eq!((s.connections, s.at_once), (32, 1));
        assert_eq!((s.theme.as_str(), s.accent.as_str()), ("system", "blue"));
        assert_eq!(s.categories.last().unwrap().id, OTHER);
    }

    #[test]
    fn they_reach_the_engine() {
        let mut s = settings();
        s.sites = vec![SiteRule {
            site: "slow.test".into(),
            connections: 2,
        }];
        s.agent = "Me/1".into();
        s.dns = "quad9".into();
        (s.proxy, s.proxy_url) = ("manual".into(), "socks5://127.0.0.1:1080".into());
        let s = s.checked().unwrap();
        let mut o = Options::default();
        s.apply(&mut o, &url("https://a.slow.test/x"));
        assert_eq!((o.max_connections, o.user_agent.as_str()), (2, "Me/1"));
        assert!(!o.dns.is_system());
        assert!(matches!(o.proxy, Proxy::Manual { .. }));
        s.apply(&mut o, &url("https://fast.test/x"));
        assert_eq!(o.max_connections, 8);
    }

    #[test]
    fn junk_is_told_from_files() {
        for junk in ["__MACOSX/a/._b", "a/.DS_Store", "x/Thumbs.db"] {
            assert!(is_junk(junk), "{junk}");
        }
        assert!(!is_junk("a/__MACOSX.txt") && !is_junk("store.db"));
    }
}
