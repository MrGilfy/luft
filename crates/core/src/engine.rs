//! Finding and identifying a UCI engine (Stockfish).
//!
//! Stockfish is never compiled in (docs/fair-play.md); it runs as a separate
//! program and we talk to it via UCI. On Linux it comes from the system package and is found
//! on `PATH` (in the Flatpak, Luft's own on `/app/bin`); on Windows the installer puts the
//! official build next to `luft.exe`. Otherwise the user chooses the file.

use std::{
    env,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use serde::Serialize;

/// Program names searched on `PATH`, in order.
pub const ENGINE_NAMES: &[&str] = &["stockfish"];

/// Distribution paths that are not always on `PATH` (Debian/Ubuntu put games into
/// `/usr/games`).
#[cfg(unix)]
const EXTRA_DIRS: &[&str] = &["/usr/games", "/usr/local/games"];
#[cfg(not(unix))]
const EXTRA_DIRS: &[&str] = &[];

/// How long an engine may take to answer `uci` with `uciok`.
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

/// What the engine reported about itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EngineInfo {
    pub path: PathBuf,
    /// `id name`, e.g. "Stockfish 17.1".
    pub name: String,
    /// `id author`.
    pub author: Option<String>,
    /// Upper limit of the `Threads` option.
    pub max_threads: Option<u32>,
    /// Upper limit of the `Hash` option, in MB.
    pub max_hash_mb: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(tag = "kind", content = "detail", rename_all = "kebab-case")]
pub enum EngineError {
    #[error("no engine found")]
    NotFound,
    #[error("could not start the engine: {0}")]
    Start(String),
    #[error("the program did not answer like a UCI engine")]
    NotUci,
    #[error("the engine did not answer in time")]
    Timeout,
}

/// Runs inside a Flatpak sandbox (where Luft ships its own Stockfish).
pub fn in_flatpak() -> bool {
    env::var_os("FLATPAK_ID").is_some() || Path::new("/.flatpak-info").exists()
}

/// How Luft is installed, which decides where the engine comes from and so how the hints read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Install {
    /// A Linux package or a build: Stockfish from the distribution.
    Linux,
    /// The Flatpak, which ships Stockfish.
    Flatpak,
    /// The Windows installer, which ships Stockfish next to `luft.exe`.
    Windows,
}

pub fn install() -> Install {
    if cfg!(windows) {
        Install::Windows
    } else if in_flatpak() {
        Install::Flatpak
    } else {
        Install::Linux
    }
}

/// Looks for an engine: on Windows first next to the app's own program (the one the installer
/// ships), then on `PATH` and in a few distribution directories.
pub fn find() -> Option<PathBuf> {
    let path_dirs = env::var_os("PATH").map(|p| env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    let dirs = bundled_dir().into_iter().chain(path_dirs).chain(EXTRA_DIRS.iter().map(PathBuf::from));
    find_in(dirs, ENGINE_NAMES)
}

/// The folder of the app's own program, where the Windows installer puts `stockfish.exe`.
#[cfg(windows)]
fn bundled_dir() -> Option<PathBuf> {
    env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

/// Linux finds the bundled engine on `PATH` (`/app/bin` in the Flatpak).
#[cfg(not(windows))]
fn bundled_dir() -> Option<PathBuf> {
    None
}

/// Windows: an engine is a console program, and started from a GUI program it would open a
/// console window of its own; `CREATE_NO_WINDOW` prevents that. `low_priority` also lowers its
/// priority class, so the analysis never slows the computer down.
#[cfg(windows)]
pub(crate) fn windows_flags(command: &mut Command, low_priority: bool) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
    command.creation_flags(CREATE_NO_WINDOW | if low_priority { BELOW_NORMAL_PRIORITY_CLASS } else { 0 });
}

/// First executable file named one of `names` in `dirs`.
pub fn find_in(dirs: impl IntoIterator<Item = PathBuf>, names: &[&str]) -> Option<PathBuf> {
    let dirs: Vec<PathBuf> = dirs.into_iter().collect();
    names.iter().find_map(|name| {
        dirs.iter().find_map(|dir| {
            let candidate = dir.join(executable_name(name));
            is_executable(&candidate).then_some(candidate)
        })
    })
}

fn executable_name(name: &str) -> String {
    if cfg!(windows) { format!("{name}.exe") } else { name.to_owned() }
}

fn is_executable(path: &Path) -> bool {
    let Ok(meta) = path.metadata() else { return false };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        path.extension() == Some(std::ffi::OsStr::new("exe"))
    }
}

