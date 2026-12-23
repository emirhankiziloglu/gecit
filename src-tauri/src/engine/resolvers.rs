//! Which DoH resolvers are asked, in which order, and how each has been
//! doing ("DNS Health Lab").
//!
//! Every real lookup is recorded per resolver (time, or what went wrong);
//! the order follows the record: fastest and most reliable first. The record
//! is local, per network (cleared when the network changes), holds no names
//! that were looked up, and nothing is probed in the background: a
//! measurement runs only when asked for.

use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// Resolvers known to answer the JSON API by address (no DNS needed to reach
/// them), except NextDNS, which is reached by name through the system's DNS.
pub const PRESETS: [(&str, &str); 5] = [
    ("Cloudflare", "https://1.1.1.1/dns-query"),
    ("Cloudflare (2)", "https://1.0.0.1/dns-query"),
    ("Google", "https://8.8.8.8/resolve"),
    ("AdGuard", "https://94.140.14.14/resolve"),
    ("NextDNS", "https://dns.nextdns.io/dns-query"),
];

/// The default set: as TRustDPI always used.
pub fn default_urls() -> Vec<String> {
    PRESETS[..3].iter().map(|(_, u)| u.to_string()).collect()
}

/// Neutral, widely available names a measurement asks for.
pub const TEST_NAMES: [&str; 3] = ["example.com", "wikipedia.org", "github.com"];

/// How many recent results are kept per resolver.
const SAMPLES: usize = 32;

/// One lookup's outcome at one resolver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Answered (an address, or a definite "no such name"), in milliseconds.
    Answered(u32),
    Timeout,
    /// The HTTP request failed (refused, TLS, an error status).
    Http,
    /// The answer wasn't DNS JSON.
    Invalid,
    /// The resolver itself failed (SERVFAIL and the like).
    ServFail,
}

#[derive(Default)]
struct Health {
    samples: VecDeque<Outcome>,
    last: u64,
}

fn active() -> &'static RwLock<Vec<String>> {
    static A: OnceLock<RwLock<Vec<String>>> = OnceLock::new();
    A.get_or_init(|| RwLock::new(default_urls()))
}

fn health() -> &'static Mutex<HashMap<String, Health>> {
    static H: OnceLock<Mutex<HashMap<String, Health>>> = OnceLock::new();
    H.get_or_init(Default::default)
}

/// Falling back to the system's (unencrypted) DNS when DoH is out is allowed.
pub static SYSTEM_FALLBACK: AtomicBool = AtomicBool::new(true);
/// How often that happened on this network.
pub static SYSTEM_FALLBACKS: AtomicU64 = AtomicU64::new(0);

/// The resolvers in use (from the settings). An empty list means the defaults.
pub fn set_active(urls: &[String]) {
    let urls: Vec<String> = urls.iter().filter_map(|u| validate_url(u).ok()).collect();
    *active().write().unwrap_or_else(|e| e.into_inner()) = if urls.is_empty() { default_urls() } else { urls };
}

pub fn active_urls() -> Vec<String> {
    active().read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// A resolver address someone typed: HTTPS, a host, nothing else odd.
pub fn validate_url(input: &str) -> Result<String, String> {
    let s = input.trim();
    if s.len() > 200 {
        return Err("address too long".into());
    }
    let url = reqwest::Url::parse(s).map_err(|_| "not a web address".to_string())?;
    if url.scheme() != "https" {
        return Err("must start with https:// (DNS over HTTPS)".into());
    }
    if url.host_str().map_or(true, str::is_empty) || !url.username().is_empty() || url.password().is_some() {
        return Err("no host, or a user name in it".into());
    }
    // Not this computer (TRustDPI itself, or another local service). A
    // resolver on the home network (a router, a Pi-hole) is fine.
    let host = url.host_str().unwrap_or("").trim_start_matches('[').trim_end_matches(']').trim_end_matches('.').to_ascii_lowercase();
    let this_computer = host == "localhost" || host.ends_with(".localhost") || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback() || ip.is_unspecified());
    if this_computer {
        return Err("it can't be this computer (localhost)".into());
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err("give the address without ?name=… (TRustDPI adds that)".into());
    }
    Ok(url.to_string())
}

pub fn record(url: &str, outcome: Outcome) {
    let mut h = health().lock().unwrap_or_else(|e| e.into_inner());
    let entry = h.entry(url.to_string()).or_default();
    if entry.samples.len() == SAMPLES {
        entry.samples.pop_front();
    }
    entry.samples.push_back(outcome);
    entry.last = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
}

/// Forget every resolver's record (the network changed).
pub fn reset_health() {
    health().lock().unwrap_or_else(|e| e.into_inner()).clear();
    SYSTEM_FALLBACKS.store(0, Ordering::Relaxed);
}

struct Stats {
    median: Option<u32>,
    p95: Option<u32>,
    errors: usize,
    samples: usize,
    last: u64,
    timeouts: usize,
}

fn stats(h: Option<&Health>) -> Stats {
    let Some(h) = h else { return Stats { median: None, p95: None, errors: 0, samples: 0, last: 0, timeouts: 0 } };
    let mut times: Vec<u32> = h.samples.iter().filter_map(|o| if let Outcome::Answered(ms) = o { Some(*ms) } else { None }).collect();
    times.sort_unstable();
    let pick = |q: f64| (!times.is_empty()).then(|| times[((times.len() - 1) as f64 * q).round() as usize]);
    Stats { median: pick(0.5), p95: pick(0.95), errors: h.samples.len() - times.len(), samples: h.samples.len(), last: h.last, timeouts: h.samples.iter().filter(|o| **o == Outcome::Timeout).count() }
}

