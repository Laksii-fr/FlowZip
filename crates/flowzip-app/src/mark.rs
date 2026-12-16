//! Files from the internet marked as such, so that the system asks before it runs one.

use std::path::Path;

/// Mark `path` as downloaded. A file system that keeps no marks is no reason to fail.
#[cfg(target_os = "macos")]
pub fn from_the_web(path: &Path) {
    let since = std::time::SystemTime::now().duration_since(std::time::SystemTime::UNIX_EPOCH);
    let mark = format!("0081;{:x};FlowZip;", since.unwrap_or_default().as_secs());
    let _ = xattr::set(path, "com.apple.quarantine", mark.as_bytes());
}

/// Whether `path` has such a mark.
#[cfg(target_os = "macos")]
pub fn is_from_the_web(path: &Path) -> bool {
    matches!(xattr::get(path, "com.apple.quarantine"), Ok(Some(_)))
}

#[cfg(windows)]
pub fn is_from_the_web(path: &Path) -> bool {
    let mut stream = path.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    let mark = std::fs::read_to_string(stream).unwrap_or_default();
    mark.contains("ZoneId=3") || mark.contains("ZoneId=4")
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn is_from_the_web(_: &Path) -> bool {
    false
}

#[cfg(windows)]
pub fn from_the_web(path: &Path) {
    let mut stream = path.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    let _ = std::fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n");
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn from_the_web(_: &Path) {}