/// Starts the engine, sends `uci`, collects the identification until `uciok` and quits it.
pub fn probe(path: &Path, timeout: Duration) -> Result<EngineInfo, EngineError> {
    let mut command = Command::new(path);
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    windows_flags(&mut command, false);
    let mut child = command
        .spawn()
        .map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => EngineError::NotFound,
            _ => EngineError::Start(err.to_string()),
        })?;
    let result = talk(&mut child, path, timeout);
    // `quit` was sent on success; make sure nothing keeps running in any case.
    let _ = child.kill();
    let _ = child.wait();
    result
}

fn talk(child: &mut Child, path: &Path, timeout: Duration) -> Result<EngineInfo, EngineError> {
    let mut stdin = child.stdin.take().ok_or(EngineError::NotUci)?;
    let stdout = child.stdout.take().ok_or(EngineError::NotUci)?;

    // Read on a separate thread so a silent program cannot block us beyond the timeout.
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });

    writeln!(stdin, "uci").map_err(|_| EngineError::NotUci)?;
    stdin.flush().map_err(|_| EngineError::NotUci)?;

    let deadline = Instant::now() + timeout;
    let mut lines = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(line) if line.trim() == "uciok" => break,
            Ok(line) => lines.push(line),
            Err(mpsc::RecvTimeoutError::Timeout) => return Err(EngineError::Timeout),
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(EngineError::NotUci),
        }
    }
    let _ = writeln!(stdin, "quit");
    let _ = stdin.flush();

    parse_uci(path, &lines).ok_or(EngineError::NotUci)
}

/// Parses the lines an engine sends before `uciok`. `None` without an `id name`.
pub fn parse_uci(path: &Path, lines: &[String]) -> Option<EngineInfo> {
    let mut name = None;
    let mut author = None;
    let mut max_threads = None;
    let mut max_hash_mb = None;
    for line in lines {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("id name ") {
            name = Some(rest.trim().to_owned());
        } else if let Some(rest) = line.strip_prefix("id author ") {
            author = Some(rest.trim().to_owned());
        } else if let Some(rest) = line.strip_prefix("option name ") {
            match option_name(rest) {
                Some("Threads") => max_threads = option_max(rest),
                Some("Hash") => max_hash_mb = option_max(rest),
                _ => {}
            }
        }
    }
    Some(EngineInfo { path: path.to_owned(), name: name?, author, max_threads, max_hash_mb })
}

/// `option name <name> type ...`: the name may contain spaces, it ends at ` type `.
fn option_name(rest: &str) -> Option<&str> {
    rest.split_once(" type ").map(|(name, _)| name.trim())
}

fn option_max(rest: &str) -> Option<u32> {
    let mut words = rest.split_whitespace();
    while let Some(word) = words.next() {
        if word == "max" {
            return words.next()?.parse().ok();
        }
    }
    None
}

