//! New versions of FlowZip itself. What a release says of its files (`latest.json`, made by
//! .github/workflows/release.yml) is looked at every few minutes; nothing is fetched or installed until
//! the user says so, and only what is signed with FlowZip's own key is.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

use anyhow::{Context as _, bail};
use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _};
use tauri_plugin_notification::NotificationExt as _;
use tauri_plugin_updater::{Update, UpdaterExt as _};

use crate::manager::Manager;
use crate::settings::Settings;

/// What is new in each version.
const NOTES: &str = "https://flowzip.site/patch-notes";
const PAGE: &str = "https://github.com/Laksii-fr/FlowZip/releases/latest";
/// How long after a look the next one comes: one that failed, as without a connection, is soon
/// done again, and so is one when the user comes back to the window.
const EVERY: Duration = Duration::from_secs(10 * 60);
const SOON: Duration = Duration::from_secs(60);

/// Whether to look again, `ago` after the last time (None: it can't be told).
fn is_due(ago: Option<Duration>, failed: bool, back: bool) -> bool {
    ago.is_none_or(|ago| ago >= if failed || back { SOON } else { EVERY })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Stage {
    #[default]
    Idle,
    Looking,
    /// Asked, and this is the latest.
    Latest,
    Found,
    Getting,
    Installing,
}

/// What the window shows of it.
#[derive(Clone, Debug, Default, Serialize)]
pub struct View {
    version: String,
    stage: Stage,
    new: Option<String>,
    notes: Option<String>,
    /// How much of it is here, from 0 to 1.
    got: f64,
    why: Option<String>,
    /// This version is new here, and what is new in it wasn't looked at yet.
    updated: bool,
}

#[derive(Default)]
struct Inner {
    view: View,
    found: Option<Update>,
    /// When it was last looked, and whether that failed. By the clock on the wall: the other one
    /// stands still while a Mac sleeps.
    looked: Option<(SystemTime, bool)>,
}

pub struct Updates {
    app: AppHandle,
    /// Where the version the user was told of is kept: each is told once.
    told: PathBuf,
    /// Where the version whose patch notes needn't be offered any more is kept.
    seen: PathBuf,
    /// The user is back at the window.
    back: tokio::sync::Notify,
    inner: Mutex<Inner>,
}

impl Updates {
    /// `data`: FlowZip's own folder.
    pub fn new(app: AppHandle, data: &Path) -> Updates {
        let mut inner = Inner::default();
        let version = app.package_info().version.to_string();
        let seen = data.join("notes-seen");
        // Before there were patch notes, only the list told that FlowZip was here already.
        inner.view.updated = match std::fs::read_to_string(&seen) {
            Ok(before) => before != version,
            Err(_) => data.join("downloads.json").exists(),
        };
        if !inner.view.updated {
            let _ = std::fs::write(&seen, &version);
        }
        inner.view.version = version;
        Updates {
            app,
            told: data.join("update-told"),
            seen,
            back: Default::default(),
            inner: Mutex::new(inner),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn view(&self) -> View {
        self.lock().view.clone()
    }

    /// Show what is new in this version, in the browser. It isn't offered again.
    pub fn notes(&self) -> anyhow::Result<()> {
        let version = self.view().version;
        tauri_plugin_opener::open_url(format!("{NOTES}#v{version}"), None::<&str>)?;
        let _ = std::fs::write(&self.seen, version);
        self.change(|v| v.updated = false);
        Ok(())
    }

    fn change(&self, how: impl FnOnce(&mut View)) {
        how(&mut self.lock().view);
        let _ = self.app.emit("update", self.view());
    }

    /// The user is back at the window: what is new is to be there soon.
    pub fn is_back(&self) {
        self.back.notify_one();
    }

    /// Look every few minutes for as long as FlowZip runs, if that is wanted. Not being able to is
    /// nothing to be told.
    pub async fn care(&self, settings: impl Fn() -> Settings) {
        let mut back = false;
        loop {
            let last = self.lock().looked;
            let ago = last.and_then(|(at, _)| at.elapsed().ok());
            let settings = settings();
            if settings.updates && is_due(ago, last.is_some_and(|l| l.1), back) {
                // Nobody asked: only what it finds is shown.
                let _ = self.look(&settings, false).await;
                self.tell();
            }
            back = tokio::select! {
                () = self.back.notified() => true,
                () = tokio::time::sleep(Duration::from_secs(30)) => false,
            };
        }
    }

    /// Say that there is a new version, once, where the button for it isn't being looked at.
    fn tell(&self) {
        let Some(new) = self.view().new else { return };
        let main = self.app.get_webview_window("main");
        let seen = main
            .is_some_and(|w| w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false));
        if seen || std::fs::read_to_string(&self.told).is_ok_and(|told| told == new) {
            return;
        }
        let note = self.app.notification().builder();
        let note = note
            .title(format!("FlowZip {new} is here"))
            .body("Open FlowZip and press Update to install it.");
        if note.show().is_ok() {
            let _ = std::fs::write(&self.told, new);
        }
    }

    /// See whether there is a newer one. `asked`: by the user, who sees it being looked for.
    pub async fn look(&self, settings: &Settings, asked: bool) -> anyhow::Result<()> {
        if !matches!(
            self.view().stage,
            Stage::Idle | Stage::Latest | Stage::Found
        ) {
            return Ok(());
        }
        if asked {
            self.change(|v| (v.stage, v.why) = (Stage::Looking, None));
        }
        let answer = tokio::time::timeout(Duration::from_secs(30), self.ask(settings)).await;
        let found = answer.unwrap_or_else(|_| bail!("the server took too long"));
        let mut inner = self.lock();
        inner.looked = Some((SystemTime::now(), found.is_err()));
        // The user had the one from before installed meanwhile.
        if matches!(inner.view.stage, Stage::Getting | Stage::Installing) {
            return Ok(());
        }
        let said = match found {
            Ok(found) => {
                inner.view.stage = match found {
                    Some(_) => Stage::Found,
                    None => Stage::Latest,
                };
                inner.view.why = None;
                inner.view.new = found.as_ref().map(|u| u.version.clone());
                inner.view.notes = found.as_ref().and_then(|u| u.body.clone());
                inner.found = found;
                Ok(())
            }
            Err(e) if !asked => return Err(e),
            Err(e) => {
                // One found before is still there.
                inner.view.stage = match inner.found {
                    Some(_) => Stage::Found,
                    None => Stage::Idle,
                };
                inner.view.why = Some(format!("FlowZip couldn't look for updates: {e:#}"));
                Err(e)
            }
        };
        drop(inner);
        self.change(|_| {});
        said
    }

    async fn ask(&self, settings: &Settings) -> anyhow::Result<Option<Update>> {
        if tauri::utils::platform::bundle_type().is_none() {
            bail!("this copy wasn't installed. Get new versions from {PAGE}");
        }
        let app = self.app.clone();
        let mut asks = self
            .app
            .updater_builder()
            .configure_client(|c| {
                c.connect_timeout(Duration::from_secs(15))
                    .read_timeout(Duration::from_secs(30))
            })
            // Windows' installer ends FlowZip by itself.
            .on_before_exit(move || app.state::<Arc<Manager>>().close());
        asks = match settings.proxy.as_str() {
            "system" => asks,
            "manual" => asks.proxy(settings.proxy_url.parse().context("the proxy's address")?),
            _ => asks.no_proxy(),
        };
        Ok(asks.build()?.check().await?)
    }

    /// Fetch the one that was found, put it in this one's place and start it.
    pub async fn install(&self) -> anyhow::Result<()> {
        let update = {
            let mut inner = self.lock();
            let Some(update) = inner.found.clone() else {
                bail!("There is no update to install");
            };
            if inner.view.stage != Stage::Found {
                return Ok(());
            }
            (inner.view.stage, inner.view.got, inner.view.why) = (Stage::Getting, 0.0, None);
            update
        };
        self.change(|_| {});
        match self.put(&update).await {
            Ok(()) => {
                self.app.request_restart();
                Ok(())
            }
            Err(e) => {
                self.change(|v| {
                    v.stage = Stage::Found;
                    v.why = Some(format!("The update couldn't be installed: {e:#}"));
                });
                Err(e)
            }
        }
    }

    async fn put(&self, update: &Update) -> anyhow::Result<()> {
        let (mut got, mut told) = (0, 0.0);
        let on_part = |n: usize, all: Option<u64>| {
            got += n as u64;
            let part = all.map_or(0.0, |all| got as f64 / all.max(1) as f64);
            if part - told > 0.01 {
                told = part;
                self.change(|v| v.got = part);
            }
        };
        // Its signature is looked at before it is handed over.
        let bytes = update.download(on_part, || {}).await?;
        self.change(|v| v.stage = Stage::Installing);
        let update = update.clone();
        tokio::task::spawn_blocking(move || update.install(bytes)).await??;
        Ok(())
    }
}

#[test]
fn updates_are_looked_for_often() {
    let minutes = |n: u64| Some(Duration::from_secs(n * 60));
    // At the start, and when the clock was set back.
    assert!(is_due(None, false, false));
    assert!(!is_due(minutes(9), false, false));
    assert!(is_due(minutes(10), false, false));
    // After a failure, or when the user comes back.
    assert!(is_due(minutes(1), true, false));
    assert!(is_due(minutes(1), false, true));
    assert!(!is_due(minutes(0), true, true));
}
