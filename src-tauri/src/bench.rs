//! An optional, bounded speed test: the same small download fetched directly
//! and through TRustDPI, a few times each, from a test server named up front
//! (Cloudflare's speed test). Started only by the user; nothing runs in the
//! background. Reports what was measured (setup time to the first byte,
//! throughput, bytes used) and how; no "x% faster" claims.

use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The test server; the size is added as `bytes=`.
pub const SERVER: &str = "https://speed.cloudflare.com/__down";
/// Bytes per download, and downloads per route.
pub const BYTES: u64 = 500_000;
pub const SAMPLES: usize = 5;
/// The most any one download may take.
const LIMIT: Duration = Duration::from_secs(15);

pub static CANCEL: AtomicBool = AtomicBool::new(false);
pub static RUNNING: AtomicBool = AtomicBool::new(false);

#[derive(Serialize, Clone, Debug, Default)]
pub struct Route {
    /// Downloads that finished.
    pub ok: usize,
    pub failed: usize,
    /// Time to the first byte of the answer (connection, TLS, request), ms.
    pub setup_median_ms: Option<u32>,
    pub setup_p95_ms: Option<u32>,
    /// Download speed, kilobytes per second.
    pub throughput_median_kbps: Option<u32>,
    pub bytes: u64,
    /// Why downloads failed (distinct reasons).
    pub errors: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Bench {
    pub server: String,
    pub bytes_per_download: u64,
    pub samples: usize,
    pub direct: Route,
    pub trustdpi: Route,
    /// Bytes downloaded in all.
    pub bytes_used: u64,
    pub cancelled: bool,
    /// What this doesn't show.
    pub limitations: Vec<&'static str>,
}

fn pick(sorted: &[u32], q: f64) -> Option<u32> {
    (!sorted.is_empty()).then(|| sorted[((sorted.len() - 1) as f64 * q).round() as usize])
}

/// One download: (setup ms, total ms, bytes), or why not.
async fn once(client: &reqwest::Client, url: &str) -> Result<(u32, u32, u64), String> {
    let start = Instant::now();
    let mut r = client.get(url).send().await.map_err(|e| {
        if e.is_timeout() {
            "no answer in time".to_string()
        } else if e.is_connect() {
            "couldn't connect".to_string()
        } else {
            "the request failed".to_string()
        }
    })?;
    if !r.status().is_success() {
        return Err(format!("HTTP {}", r.status().as_u16()));
    }
    let setup = start.elapsed().as_millis() as u32;
    let mut bytes = 0u64;
    while let Some(chunk) = r.chunk().await.map_err(|_| "the download broke off".to_string())? {
        bytes += chunk.len() as u64;
        // Never more than asked for (and a little HTTP slack).
        if bytes > BYTES + 16 * 1024 {
            return Err("the server sent more than asked for; stopped".into());
        }
        if CANCEL.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
    }
    Ok((setup, start.elapsed().as_millis() as u32, bytes))
}

fn client(proxy_port: Option<u16>) -> Result<reqwest::Client, String> {
    let mut b = reqwest::Client::builder().timeout(LIMIT).user_agent(concat!("Gecit/", env!("CARGO_PKG_VERSION"))).redirect(reqwest::redirect::Policy::none());
    b = match proxy_port {
        Some(port) => b.proxy(reqwest::Proxy::all(format!("http://127.0.0.1:{port}")).map_err(|e| e.to_string())?),
        None => b.no_proxy(),
    };
    b.build().map_err(|e| e.to_string())
}

/// The test, routes taking turns (so a change on the network hits both).
/// Blocking; at most SAMPLES × 2 × LIMIT, usually a few seconds.
pub fn run(port: u16) -> Result<Bench, String> {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("a speed test is already running".into());
    }
    CANCEL.store(false, Ordering::SeqCst);
    let result = (|| {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
        let url = format!("{SERVER}?bytes={BYTES}");
        rt.block_on(async {
            let mut direct: Vec<(u32, u32, u64)> = Vec::new();
            let mut via: Vec<(u32, u32, u64)> = Vec::new();
            let (mut dr, mut tr) = (Route::default(), Route::default());
            for _ in 0..SAMPLES {
                for (proxy, samples, route) in [(None, &mut direct, &mut dr), (Some(port), &mut via, &mut tr)] {
                    if CANCEL.load(Ordering::Relaxed) {
                        break;
                    }
                    // A new client each time: no connection reused, so every
                    // download pays for its own connection and handshake.
                    let c = client(proxy)?;
                    match once(&c, &url).await {
                        Ok(s) => samples.push(s),
                        Err(e) => {
                            route.failed += 1;
                            if !route.errors.contains(&e) {
                                route.errors.push(e);
                            }
                        }
                    }
                }
            }
            let summarize = |samples: &[(u32, u32, u64)], mut r: Route| {
                let mut setup: Vec<u32> = samples.iter().map(|s| s.0).collect();
                setup.sort_unstable();
                let mut speed: Vec<u32> = samples.iter().filter(|s| s.1 > s.0).map(|s| (s.2 as f64 / 1000.0 / ((s.1 - s.0) as f64 / 1000.0)) as u32).collect();
                speed.sort_unstable();
                r.ok = samples.len();
                r.setup_median_ms = pick(&setup, 0.5);
                r.setup_p95_ms = pick(&setup, 0.95);
                r.throughput_median_kbps = pick(&speed, 0.5);
                r.bytes = samples.iter().map(|s| s.2).sum();
                r
            };
            let (d, t) = (summarize(&direct, dr), summarize(&via, tr));
            Ok(Bench {
                server: SERVER.into(),
                bytes_per_download: BYTES,
                samples: SAMPLES,
                bytes_used: d.bytes + t.bytes,
                direct: d,
                trustdpi: t,
                cancelled: CANCEL.load(Ordering::Relaxed),
                limitations: vec![
                    "one test server (Cloudflare), which isn't blocked: it shows TRustDPI's own cost, not how much faster a blocked site gets",
                    "small downloads: setup time weighs more than line speed",
                    "five samples per route: a busy network moves the numbers",
                    "the routes look the name up differently (TRustDPI over DoH, direct through the system's DNS), which shows in the setup time",
                ],
            })
        })
    })();
    RUNNING.store(false, Ordering::SeqCst);
    result
}

#[cfg(test)]
mod tests {
    #[test]
    fn percentiles() {
        assert_eq!(super::pick(&[], 0.5), None);
        assert_eq!(super::pick(&[10, 20, 30, 40, 50], 0.5), Some(30));
        assert_eq!(super::pick(&[10, 20, 30, 40, 50], 0.95), Some(50));
    }
}
