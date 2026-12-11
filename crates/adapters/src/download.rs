//! Downloading a large file (the Lichess puzzle database, about 311 MB) over one
//! connection, resumable: the bytes go to a `.part` file, the server's ETag to `.part.etag`,
//! and a later call continues with `Range` / `If-Range`. If the file changed on the server in
//! between, it starts again from the beginning.
//!
//! This client is separate from the API client's one-request-at-a-time lock, so a sync is not
//! blocked for minutes; it is still one connection, to the database host, with our User-Agent.

use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    ops::ControlFlow,
    path::{Path, PathBuf},
    time::Duration,
};

use crate::http::{USER_AGENT, tls};

/// The file on the server, as its headers describe it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RemoteFile {
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub size: Option<u64>,
}

/// How a download ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fetched {
    /// The whole file is in the `.part` file.
    Complete(RemoteFile),
    /// Stopped by the caller; a later call continues.
    Stopped,
}

pub struct Downloader {
    agent: ureq::Agent,
}

impl Default for Downloader {
    fn default() -> Self {
        Self::new()
    }
}

fn header(response: &ureq::http::Response<ureq::Body>, name: &str) -> Option<String> {
    response.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_owned)
}

fn etag_file(part: &Path) -> PathBuf {
    let mut name = part.as_os_str().to_owned();
    name.push(".etag");
    PathBuf::from(name)
}

impl Downloader {
    pub fn new() -> Self {
        let agent = ureq::Agent::config_builder()
            .tls_config(tls())
            .timeout_connect(Some(Duration::from_secs(20)))
            // A big file streams for minutes: give up only when the server stays silent.
            .timeout_per_read(Some(Duration::from_secs(60)))
            .http_status_as_error(false)
            .build()
            .into();
        Self { agent }
    }

    /// The file's ETag, date and size, without downloading it.
    pub fn head(&self, url: &str) -> Result<RemoteFile, String> {
        let response = self.agent.head(url).header("User-Agent", USER_AGENT).call().map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        if status != 200 {
            return Err(format!("the server answered {status}"));
        }
        Ok(RemoteFile {
            etag: header(&response, "etag"),
            last_modified: header(&response, "last-modified"),
            size: header(&response, "content-length").and_then(|v| v.parse().ok()),
        })
    }

    /// Downloads `url` into `part`, continuing what an earlier call left there.
    /// `on_progress(done, total)` is called as bytes arrive; breaking stops the download.
    pub fn fetch(&self, url: &str, part: &Path, on_progress: &mut dyn FnMut(u64, Option<u64>) -> ControlFlow<()>) -> Result<Fetched, String> {
        let etag_path = etag_file(part);
        for _ in 0..2 {
            let have = std::fs::metadata(part).map(|m| m.len()).unwrap_or(0);
            let known = std::fs::read_to_string(&etag_path).ok();
            let mut request = self.agent.get(url).header("User-Agent", USER_AGENT);
            let resume = have > 0 && known.is_some();
            if let (true, Some(etag)) = (resume, &known) {
                request = request.header("Range", &format!("bytes={have}-")).header("If-Range", etag.as_str());
            }
            let mut response = request.call().map_err(|e| e.to_string())?;
            let status = response.status().as_u16();
            let length: Option<u64> = header(&response, "content-length").and_then(|v| v.parse().ok());
            let (mut file, start) = match status {
                206 if resume => (OpenOptions::new().append(true).open(part).map_err(|e| e.to_string())?, have),
                200 => {
                    let file = File::create(part).map_err(|e| e.to_string())?;
                    match header(&response, "etag") {
                        Some(etag) => std::fs::write(&etag_path, etag).map_err(|e| e.to_string())?,
                        None => {
                            let _ = std::fs::remove_file(&etag_path);
                        }
                    }
                    (file, 0)
                }
                // Nothing left to fetch: the file is already complete (an import failed after it).
                416 if resume && header(&response, "content-range").and_then(|r| r.rsplit('/').next().and_then(|n| n.parse::<u64>().ok())) == Some(have) => {
                    let _ = on_progress(have, Some(have));
                    return Ok(Fetched::Complete(RemoteFile { etag: known, last_modified: header(&response, "last-modified"), size: Some(have) }));
                }
                // The range no longer fits the file: start again once.
                416 => {
                    let _ = std::fs::remove_file(part);
                    let _ = std::fs::remove_file(&etag_path);
                    continue;
                }
                _ => return Err(format!("the server answered {status}")),
            };
            let total = length.map(|l| start + l);
            let mut done = start;
            let mut reader = response.body_mut().with_config().limit(u64::MAX).reader();
            let mut buf = vec![0u8; 256 * 1024];
            loop {
                if on_progress(done, total).is_break() {
                    file.flush().map_err(|e| e.to_string())?;
                    return Ok(Fetched::Stopped);
                }
                let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
                file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                done += n as u64;
            }
            file.flush().map_err(|e| e.to_string())?;
            if total.is_some_and(|t| t != done) {
                return Err(format!("the download ended early ({done} of {} bytes)", total.unwrap_or(0)));
            }
            let _ = on_progress(done, Some(done));
            return Ok(Fetched::Complete(RemoteFile {
                etag: std::fs::read_to_string(&etag_path).ok(),
                last_modified: header(&response, "last-modified"),
                size: Some(done),
            }));
        }
        Err("the server did not accept the download".into())
    }