/// Tests run in parallel: a program started while another test still has its script open for
/// writing inherits that descriptor until its `exec`, and starting the script then fails with
/// "Text file busy". Test scripts are written under the write lock, tests start programs under
/// the read lock.
#[cfg(test)]
pub(crate) static TEST_SPAWN: std::sync::RwLock<()> = std::sync::RwLock::new(());

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
    }

    /// The UI maps these kinds to messages (app/src/lib/ipc.ts, `EngineErrorKind`).
    #[test]
    fn error_kinds_match_the_ui() {
        let kinds: Vec<String> =
            [EngineError::NotFound, EngineError::Start(String::new()), EngineError::NotUci, EngineError::Timeout]
                .iter()
                .map(|e| serde_json::to_value(e).unwrap()["kind"].as_str().unwrap().to_owned())
                .collect();
        assert_eq!(kinds, ["not-found", "start", "not-uci", "timeout"]);
    }

    #[test]
    fn parses_stockfish_identification() {
        let out = lines(
            "Stockfish 17.1 by the Stockfish developers (see AUTHORS file)\n\
             id name Stockfish 17.1\n\
             id author the Stockfish developers (see AUTHORS file)\n\
             \n\
             option name Debug Log File type string default <empty>\n\
             option name NumaPolicy type string default auto\n\
             option name Threads type spin default 1 min 1 max 1024\n\
             option name Hash type spin default 16 min 1 max 33554432\n\
             option name Clear Hash type button\n\
             option name MultiPV type spin default 1 min 1 max 256\n",
        );
        let info = parse_uci(Path::new("/usr/bin/stockfish"), &out).unwrap();
        assert_eq!(info.name, "Stockfish 17.1");
        assert_eq!(info.author.as_deref(), Some("the Stockfish developers (see AUTHORS file)"));
        assert_eq!(info.max_threads, Some(1024));
        assert_eq!(info.max_hash_mb, Some(33554432));
    }

    #[test]
    fn without_id_name_it_is_not_an_engine() {
        assert_eq!(parse_uci(Path::new("x"), &lines("hello\noption name Hash type spin max 4")), None);
    }

    #[test]
    fn option_names_with_spaces_do_not_confuse_limits() {
        let out = lines("id name E\noption name Hash Size Hint type spin default 1 min 1 max 7\noption name Hash type spin default 16 min 1 max 512");
        assert_eq!(parse_uci(Path::new("e"), &out).unwrap().max_hash_mb, Some(512));
    }

    #[cfg(unix)]
    mod process {
        use std::{fs, os::unix::fs::PermissionsExt};

        use super::super::*;

        fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
            let _writing = TEST_SPAWN.write().unwrap_or_else(|e| e.into_inner());
            let path = dir.join(name);
            fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            path
        }

        fn run(exe: &Path, timeout: Duration) -> Result<EngineInfo, EngineError> {
            let _starting = TEST_SPAWN.read().unwrap_or_else(|e| e.into_inner());
            probe(exe, timeout)
        }

        /// A tiny fake engine: answers `uci` like Stockfish and exits on `quit`.
        const FAKE_ENGINE: &str = r#"while read line; do
  case "$line" in
    uci) echo "id name Fakefish 1"; echo "option name Threads type spin default 1 min 1 max 8"; echo "uciok" ;;
    quit) exit 0 ;;
  esac
done"#;

        #[test]
        fn finds_only_executables_in_order() {
            let a = tempfile::tempdir().unwrap();
            let b = tempfile::tempdir().unwrap();
            fs::write(a.path().join("stockfish"), "not executable").unwrap();
            let exe = script(b.path(), "stockfish", "exit 0");
            let dirs = [PathBuf::from("/nonexistent"), a.path().into(), b.path().into()];
            assert_eq!(find_in(dirs, ENGINE_NAMES), Some(exe));
            assert_eq!(find_in([a.path().to_path_buf()], ENGINE_NAMES), None);
        }

        #[test]
        fn probes_a_uci_engine() {
            let dir = tempfile::tempdir().unwrap();
            let exe = script(dir.path(), "fakefish", FAKE_ENGINE);
            let info = run(&exe, PROBE_TIMEOUT).unwrap();
            assert_eq!(info.name, "Fakefish 1");
            assert_eq!(info.max_threads, Some(8));
            assert_eq!(info.path, exe);
        }

        #[test]
        fn a_program_that_is_no_engine_is_rejected() {
            let dir = tempfile::tempdir().unwrap();
            let exe = script(dir.path(), "echo-only", "echo hello");
            assert_eq!(run(&exe, PROBE_TIMEOUT), Err(EngineError::NotUci));
        }

        #[test]
        fn a_silent_program_times_out() {
            let dir = tempfile::tempdir().unwrap();
            let exe = script(dir.path(), "silent", "exec sleep 30");
            let started = Instant::now();
            assert_eq!(run(&exe, Duration::from_millis(300)), Err(EngineError::Timeout));
            assert!(started.elapsed() < Duration::from_secs(5));
        }

        #[test]
        fn a_missing_file_is_not_found() {
            assert_eq!(run(Path::new("/nonexistent/stockfish"), PROBE_TIMEOUT), Err(EngineError::NotFound));
        }
    }
}
