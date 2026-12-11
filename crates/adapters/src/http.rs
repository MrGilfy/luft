//! The real HTTP client (ureq, blocking).

use std::{
    io::{BufRead, BufReader},
    ops::ControlFlow,
    sync::{Arc, Mutex},
    time::Duration,
};

use luft_core::adapter::{Http, HttpResponse};

/// Identifies the app to the platforms, as both APIs ask for: name, version and where to find
/// the project. No personal data.
pub const USER_AGENT: &str = concat!("Luft/", env!("CARGO_PKG_VERSION"), " (+https://github.com/MrGilfy/luft)");

/// Blocking client. A lock around each request guarantees that the app never sends requests
/// in parallel, even if several parts of the UI ask at once.
pub struct UreqHttp {
    agent: ureq::Agent,
    one_at_a_time: Mutex<()>,
}

impl UreqHttp {
    pub fn new() -> Self {
        let agent = ureq::Agent::config_builder()
            .tls_config(tls())
            .timeout_global(Some(Duration::from_secs(20)))
            // 404 and 429 are answers, not transport errors.
            .http_status_as_error(false)
            .build()
            .into();
        Self { agent, one_at_a_time: Mutex::new(()) }
    }
}

impl Default for UreqHttp {
    fn default() -> Self {
        Self::new()
    }
}

/// TLS against the system's trust store, with ring as the crypto provider.
pub(crate) fn tls() -> ureq::tls::TlsConfig {
    ureq::tls::TlsConfig::builder()
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build()
}

/// Largest JSON answer we read (a chess.com month of a very active player is a few MB).
const MAX_BODY: u64 = 64 * 1024 * 1024;

impl Http for UreqHttp {
    fn get_conditional(&self, url: &str, accept: &str, if_none_match: Option<&str>) -> Result<HttpResponse, String> {
        let _guard = self.one_at_a_time.lock().map_err(|e| e.to_string())?;
        let mut request = self.agent.get(url).header("User-Agent", USER_AGENT).header("Accept", accept);
        if let Some(etag) = if_none_match {
            request = request.header("If-None-Match", etag);
        }
        let mut response = request.call().map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let etag = response.headers().get("etag").and_then(|v| v.to_str().ok()).map(str::to_owned);
        let body = response.body_mut().with_config().limit(MAX_BODY).read_to_string().map_err(|e| e.to_string())?;
        Ok(HttpResponse { status, body, etag })
    }

    fn get_lines(
        &self,
        url: &str,
        accept: &str,
        on_line: &mut dyn FnMut(&str) -> ControlFlow<()>,
    ) -> Result<u16, String> {
        let _guard = self.one_at_a_time.lock().map_err(|e| e.to_string())?;
        // A long export streams for minutes: no overall limit, but give up if the server
        // stays silent for a minute.
        let response = self
            .agent
            .get(url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", accept)
            .config()
            .timeout_global(None)
            .timeout_per_read(Some(Duration::from_secs(60)))
            .build()
            .call()
            .map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        if status != 200 {
            return Ok(status);
        }
        let reader = BufReader::new(response.into_body().into_with_config().limit(u64::MAX).reader());
        for line in reader.lines() {
            let line = line.map_err(|e| e.to_string())?;
            if !line.trim().is_empty() && on_line(&line).is_break() {
                break;
            }
        }
        Ok(status)
    }
}
