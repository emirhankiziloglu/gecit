//! The DPI bypass itself: a local proxy ([`proxy`]) that sends each
//! connection's ClientHello so the ISP's filter can't read the site's name
//! ([`desync`], [`tls`]), with names looked up over DNS over HTTPS ([`doh`]),
//! and a quick test of which way works on this connection ([`probe`]).

pub mod desync;
pub mod doh;
pub mod policy;
pub mod probe;
pub mod proxy;
pub mod resolvers;
pub mod tls;
pub mod upgrade;

use desync::Strategy;
use std::io;
use std::net::SocketAddr;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, RwLock};
use std::time::Duration;

/// What the running proxy reads per connection (changeable while it runs).
#[derive(Clone, Debug)]
pub struct Live {
    pub port: u16,
    pub strategy: Strategy,
    /// The sites the PAC file sends through TRustDPI.
    pub domains: Vec<String>,
    /// Sites that go directly, never through TRustDPI.
    pub excluded: Vec<String>,
    /// Fetch `http://` downloads over HTTPS (see [`upgrade`]).
    pub https_upgrade: bool,
    /// The PAC file sends every site through TRustDPI, not only the listed ones.
    pub route_all: bool,
    /// Gaming Safe Mode: game launchers' and services' sites go directly.
    pub gaming_safe: bool,
}

impl Live {
    /// Whether `host` is one of the sites TRustDPI is for (a listed site or a
    /// subdomain of one), rather than any other site that reaches it (all
    /// sites mode, or programs that use the manual proxy for everything).
    pub fn listed(&self, host: &str) -> bool {
        covered(&self.domains, host)
    }

    /// Whether `host` goes directly by the user's choice: an exception, or a
    /// game service while Gaming Safe Mode is on.
    pub fn excluded(&self, host: &str) -> bool {
        covered(&self.excluded, host) || (self.gaming_safe && policy::GAMING_DOMAINS.iter().any(|d| covered(&[d.to_string()], host)))
    }

    /// Everything the PAC file sends directly by name (exceptions, and the
    /// game services in Gaming Safe Mode).
    pub fn direct_list(&self) -> Vec<String> {
        let mut list = self.excluded.clone();
        if self.gaming_safe {
            list.extend(policy::GAMING_DOMAINS.iter().map(|d| d.to_string()).filter(|d| !self.excluded.contains(d)));
        }
        list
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

/// What the window and the diagnostic report count: connections and failed
/// ones this session, and when Discord's traffic last went through. No list
/// of sites is kept.
#[derive(Default)]
pub struct Stats {
    pub total: AtomicU64,
    pub failed: AtomicU64,
    /// Relayed connections open now.
    pub active: AtomicU64,
    /// Bytes from the programs (up) and to them (down), relayed.
    pub up: AtomicU64,
    pub down: AtomicU64,
    /// When a connection to Discord last went through (ms since the epoch; 0: never).
    pub discord_seen: AtomicU64,
}

/// Discord's domains (as in the preset): a connection to one is Discord's.
const DISCORD_DOMAINS: [&str; 11] = ["discord.com", "discordapp.com", "discordapp.net", "discord.gg", "discord.media", "discordcdn.com", "discord.dev", "discord.new", "discord.gift", "discordstatus.com", "dis.gd"];

/// How a server is keyed (what's learned for it): `host`, or `host:port` off 443.
pub fn host_key(host: &str, port: u16) -> String {
    if port == 443 {
        host.to_ascii_lowercase()
    } else {
        format!("{}:{port}", host.to_ascii_lowercase())
    }
}

impl Stats {
    /// A new connection to `host`.
    pub fn note(&self, host: &str) {
        use std::sync::atomic::Ordering::Relaxed;
        self.total.fetch_add(1, Relaxed);
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        if DISCORD_DOMAINS.iter().any(|d| host == *d || host.strip_suffix(d).is_some_and(|sub| sub.ends_with('.'))) {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
            self.discord_seen.store(now, Relaxed);
        }
    }

    pub fn reset(&self) {
        use std::sync::atomic::Ordering::Relaxed;
        self.total.store(0, Relaxed);
        self.failed.store(0, Relaxed);
        self.up.store(0, Relaxed);
        self.down.store(0, Relaxed);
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

/// Local addresses (this PC, the home network) never go through TRustDPI.
const PAC_LOCAL: &str = r#"  if (isPlainHostName(host) || host === "localhost" || shExpMatch(host, "*.local")
      || shExpMatch(host, "127.*") || shExpMatch(host, "10.*") || shExpMatch(host, "192.168.*") || shExpMatch(host, "169.254.*")
      || shExpMatch(host, "172.1[6-9].*") || shExpMatch(host, "172.2?.*") || shExpMatch(host, "172.3[01].*")) return "DIRECT";
"#;

/// The PAC file. `all`: every site goes through TRustDPI (local addresses
/// aside), as SplitWire's ByeDPI tunnel did; the split ClientHello is valid
/// TLS, so sites that aren't blocked open as before. Otherwise only the
/// listed sites (and their subdomains) do, plus every `http://` address when
/// `http_too` (to be fetched over HTTPS). Either way an address goes directly
/// when TRustDPI isn't running.
pub fn pac(port: u16, domains: &[String], excluded: &[String], http_too: bool, all: bool) -> String {
    let via = format!("PROXY 127.0.0.1:{port}; DIRECT");
    let mut body = String::from("  host = host.toLowerCase().replace(/\\.$/, \"\");\n");
    body.push_str(PAC_LOCAL);
    if !excluded.is_empty() {
        let list = excluded.iter().map(|d| format!("\"{d}\"")).collect::<Vec<_>>().join(", ");
        body.push_str(&format!("  var direct = [{list}];\n  for (var j = 0; j < direct.length; j++) {{\n    if (host === direct[j] || dnsDomainIs(host, \".\" + direct[j])) return \"DIRECT\";\n  }}\n"));
    }
    if all {
        body.push_str(&format!("  return \"{via}\";\n"));
    } else {
        if http_too {
            body.push_str(&format!("  if (url.substring(0, 5) === \"http:\") return \"{via}\";\n"));
        }
        let list = domains.iter().map(|d| format!("\"{d}\"")).collect::<Vec<_>>().join(", ");
        body.push_str(&format!("  var sites = [{list}];\n  for (var i = 0; i < sites.length; i++) {{\n    if (host === sites[i] || dnsDomainIs(host, \".\" + sites[i])) return \"{via}\";\n  }}\n  return \"DIRECT\";\n"));
    }
    let scope = if all { "every site goes through" } else { "only the listed sites go through" };
    format!("// TRustDPI {}: {scope} 127.0.0.1:{port}; local addresses go directly.\nfunction FindProxyForURL(url, host) {{\n{body}}}\n", env!("CARGO_PKG_VERSION"))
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
