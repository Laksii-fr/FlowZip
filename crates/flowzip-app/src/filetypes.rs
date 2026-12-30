// The types of archives as Windows' File Explorer shows them: the name of the type's key and of its
// icon (`icons/files`), what it is called, the icon's number in the program, and how its files' names
// end. `build.rs` reads this too. The numbers come after the program's own icon (32512), which has to
// stay the first.
pub const FILE_TYPES: [(&str, &str, u16, &[&str]); 8] = [
    ("zip", "ZIP archive", 32602, &["zip"]),
    ("rar", "RAR archive", 32603, &["rar"]),
    ("7z", "7z archive", 32604, &["7z"]),
    ("tar", "TAR archive", 32605, &["tar"]),
    ("gz", "GZ archive", 32606, &["gz", "tgz"]),
    ("xz", "XZ archive", 32607, &["xz", "txz"]),
    ("bz2", "BZ2 archive", 32608, &["bz2", "tbz2"]),
    ("zst", "ZST archive", 32609, &["zst", "tzst"]),
];
/// Any archive's: for who chose FlowZip before the types had their own.
#[cfg_attr(not(windows), allow(dead_code))]
pub const ARCHIVE_ICON: u16 = 32601;
#[cfg_attr(not(windows), allow(dead_code))]
pub const TORRENT_ICON: u16 = 32610;
#[cfg_attr(not(windows), allow(dead_code))]
pub const VIDEO_ICON: u16 = 32611;
#[cfg_attr(not(windows), allow(dead_code))]
pub const MUSIC_ICON: u16 = 32612;
