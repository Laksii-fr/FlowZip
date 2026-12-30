//! Queues of downloads, and what is done once downloads are. A queue goes at its own pace, beside
//! the downloads that are in none.

use std::io;
use std::process::Command;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::settings::Hours;

/// How long the user has to stop the computer from being turned off.
pub const NOTICE: Duration = Duration::from_secs(60);
/// The most of a queue's downloads that run at once, however it is set.
const MOST: usize = 20;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Queue {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub mode: Mode,
    /// Its downloads start as it is their turn. It stops by itself once there are no more.
    #[serde(default)]
    pub running: bool,
    /// Done once, when it has come to its end.
    #[serde(default)]
    pub then: Then,
    /// It starts at the first of these hours by itself, and stops at the last.
    #[serde(default)]
    pub hours: Option<Hours>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// One by one, in the order they were added.
    #[default]
    One,
    /// All at once.
    All,
}

impl Mode {
    pub fn at_once(self) -> usize {
        match self {
            Mode::One => 1,
            Mode::All => MOST,
        }
    }
}

/// What is done once a download, or a queue, is done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Then {
    #[default]
    Nothing,
    /// Open what was downloaded.
    Open,
    /// Show it in its folder.
    Folder,
    /// Close FlowZip. This and the rest wait until nothing else is downloading.
    Quit,
    Sleep,
    Restart,
    Shutdown,
}

impl Then {
    /// Only of what was downloaded, so no other download is in its way.
    pub fn is_for_the_file(self) -> bool {
        matches!(self, Then::Open | Then::Folder)
    }
}

/// Have the computer sleep, restart or shut down. Programs with unsaved work may still refuse.
pub fn power(what: Then) -> io::Result<()> {
    let words: &[&str] = if cfg!(windows) {
        match what {
            Then::Sleep => &[
                "powershell.exe",
                "-NoProfile",
                "-Command",
                "Add-Type -AssemblyName System.Windows.Forms; \
                 [void][System.Windows.Forms.Application]::SetSuspendState('Suspend', $false, $false)",
            ],
            // Without a wait: with one, Windows closes programs that have unsaved work.
            Then::Restart => &["shutdown.exe", "/r", "/t", "0"],
            Then::Shutdown => &["shutdown.exe", "/s", "/t", "0"],
            _ => return Ok(()),
        }
    } else if cfg!(target_os = "macos") {
        match what {
            Then::Sleep => &["/usr/bin/pmset", "sleepnow"],
            Then::Restart => &[
                "/usr/bin/osascript",
                "-e",
                "tell application \"System Events\" to restart",
            ],
            Then::Shutdown => &[
                "/usr/bin/osascript",
                "-e",
                "tell application \"System Events\" to shut down",
            ],
            _ => return Ok(()),
        }
    } else {
        match what {
            Then::Sleep => &["systemctl", "suspend"],
            Then::Restart => &["systemctl", "reboot"],
            Then::Shutdown => &["systemctl", "poweroff"],
            _ => return Ok(()),
        }
    };
    let mut command = Command::new(words[0]);
    command.args(&words[1..]);
    #[cfg(windows)]
    {
        const NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(&mut command, NO_WINDOW);
    }
    let out = command.output()?;
    match out.status.success() {
        true => Ok(()),
        false => Err(io::Error::other(
            String::from_utf8_lossy(&out.stderr).trim().to_owned(),
        )),
    }
}
