//! Telling the makers that something is wrong. FlowZip sends nothing itself: it opens the page for a new
//! issue on GitHub with what the user wrote, and it is sent there, or not.

const ISSUES: &str = "https://github.com/Laksii-fr/FlowZip/issues/new";
/// GitHub refuses addresses that are much longer.
const LONGEST: usize = 7000;

/// What is good to know about this computer and nobody's secret: FlowZip's version and the system's.
#[tauri::command]
pub async fn report_facts() -> String {
    let version = env!("CARGO_PKG_VERSION");
    format!(
        "FlowZip {version} on {} ({})",
        system(),
        std::env::consts::ARCH
    )
}

#[cfg(windows)]
fn system() -> String {
    let key = windows_registry::LOCAL_MACHINE.open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let Ok(key) = key else {
        return "Windows".into();
    };
    let build = key.get_string("CurrentBuildNumber").unwrap_or_default();
    let of = key.get_string("DisplayVersion").unwrap_or_default();
    // Windows 11 still calls itself 10 there.
    let name = match build.parse::<u32>() {
        Ok(n) if n >= 22000 => "Windows 11",
        _ => "Windows 10",
    };
    format!("{name} {of}, build {build}")
}

#[cfg(target_os = "macos")]
fn system() -> String {
    let said = std::process::Command::new("/usr/bin/sw_vers")
        .arg("-productVersion")
        .output();
    let said = said.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned());
    format!("macOS {}", said.unwrap_or_default())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn system() -> String {
    let said = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let name = said.lines().find_map(|l| l.strip_prefix("PRETTY_NAME="));
    name.map_or("Linux".into(), |n| n.trim_matches('"').to_owned())
}

/// The address of a new issue that says `text` under `title`; what is too long for it is left out.
fn address(title: &str, text: &str) -> String {
    let mut text = text.to_owned();
    loop {
        let all = [("title", title), ("body", &text)];
        let url = url::Url::parse_with_params(ISSUES, all).map_or(ISSUES.into(), String::from);
        if url.len() <= LONGEST || text.is_empty() {
            return url;
        }
        let keep = text.chars().count() * 9 / 10;
        text = text.chars().take(keep).collect();
    }
}

/// Open the page for a new issue.
#[tauri::command]
pub fn report(title: String, text: String) -> Result<(), String> {
    let title: String = title.chars().take(120).collect();
    tauri_plugin_opener::open_url(address(&title, &text), None::<&str>).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_issue_says_what_was_written_and_its_address_is_never_too_long() {
        let url = url::Url::parse(&address("It's & broken", "one\ntwo #3")).unwrap();
        let said: Vec<_> = url.query_pairs().into_owned().collect();
        assert_eq!(said[0], ("title".into(), "It's & broken".into()));
        assert_eq!(said[1], ("body".into(), "one\ntwo #3".into()));
        let long = address("t", &"हि\n".repeat(4000));
        assert!(
            long.len() <= LONGEST && long.len() > LONGEST / 2,
            "{}",
            long.len()
        );
    }

    #[test]
    fn the_system_says_what_it_is() {
        assert!(system().len() > 5, "{}", system());
    }
}
