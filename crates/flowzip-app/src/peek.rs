//! A file opened from inside an archive, the rest of which stays there: it is taken out into a
//! folder of FlowZip's own, which is emptied when FlowZip quits and again when it starts. It can't
//! be written to there, as what is changed in it would be lost.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::bail;
use flowzip::unpack::{End, How, Unpacking};

/// What runs when it is opened, or has something else run. Those want their other files beside
/// them, and the user to mean it.
const PROGRAMS: &str = "
    app appimage applescript application appinstaller appref-ms appx appxbundle bat chm cmd com command cpl deb desktop
    dll dmg exe fileloc flatpak flatpakref gadget hta img inetloc inf iso jar jnlp js jse library-ms lnk mde mpkg msc msi
    msix msixbundle msp mst pif pkg pl ps1 psm1 py pyw rb reg rpm run scf scpt scptd scr search-ms settingcontent-ms sh
    sys terminal tool url vb vbe vbs vhd vhdx webloc wll workflow ws wsf wsh xll";

pub fn is_program(name: &str) -> bool {
    let name = name.trim_end_matches(['.', ' ']).to_lowercase();
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
    PROGRAMS.split_whitespace().any(|p| p == ext)
}

pub struct Peeks {
    root: PathBuf,
    made: AtomicU64,
    /// The one being taken out.
    now: Mutex<Option<Arc<Unpacking>>>,
}

impl Peeks {
    pub fn new(data: &Path) -> Peeks {
        let peeks = Peeks {
            root: data.join("opened"),
            made: AtomicU64::new(0),
            now: Mutex::new(None),
        };
        peeks.clear();
        peeks
    }

    /// Take the file `name` out of `archive`, and wait for it. One at a time: another is stopped.
    /// None: stopped.
    pub fn take_out(
        &self,
        archive: &Path,
        name: &str,
        password: Option<String>,
    ) -> anyhow::Result<Option<PathBuf>> {
        if is_program(name) {
            bail!("This is a program. Extract it to run it");
        }
        let dir = self.root.join(self.made.fetch_add(1, Relaxed).to_string());
        let how = How {
            local: true,
            password,
            picked: Some(vec![name.to_owned()]),
            ..How::default()
        };
        let marked = crate::mark::is_from_the_web(archive);
        let out = Arc::new(Mutex::new(None));
        let found = out.clone();
        let on_file = Box::new(move |path: &Path| {
            if marked {
                crate::mark::from_the_web(path);
            }
            *found.lock().unwrap_or_else(|e| e.into_inner()) = Some(path.to_owned());
        });
        let work = Arc::new(Unpacking::start(
            archive.to_owned(),
            dir.clone(),
            how,
            on_file,
        ));
        self.follow(Some(work.clone()));
        let end = loop {
            match work.end() {
                Some(end) => break end,
                None => std::thread::sleep(Duration::from_millis(15)),
            }
        };
        let path = out.lock().unwrap_or_else(|e| e.into_inner()).take();
        match (end, path) {
            (End::Done(_), Some(path)) if path.exists() => {
                only_to_read(&path)?;
                Ok(Some(path))
            }
            (end, _) => {
                let _ = std::fs::remove_dir_all(&dir);
                match end {
                    End::Stopped => Ok(None),
                    End::Failed(why) => bail!(why),
                    End::Done(why) => {
                        bail!(
                            why.into_iter()
                                .next()
                                .unwrap_or("It can't be opened".into())
                        )
                    }
                }
            }
        }
    }

    pub fn stop(&self) {
        self.follow(None);
    }

    fn follow(&self, work: Option<Arc<Unpacking>>) {
        let mut now = self.now.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(before) = std::mem::replace(&mut *now, work) {
            before.stop();
        }
    }

    /// Delete what was taken out. What another program still holds on to goes the next time.
    pub fn clear(&self) {
        self.stop();
        #[cfg(windows)]
        writable(&self.root);
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Nor can it be run.
#[cfg(unix)]
fn only_to_read(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o400))
}

#[cfg(windows)]
fn only_to_read(path: &Path) -> std::io::Result<()> {
    let mut now = std::fs::metadata(path)?.permissions();
    now.set_readonly(true);
    std::fs::set_permissions(path, now)
}

/// Windows keeps what can't be written to from being deleted.
#[cfg(windows)]
#[expect(clippy::permissions_set_readonly_false)]
fn writable(dir: &Path) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        match e.metadata() {
            Ok(m) if m.is_dir() => writable(&e.path()),
            Ok(m) => {
                let mut now = m.permissions();
                now.set_readonly(false);
                let _ = std::fs::set_permissions(e.path(), now);
            }
            Err(_) => {}
        }
    }
}