/// Lower is better: what a lookup is expected to cost. When the first
/// resolver fails, the next is asked after the stagger (400 ms), so a
/// failure costs about that: median + error rate × 400 ms. Untested
/// resolvers sit after good ones and before bad ones.
fn score(s: &Stats) -> u64 {
    match s.median {
        None if s.samples == 0 => 1_500,
        None => 10_000,
        Some(m) => u64::from(m) + (s.errors as u64 * 400) / s.samples.max(1) as u64,
    }
}

/// The active resolvers, best first (ties keep the configured order).
pub fn ordered() -> Vec<String> {
    let urls = active_urls();
    let h = health().lock().unwrap_or_else(|e| e.into_inner());
    let mut scored: Vec<(u64, usize, String)> = urls.into_iter().enumerate().map(|(i, u)| (score(&stats(h.get(&u))), i, u)).collect();
    scored.sort();
    scored.into_iter().map(|(_, _, u)| u).collect()
}

#[derive(Serialize, Clone, Debug)]
pub struct ResolverView {
    pub name: String,
    pub url: String,
    pub preset: bool,
    pub active: bool,
    pub median_ms: Option<u32>,
    pub p95_ms: Option<u32>,
    pub samples: usize,
    pub errors: usize,
    pub timeouts: usize,
    /// When it was last asked (ms since the epoch; 0: not on this network).
    pub last: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct DnsView {
    pub resolvers: Vec<ResolverView>,
    /// The one asked first now, and why.
    pub first: Option<String>,
    pub reason: String,
    pub system_fallback: bool,
    pub system_fallbacks: u64,
    pub measuring: bool,
}

/// Every preset and every active custom resolver, with its record.
pub fn view(measuring: bool) -> DnsView {
    let urls = active_urls();
    let order = ordered();
    let h = health().lock().unwrap_or_else(|e| e.into_inner());
    let mut list: Vec<(String, String, bool)> = PRESETS.iter().map(|(n, u)| (n.to_string(), u.to_string(), true)).collect();
    for u in &urls {
        if !list.iter().any(|(_, x, _)| x == u) {
            let host = reqwest::Url::parse(u).ok().and_then(|x| x.host_str().map(str::to_string)).unwrap_or_else(|| u.clone());
            list.push((host, u.clone(), false));
        }
    }
    let resolvers: Vec<ResolverView> = list
        .into_iter()
        .map(|(name, url, preset)| {
            let s = stats(h.get(&url));
            ResolverView { active: urls.contains(&url), name, url, preset, median_ms: s.median, p95_ms: s.p95, samples: s.samples, errors: s.errors, timeouts: s.timeouts, last: s.last }
        })
        .collect();
    let first = order.first().cloned();
    let reason = match first.as_ref().and_then(|u| resolvers.iter().find(|r| &r.url == u)) {
        None => "no resolver".into(),
        Some(r) if r.samples == 0 => "first in the list; not measured on this network yet".into(),
        Some(r) if r.median_ms.is_none() => format!("every resolver failed ({} of {} questions)", r.errors, r.samples),
        Some(r) if r.errors == 0 => format!("fastest without errors (median {} ms)", r.median_ms.unwrap_or(0)),
        Some(r) => format!("best of those measured (median {} ms, {} of {} failed)", r.median_ms.unwrap_or(0), r.errors, r.samples),
    };
    DnsView {
        resolvers,
        first: first.and_then(|u| PRESETS.iter().find(|(_, x)| *x == u).map(|(n, _)| n.to_string()).or(Some(u))),
        reason,
        system_fallback: SYSTEM_FALLBACK.load(Ordering::Relaxed),
        system_fallbacks: SYSTEM_FALLBACKS.load(Ordering::Relaxed),
        measuring,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        assert_eq!(validate_url(" https://dns.example/dns-query ").as_deref(), Ok("https://dns.example/dns-query"));
        assert!(validate_url("http://1.1.1.1/dns-query").is_err());
        assert!(validate_url("https://u:p@dns.example/q").is_err());
        assert!(validate_url("https://dns.example/q?name=x").is_err());
        assert!(validate_url("dns.example").is_err());
        assert!(validate_url("https://127.0.0.1/dns-query").is_err());
        assert!(validate_url("https://localhost/dns-query").is_err());
        assert!(validate_url("https://[::1]/dns-query").is_err());
        assert!(validate_url("https://192.168.1.1/dns-query").is_ok());
        assert!(validate_url(&format!("https://{}.example/", "a".repeat(250))).is_err());
    }

    #[test]
    fn ordering_by_health() {
        // Each test uses its own URLs: the record is global.
        let (a, b, c) = ("https://a.test/q".to_string(), "https://b.test/q".to_string(), "https://c.test/q".to_string());
        set_active(&[a.clone(), b.clone(), c.clone()]);
        for _ in 0..5 {
            record(&a, Outcome::Answered(120));
            record(&b, Outcome::Answered(40));
            record(&c, Outcome::Timeout);
        }
        record(&b, Outcome::ServFail);
        let order = ordered();
        assert_eq!(order[0], b, "fast with one failure beats slow");
        assert_eq!(order[1], a);
        assert_eq!(order[2], c, "only failures last");
        let v = view(false);
        let rb = v.resolvers.iter().find(|r| r.url == b).unwrap();
        assert_eq!((rb.median_ms, rb.errors, rb.samples), (Some(40), 1, 6));
        assert_eq!(v.resolvers.iter().find(|r| r.url == c).unwrap().timeouts, 5);
        // Bounded record.
        for _ in 0..100 {
            record(&a, Outcome::Answered(10));
        }
        assert_eq!(view(false).resolvers.iter().find(|r| r.url == a).unwrap().samples, SAMPLES);
        set_active(&[]);
        assert_eq!(active_urls(), default_urls());
    }
}
