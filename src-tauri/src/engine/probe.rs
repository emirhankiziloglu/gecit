//! Which way of sending the ClientHello gets past this connection's filter.
//!
//! SplitWire-Turkey runs zapret's blockcheck for this, for 2 to 50 minutes.
//! TRustDPI sends a small ClientHello naming each test site, once per strategy,
//! all at the same time: a reset (or silence) means the filter caught it, a
//! ServerHello or a TLS alert means the site answered. It takes about as long
//! as the slowest answer, a second or two.

use super::desync::Strategy;
use super::{doh, tls};
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::time::{Duration, Instant};

/// Discord's API, its WebSocket gateway and its CDN: each blocked on its own.
pub const TEST_HOSTS: [&str; 3] = ["discord.com", "gateway.discord.gg", "cdn.discordapp.com"];
const TIMEOUT: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The site answered, after this many milliseconds.
    Answered(u32),
    /// Reset or no answer: the filter caught it.
    Blocked,
    /// No TCP connection at all (offline, or the address itself blocked).
    NoConnection,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub strategy: Strategy,
    pub outcomes: Vec<(String, Outcome)>,
}

impl Row {
    pub fn all_answered(&self) -> bool {
        !self.outcomes.is_empty() && self.outcomes.iter().all(|(_, o)| matches!(o, Outcome::Answered(_)))
    }
}

#[derive(Clone, Debug)]
pub struct Report {
    /// One row per strategy, `None` (unchanged) first.
    pub rows: Vec<Row>,
    /// Some test site doesn't answer an unchanged ClientHello.
    pub blocked: bool,
    /// The first strategy every test site answered, in [`Strategy::BYPASSES`] order.
    pub best: Option<Strategy>,
    /// Names DoH couldn't resolve (left out of the test).
    pub unresolved: Vec<String>,
}

/// Send `strategy`'s ClientHello for `host` to `addr`.
pub fn try_once(addr: SocketAddr, host: &str, strategy: Strategy) -> Outcome {
    let start = Instant::now();
    let Ok(mut s) = std::net::TcpStream::connect_timeout(&addr, TIMEOUT) else { return Outcome::NoConnection };
    let _ = s.set_nodelay(true);
    let _ = s.set_read_timeout(Some(TIMEOUT));
    let _ = s.set_write_timeout(Some(TIMEOUT));
    for w in strategy.writes(&tls::probe_hello(host)) {
        if s.write_all(&w).and_then(|_| s.flush()).is_err() {
            return Outcome::Blocked;
        }
    }
    let mut first = [0u8; 1];
    match s.read(&mut first) {
        Ok(1) if first[0] == 0x16 || first[0] == 0x15 => Outcome::Answered(start.elapsed().as_millis() as u32),
        _ => Outcome::Blocked,
    }
}

/// Test every strategy against `hosts` (blocking; a second or two).
pub fn run(hosts: &[String]) -> Report {
    let resolved: Vec<(String, Option<SocketAddr>)> = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(rt) => rt.block_on(async {
            let mut out = Vec::new();
            for h in hosts {
                let addr = doh::resolve(h, 443).await.ok().and_then(|a| a.iter().copied().find(SocketAddr::is_ipv4).or_else(|| a.first().copied()));
                out.push((h.clone(), addr));
            }
            out
        }),
        Err(_) => hosts.iter().map(|h| (h.clone(), None)).collect(),
    };
    let unresolved: Vec<String> = resolved.iter().filter(|(_, a)| a.is_none()).map(|(h, _)| h.clone()).collect();
    let targets: Vec<(String, SocketAddr)> = resolved.into_iter().filter_map(|(h, a)| Some((h, a?))).collect();

    let strategies: Vec<Strategy> = std::iter::once(Strategy::None).chain(Strategy::BYPASSES).collect();
    let rows: Vec<Row> = std::thread::scope(|scope| {
        let handles: Vec<_> = strategies
            .iter()
            .map(|&strategy| {
                let targets = &targets;
                scope.spawn(move || {
                    let outcomes = std::thread::scope(|inner| {
                        let hs: Vec<_> = targets.iter().map(|(h, a)| inner.spawn(move || (h.clone(), try_once(*a, h, strategy)))).collect();
                        hs.into_iter().filter_map(|h| h.join().ok()).collect::<Vec<_>>()
                    });
                    Row { strategy, outcomes }
                })
            })
            .collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    let blocked = rows.first().is_some_and(|r| !r.all_answered());
    let best = Strategy::BYPASSES.into_iter().find(|s| rows.iter().any(|r| r.strategy == *s && r.all_answered()));
    Report { rows, blocked, best, unresolved }
}
