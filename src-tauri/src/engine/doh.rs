//! Name lookups for the proxy: DNS over HTTPS first, the system's DNS after.
//!
//! Where Discord is blocked, the ISP's DNS often answers for it with a wrong
//! address (or none). Cloudflare's and Google's resolvers are asked by IP
//! address over HTTPS, so there is no name to look up first and no plain DNS
//! for the ISP to rewrite. When neither answers (blocked too, or offline),
//! the system's resolver is used, and DoH rests for a while before the next
//! try instead of slowing every new connection down.

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The resolvers, by address: (URL, what they answer to).
const RESOLVERS: [&str; 3] = ["https://1.1.1.1/dns-query", "https://8.8.8.8/resolve", "https://1.0.0.1/dns-query"];
/// How long one resolver gets.
const ASK_TIMEOUT: Duration = Duration::from_secs(2);
/// After both failed, DoH isn't tried again for this long.
const REST: Duration = Duration::from_secs(300);

struct Cache {
    names: HashMap<String, (Vec<IpAddr>, Instant)>,
    rest_until: Option<Instant>,
}

fn cache() -> &'static Mutex<Cache> {
    static C: OnceLock<Mutex<Cache>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(Cache { names: HashMap::new(), rest_until: None }))
}

fn client() -> Option<&'static reqwest::Client> {
    static C: OnceLock<Option<reqwest::Client>> = OnceLock::new();
    C.get_or_init(|| reqwest::Client::builder().no_proxy().timeout(ASK_TIMEOUT).user_agent(concat!("Gecit/", env!("CARGO_PKG_VERSION"))).build().ok()).as_ref()
}

/// Whether DoH is used at all (the setting); off: the system's DNS only.
pub static ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// `host`'s addresses on `port`.
pub async fn resolve(host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
    if let Ok(ip) = host.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>() {
        return Ok(vec![SocketAddr::new(ip, port)]);
    }
    let key = host.to_ascii_lowercase();
    let now = Instant::now();
    let resting = {
        let c = cache().lock().unwrap_or_else(|e| e.into_inner());
        if let Some((ips, until)) = c.names.get(&key) {
            if *until > now {
                return Ok(ips.iter().map(|ip| SocketAddr::new(*ip, port)).collect());
            }
        }
        c.rest_until.is_some_and(|t| t > now) || !ENABLED.load(std::sync::atomic::Ordering::Relaxed)
    };
    if !resting {
        for url in RESOLVERS {
            match ask(url, &key).await {
                Some((ips, ttl)) if !ips.is_empty() => {
                    let mut c = cache().lock().unwrap_or_else(|e| e.into_inner());
                    c.names.insert(key, (ips.clone(), now + ttl));
                    return Ok(ips.into_iter().map(|ip| SocketAddr::new(ip, port)).collect());
                }
                _ => {}
            }
        }
        log::warn!("DNS over HTTPS unanswered for {key}; using the system's DNS for a while");
        cache().lock().unwrap_or_else(|e| e.into_inner()).rest_until = Some(now + REST);
    }
    let found: Vec<SocketAddr> = tokio::net::lookup_host((host, port)).await?.collect();
    if found.is_empty() {
        return Err(io::Error::new(io::ErrorKind::NotFound, format!("no address for {host}")));
    }
    Ok(found)
}

/// One resolver's A records for `name`, and how long they may be kept.
async fn ask(url: &str, name: &str) -> Option<(Vec<IpAddr>, Duration)> {
    let answer: serde_json::Value = client()?
        .get(url)
        .query(&[("name", name), ("type", "A")])
        .header("accept", "application/dns-json")
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()?;
    let mut ttl = u64::MAX;
    let ips: Vec<IpAddr> = answer["Answer"]
        .as_array()?
        .iter()
        .filter(|a| a["type"].as_u64() == Some(1))
        .filter_map(|a| {
            ttl = ttl.min(a["TTL"].as_u64().unwrap_or(300));
            a["data"].as_str()?.parse().ok()
        })
        .collect();
    Some((ips, Duration::from_secs(ttl.clamp(60, 3600))))
}
