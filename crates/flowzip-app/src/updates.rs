//! New versions of FlowZip itself. What a release says of its files (`latest.json`, made by
//! .github/workflows/release.yml) is looked at now and then; nothing is fetched or installed until
//! the user says so, and only what is signed with FlowZip's own key is.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use anyhow::{Context as _, bail};
use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _};
use tauri_plugin_updater::{Update, UpdaterExt as _};

use crate::manager::Manager;
use crate::settings::Settings;

const PAGE: &str = "https://github.com/Laksii-fr/FlowZip/releases/latest";
const EVERY: Duration = Duration::from_secs(12 * 60 * 60);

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
}

#[derive(Default)]
struct Inner {
    view: View,
    found: Option<Update>,
    looked: Option<Instant>,
}

pub struct Updates {
    app: AppHandle,
    inner: Mutex<Inner>,
}

impl Updates {
    pub fn new(app: AppHandle) -> Updates {
        let mut inner = Inner::default();
        inner.view.version = app.package_info().version.to_string();
        Updates {
            app,
            inner: Mutex::new(inner),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn view(&self) -> View {
        self.lock().view.clone()
    }

    fn change(&self, how: impl FnOnce(&mut View)) {
        how(&mut self.lock().view);
        let _ = self.app.emit("update", self.view());
    }

    /// Look now and then, if that is wanted. Not being able to is nothing to be told.
    pub async fn care(&self, settings: &Settings) {
        let due = self.lock().looked.is_none_or(|at| at.elapsed() > EVERY);
        if settings.updates && due && self.look(settings).await.is_err() {
            self.change(|v| v.why = None);
        }
    }

    /// See whether there is a newer one.
    pub async fn look(&self, settings: &Settings) -> anyhow::Result<()> {
        if !matches!(
            self.view().stage,
            Stage::Idle | Stage::Latest | Stage::Found
        ) {
            return Ok(());
        }
        self.change(|v| (v.stage, v.why) = (Stage::Looking, None));
        let asked = tokio::time::timeout(Duration::from_secs(30), self.ask(settings)).await;
        let found = asked.unwrap_or_else(|_| bail!("the server took too long"));
        let mut inner = self.lock();
        let said = match found {
            Ok(found) => {
                inner.looked = Some(Instant::now());
                inner.view.stage = match found {
                    Some(_) => Stage::Found,
                    None => Stage::Latest,
                };
                inner.view.new = found.as_ref().map(|u| u.version.clone());
                inner.view.notes = found.as_ref().and_then(|u| u.body.clone());
                inner.found = found;
                Ok(())
            }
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