    /// Removes a partial download.
    pub fn discard(part: &Path) {
        let _ = std::fs::remove_file(part);
        let _ = std::fs::remove_file(etag_file(part));
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
        sync::{Arc, Mutex},
    };

    use super::*;

    /// A tiny HTTP server for one file with Range / If-Range, enough for these tests.
    fn serve(data: Arc<Mutex<(Vec<u8>, String)>>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/db.csv.zst", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let head = line.starts_with("HEAD");
                let (mut range, mut if_range) = (None, None);
                loop {
                    let mut h = String::new();
                    reader.read_line(&mut h).unwrap();
                    let h = h.trim_end();
                    if h.is_empty() {
                        break;
                    }
                    let (k, v) = h.split_once(": ").unwrap_or((h, ""));
                    match k.to_ascii_lowercase().as_str() {
                        "range" => range = v.strip_prefix("bytes=").and_then(|r| r.strip_suffix('-')).and_then(|r| r.parse::<usize>().ok()),
                        "if-range" => if_range = Some(v.to_owned()),
                        _ => {}
                    }
                }
                let (bytes, etag) = data.lock().unwrap().clone();
                let from = match (range, if_range) {
                    (Some(r), Some(e)) if e == etag => Some(r),
                    _ => None,
                };
                if from.is_some_and(|f| f >= bytes.len()) {
                    let _ = write!(stream, "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", bytes.len());
                    continue;
                }
                let body = &bytes[from.unwrap_or(0)..];
                let status = if from.is_some() { "206 Partial Content" } else { "200 OK" };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nETag: {etag}\r\nLast-Modified: Tue, 01 Dec 2026 20:55:29 GMT\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                if !head {
                    let _ = stream.write_all(body);
                }
            }
        });
        url
    }

    /// The real file: `LUFT_LICHESS_PART=/path/to/file.part cargo test -p luft-adapters real_download -- --ignored`.
    #[test]
    #[ignore]
    fn real_download() {
        let part = PathBuf::from(std::env::var("LUFT_LICHESS_PART").expect("LUFT_LICHESS_PART"));
        let started = std::time::Instant::now();
        let mut last = 0;
        let done = Downloader::new()
            .fetch(luft_core::puzzle::lichess::DATABASE_URL, &part, &mut |done, total| {
                if done - last > 50 << 20 {
                    last = done;
                    eprintln!("{} of {:?} MB", done >> 20, total.map(|t| t >> 20));
                }
                ControlFlow::Continue(())
            })
            .unwrap();
        eprintln!("{done:?} in {} s", started.elapsed().as_secs());
    }

    fn bytes(n: usize, seed: u8) -> Vec<u8> {
        (0..n).map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed)).collect()
    }

    #[test]
    fn resumes_where_it_stopped() {
        let data = Arc::new(Mutex::new((bytes(2_000_000, 7), "\"v1\"".to_string())));
        let url = serve(data.clone());
        let dir = tempfile::tempdir().unwrap();
        let part = dir.path().join("db.part");
        let d = Downloader::new();
        assert_eq!(d.head(&url).unwrap(), RemoteFile { etag: Some("\"v1\"".into()), last_modified: Some("Tue, 01 Dec 2026 20:55:29 GMT".into()), size: Some(2_000_000) });
        // Stop after the first chunks.
        let stopped = d.fetch(&url, &part, &mut |done, _| if done > 500_000 { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }).unwrap();
        assert_eq!(stopped, Fetched::Stopped);
        let had = std::fs::metadata(&part).unwrap().len();
        assert!(had > 500_000 && had < 2_000_000, "{had}");
        // Continue: the first progress call starts where it stopped.
        let mut first = None;
        let done = d
            .fetch(&url, &part, &mut |done, _| {
                first.get_or_insert(done);
                ControlFlow::Continue(())
            })
            .unwrap();
        assert_eq!(first, Some(had));
        assert!(matches!(done, Fetched::Complete(RemoteFile { size: Some(2_000_000), .. })));
        assert_eq!(std::fs::read(&part).unwrap(), data.lock().unwrap().0);
        // Asked again (the import failed): nothing is fetched twice.
        let mut calls = 0;
        let again = d
            .fetch(&url, &part, &mut |_, _| {
                calls += 1;
                ControlFlow::Continue(())
            })
            .unwrap();
        assert!(matches!(again, Fetched::Complete(RemoteFile { size: Some(2_000_000), .. })));
        assert_eq!(calls, 1);
    }

    #[test]
    fn starts_again_when_the_file_changed() {
        let data = Arc::new(Mutex::new((bytes(1_000_000, 1), "\"v1\"".to_string())));
        let url = serve(data.clone());
        let dir = tempfile::tempdir().unwrap();
        let part = dir.path().join("db.part");
        let d = Downloader::new();
        d.fetch(&url, &part, &mut |done, _| if done > 300_000 { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }).unwrap();
        *data.lock().unwrap() = (bytes(1_200_000, 2), "\"v2\"".to_string());
        let done = d.fetch(&url, &part, &mut |_, _| ControlFlow::Continue(())).unwrap();
        assert!(matches!(done, Fetched::Complete(RemoteFile { etag: Some(ref e), .. }) if e == "\"v2\""));
        assert_eq!(std::fs::read(&part).unwrap(), data.lock().unwrap().0);
        Downloader::discard(&part);
        assert!(!part.exists());
    }
}
