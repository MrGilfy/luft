//! Windows: Luft's log file.
//!
//! Release builds on Windows have no console (`windows_subsystem = "windows"`), so everything
//! Luft writes with `eprintln!` (and the message of a panic) would be lost. At startup the
//! process's stderr is pointed at `luft.log` in the data folder
//! (`%LOCALAPPDATA%\io.github.mrgilfy.luft`); the previous run's log is kept as `luft.old.log`.
//! Only what Luft already logs goes there: host names, never URLs or page content (rule 2).

use std::{
    fs::{self, File},
    os::windows::io::IntoRawHandle,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use windows_sys::Win32::System::Console::{STD_ERROR_HANDLE, SetStdHandle};

pub fn start(dir: &Path) {
    let path = dir.join("luft.log");
    let _ = fs::create_dir_all(dir);
    let _ = fs::rename(&path, dir.join("luft.old.log"));
    let Ok(file) = File::create(&path) else {
        return;
    };
    // The handle stays open for the life of the process; Rust's stderr looks it up on every
    // write, so all later `eprintln!` land in the file.
    let handle = file.into_raw_handle();
    // SAFETY: a valid file handle that we own and never close.
    if unsafe { SetStdHandle(STD_ERROR_HANDLE, handle) } == 0 {
        return;
    }
    eprintln!(
        "Luft {} ({}), started {} UTC",
        env!("CARGO_PKG_VERSION"),
        if cfg!(feature = "rule2-selftest") { "rule 2 self-test" } else { "release" },
        utc_now()
    );
    match wry::webview_version() {
        Ok(version) => eprintln!("WebView2 runtime {version}"),
        Err(err) => eprintln!("WebView2 runtime not found: {err}"),
    }
}

/// `YYYY-MM-DD HH:MM:SS` in UTC, without a date crate (days to civil date: H. Hinnant).
fn utc_now() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}
