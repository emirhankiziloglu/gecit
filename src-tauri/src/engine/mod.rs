//! The DPI bypass itself: a local proxy ([`proxy`]) that sends each
//! connection's ClientHello so the ISP's filter can't read the site's name
//! ([`desync`], [`tls`]), with names looked up over DNS over HTTPS ([`doh`]),
//! and a quick test of which way works on this connection ([`probe`]).

pub mod desync;
pub mod doh;
pub mod probe;
pub mod proxy;
pub mod tls;
pub mod upgrade;

use desync::Strategy;
use std::io;
use std::net::SocketAddr;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

/// What the running proxy reads per connection (changeable while it runs).
#[derive(Clone, Debug)]
pub struct Live {
    pub port: u16,
    pub strategy: Strategy,
    /// The sites the PAC file sends through Geçit.
    pub domains: Vec<String>,
    /// Sites that go directly, never through Geçit.
    pub excluded: Vec<String>,
    /// Fetch `http://` downloads over HTTPS (see [`upgrade`]).
    pub https_upgrade: bool,
    /// The PAC file sends every site through Geçit, not only the listed ones.
    pub route_all: bool,
}

impl Live {
    /// Whether `host` is one of the sites Geçit is for (a listed site or a
    /// subdomain of one), rather than any other site that reaches it (all
    /// sites mode, or programs that use the manual proxy for everything).
    pub fn listed(&self, host: &str) -> bool {
        covered(&self.domains, host)
    }

    /// Whether `host` is one of the excluded sites (or a subdomain of one).
    pub fn excluded(&self, host: &str) -> bool {
        covered(&self.excluded, host)
    }
}

/// Whether `host` is one of `sites` or a subdomain of one.
pub fn covered(sites: &[String], host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    sites.iter().any(|d| host == *d || host.strip_suffix(d.as_str()).is_some_and(|sub| sub.ends_with('.')))
}

/// After a strategy change: what worked for a server with the old one goes.
pub fn forget_learned_ways() {
    proxy::forget_learned_ways();
}

/// One site's traffic through Geçit since it started.
#[derive(Clone, Debug, serde::Serialize)]
pub struct HostStat {
    pub host: String,
    pub connections: u64,
    pub up: u64,
    pub down: u64,
    /// Connections asked for over HTTP and fetched over HTTPS.
    pub upgraded: u64,
    /// Milliseconds since the Unix epoch.
    pub last: u64,
}

/// Counters for the window.
#[derive(Default)]
pub struct Stats {
    pub total: AtomicU64,
    pub active: AtomicU64,
    pub failed: AtomicU64,
    pub up: AtomicU64,
    pub down: AtomicU64,
    /// Per site, most recent first (at most [`MAX_HOSTS`]).
    pub hosts: Mutex<Vec<HostStat>>,
}

const MAX_HOSTS: usize = 50;

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// How a site is named in the list: `host`, or `host:port` off 443.
pub fn host_key(host: &str, port: u16) -> String {
    if port == 443 { host.to_ascii_lowercase() } else { format!("{}:{port}", host.to_ascii_lowercase()) }
}

impl Stats {
    /// A new connection to `host:port`.
    pub fn note(&self, host: &str, port: u16) {
        self.total.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let key = host_key(host, port);
        let mut hosts = self.hosts.lock().unwrap_or_else(|e| e.into_inner());
        let mut entry = match hosts.iter().position(|h| h.host == key) {
            Some(i) => hosts.remove(i),
            None => HostStat { host: key, connections: 0, up: 0, down: 0, upgraded: 0, last: 0 },
        };
        entry.connections += 1;
        entry.last = now_ms();
        hosts.insert(0, entry);
        hosts.truncate(MAX_HOSTS);
    }

    /// Bytes a connection to `key` moved.
    pub fn add_bytes(&self, key: &str, up: u64, down: u64) {
        use std::sync::atomic::Ordering::Relaxed;
        self.up.fetch_add(up, Relaxed);
        self.down.fetch_add(down, Relaxed);
        let mut hosts = self.hosts.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(h) = hosts.iter_mut().find(|h| h.host == key) {
            h.up += up;
            h.down += down;
            h.last = now_ms();
        }
    }

    /// A connection to `key` was fetched over HTTPS instead of HTTP.
    pub fn note_upgrade(&self, key: &str) {
        let mut hosts = self.hosts.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(h) = hosts.iter_mut().find(|h| h.host == key) {
            h.upgraded += 1;
        }
    }

