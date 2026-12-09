//! The DPI bypass itself: a local proxy ([`proxy`]) that sends each
//! connection's ClientHello so the ISP's filter can't read the site's name
//! ([`desync`], [`tls`]), with names looked up over DNS over HTTPS ([`doh`]),
//! and a quick test of which way works on this connection ([`probe`]).

pub mod desync;
pub mod doh;
pub mod probe;
pub mod proxy;
pub mod tls;

use desync::Strategy;
use std::collections::VecDeque;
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
}

/// Counters for the window.
#[derive(Default)]
pub struct Stats {
    pub total: AtomicU64,
    pub active: AtomicU64,
    pub failed: AtomicU64,
    pub up: AtomicU64,
    pub down: AtomicU64,
    /// The last hosts connected to, newest first.
    pub recent: Mutex<VecDeque<String>>,
}

impl Stats {
    pub fn note(&self, host: &str, port: u16) {
        self.total.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let entry = if port == 443 { host.to_string() } else { format!("{host}:{port}") };
        let mut recent = self.recent.lock().unwrap_or_else(|e| e.into_inner());
        recent.retain(|h| *h != entry);
        recent.push_front(entry);
        recent.truncate(12);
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

/// The PAC file: the listed sites (and their subdomains) through Geçit,
/// straight to the site when Geçit isn't running, everything else direct.
pub fn pac(port: u16, domains: &[String]) -> String {
    let list = domains.iter().map(|d| format!("\"{d}\"")).collect::<Vec<_>>().join(", ");
    format!(
        "// Geçit {}: only these sites go through 127.0.0.1:{port}; everything else goes directly.\n\
         function FindProxyForURL(url, host) {{\n\
         \x20 host = host.toLowerCase();\n\
         \x20 var sites = [{list}];\n\
         \x20 for (var i = 0; i < sites.length; i++) {{\n\
         \x20   if (host === sites[i] || dnsDomainIs(host, \".\" + sites[i])) return \"PROXY 127.0.0.1:{port}; DIRECT\";\n\
         \x20 }}\n\
         \x20 return \"DIRECT\";\n\
         }}\n",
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
        let p = pac(10801, &["discord.com".into(), "discord.gg".into()]);
        assert!(p.contains("\"discord.com\", \"discord.gg\""));
        assert!(p.contains("PROXY 127.0.0.1:10801; DIRECT"));
        assert!(p.contains("function FindProxyForURL"));
    }
}