    pub fn reset(&self) {
        use std::sync::atomic::Ordering::Relaxed;
        for c in [&self.total, &self.failed, &self.up, &self.down, &self.active] {
            c.store(0, Relaxed);
        }
        self.hosts.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

/// The proxy, running on a runtime of its own.
pub struct Engine {
    pub addr: SocketAddr,
    runtime: Option<tokio::runtime::Runtime>,
}

impl Engine {
    /// Listen on 127.0.0.1:`port` (0: any free port).
    pub fn start(port: u16, live: Arc<RwLock<Live>>, stats: Arc<Stats>) -> io::Result<Engine> {
        let listener = std::net::TcpListener::bind(("127.0.0.1", port))?;
        listener.set_nonblocking(true)?;
        let addr = listener.local_addr()?;
        live.write().unwrap_or_else(|e| e.into_inner()).port = addr.port();
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name("gecit-proxy").enable_all().build()?;
        runtime.spawn(async move {
            let listener = match tokio::net::TcpListener::from_std(listener) {
                Ok(l) => l,
                Err(e) => return log::error!("proxy couldn't listen: {e}"),
            };
            loop {
                match listener.accept().await {
                    Ok((client, _)) => {
                        let (live, stats) = (live.clone(), stats.clone());
                        tokio::spawn(async move {
                            if let Err(e) = proxy::handle(client, live, stats).await {
                                log::debug!("connection ended: {e}");
                            }
                        });
                    }
                    Err(e) => {
                        log::warn!("accept failed: {e}");
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                }
            }
        });
        log::info!("proxy listening on {addr}");
        Ok(Engine { addr, runtime: Some(runtime) })
    }

    /// Stop listening and drop every connection.
    pub fn stop(mut self) {
        if let Some(rt) = self.runtime.take() {
            rt.shutdown_timeout(Duration::from_millis(500));
        }
        log::info!("proxy stopped");
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        if let Some(rt) = self.runtime.take() {
            rt.shutdown_background();
        }
    }
}

/// A domain as the list keeps it: lower case, no `*.` / leading dot, no
/// scheme or path. None for blank lines and `#` comments.
pub fn normalize_domain(line: &str) -> Option<String> {
    let mut d = line.split('#').next()?.trim().to_ascii_lowercase();
    for prefix in ["https://", "http://"] {
        if let Some(rest) = d.strip_prefix(prefix) {
            d = rest.to_string();
        }
    }
    let d = d.split(['/', ':']).next()?.trim_start_matches("*.").trim_start_matches('.').trim_end_matches('.').to_string();
    (!d.is_empty() && d.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')).then_some(d)
}

/// Local addresses (this PC, the home network) never go through Geçit.
const PAC_LOCAL: &str = r#"  if (isPlainHostName(host) || host === "localhost" || shExpMatch(host, "*.local")
      || shExpMatch(host, "127.*") || shExpMatch(host, "10.*") || shExpMatch(host, "192.168.*") || shExpMatch(host, "169.254.*")
      || shExpMatch(host, "172.1[6-9].*") || shExpMatch(host, "172.2?.*") || shExpMatch(host, "172.3[01].*")) return "DIRECT";
"#;

/// The PAC file. `all`: every site goes through Geçit (local addresses
/// aside), as SplitWire's ByeDPI tunnel did; the split ClientHello is valid
/// TLS, so sites that aren't blocked open as before. Otherwise only the
/// listed sites (and their subdomains) do, plus every `http://` address when
/// `http_too` (to be fetched over HTTPS). Either way an address goes directly
/// when Geçit isn't running.
pub fn pac(port: u16, domains: &[String], excluded: &[String], http_too: bool, all: bool) -> String {
    let via = format!("PROXY 127.0.0.1:{port}; DIRECT");
    let mut body = String::from("  host = host.toLowerCase().replace(/\\.$/, \"\");\n");
    body.push_str(PAC_LOCAL);
    if !excluded.is_empty() {
        let list = excluded.iter().map(|d| format!("\"{d}\"")).collect::<Vec<_>>().join(", ");
        body.push_str(&format!(
            "  var direct = [{list}];\n  for (var j = 0; j < direct.length; j++) {{\n    if (host === direct[j] || dnsDomainIs(host, \".\" + direct[j])) return \"DIRECT\";\n  }}\n"
        ));
    }
    if all {
        body.push_str(&format!("  return \"{via}\";\n"));
    } else {
        if http_too {
            body.push_str(&format!("  if (url.substring(0, 5) === \"http:\") return \"{via}\";\n"));
        }
        let list = domains.iter().map(|d| format!("\"{d}\"")).collect::<Vec<_>>().join(", ");
        body.push_str(&format!(
            "  var sites = [{list}];\n  for (var i = 0; i < sites.length; i++) {{\n    if (host === sites[i] || dnsDomainIs(host, \".\" + sites[i])) return \"{via}\";\n  }}\n  return \"DIRECT\";\n"
        ));
    }
    let scope = if all { "every site goes through" } else { "only the listed sites go through" };
    format!(
        "// Geçit {}: {scope} 127.0.0.1:{port}; local addresses go directly.\nfunction FindProxyForURL(url, host) {{\n{body}}}\n",
        env!("CARGO_PKG_VERSION")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domains() {
        assert_eq!(normalize_domain("  Discord.com "), Some("discord.com".into()));
        assert_eq!(normalize_domain("*.discordapp.net"), Some("discordapp.net".into()));
        assert_eq!(normalize_domain("https://www.roblox.com/home"), Some("www.roblox.com".into()));
        assert_eq!(normalize_domain("discord.gg:443"), Some("discord.gg".into()));
        assert_eq!(normalize_domain("# comment"), None);
        assert_eq!(normalize_domain(""), None);
        assert_eq!(normalize_domain("bad domain"), None);
    }

    #[test]
    fn pac_lists_the_sites() {
        let p = pac(10801, &["discord.com".into(), "discord.gg".into()], &[], false, false);
        assert!(p.contains("\"discord.com\", \"discord.gg\""));
        assert!(p.contains("PROXY 127.0.0.1:10801; DIRECT"));
        assert!(p.contains("function FindProxyForURL"));
        assert!(!p.contains("url.substring"));
        let p = pac(10801, &[], &[], true, false);
        assert!(p.contains("url.substring(0, 5) === \"http:\""));
        assert!(p.contains("192.168.*"));
        // Every site: no list, local addresses still direct.
        let p = pac(10801, &["discord.com".into()], &["bank.com.tr".into()], true, true);
        assert!(p.contains("\"bank.com.tr\"") && p.find("direct").unwrap() < p.find("return \"PROXY").unwrap());
        assert!(!p.contains("var sites"));
        assert!(p.contains("return \"PROXY 127.0.0.1:10801; DIRECT\";"));
        assert!(p.contains("return \"DIRECT\";"));
    }
}
