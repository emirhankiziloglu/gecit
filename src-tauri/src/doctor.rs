//! Doctor: what's wrong, step by step, as a structured run (the UI shows it
//! as a timeline, `--report --json` prints it). Five steps in the order a
//! connection takes them (TRustDPI's port, the system setting, DNS, the
//! connection to a blocked site, the network), then the usual conflicts
//! (a leftover proxy setting, another proxy, the port taken, a Wi-Fi sign-in
//! page), the programs, and the plain-text report.
//!
//! Nothing here names a site visited or an IP address: the export is what
//! the report already showed, as JSON.

use crate::config::Config;
use crate::engine::desync::Strategy;
use crate::engine::policy::{self, AppCoverage};
use crate::engine::probe::Report;
use crate::engine::{doh, probe, resolvers};
use crate::system;
use serde::Serialize;
use std::time::Instant;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Ok,
    Warn,
    Fail,
    Skip,
}

#[derive(Serialize, Clone, Debug)]
pub struct Step {
    pub id: &'static str,
    pub status: Status,
    /// How long the step took, when it was measured.
    pub ms: Option<u32>,
    pub detail: String,
}

#[derive(Serialize, Debug)]
pub struct Doctor {
    pub version: &'static str,
    pub platform: &'static str,
    /// When it ran (ms since the Unix epoch).
    pub at: u64,
    pub steps: Vec<Step>,
    pub conflicts: Vec<Step>,
    pub apps: Vec<AppCoverage>,
    /// Cloudflare WARP is connected: UDP goes through it (an external
    /// provider), not directly.
    pub warp: bool,
    /// The plain-text report (Settings → Troubleshooting → Copy).
    pub report: String,
}

/// What the network said: gathered once, used by the report and the steps.
pub struct Facts {
    pub isp: Option<String>,
    pub warp_seen: Option<bool>,
    pub isp_ms: u32,
    /// DoH's and the system DNS's answer for discord.com (no addresses).
    pub dns: (String, String),
    pub dns_ms: u32,
    pub probe: Report,
    pub probe_ms: u32,
}

fn ms(since: Instant) -> u32 {
    since.elapsed().as_millis().min(u128::from(u32::MAX)) as u32
}

impl Facts {
    /// The ISP, DNS and the method test, side by side (a few seconds).
    pub fn gather() -> Facts {
        let isp = std::thread::spawn(|| {
            let t = Instant::now();
            let (isp, warp) = crate::diag::isp();
            (isp, warp, ms(t))
        });
        let dns = std::thread::spawn(|| {
            let t = Instant::now();
            let d = crate::diag::dns_check("discord.com");
            (d, ms(t))
        });
        let t = Instant::now();
        let hosts: Vec<String> = probe::TEST_HOSTS.iter().map(|h| h.to_string()).collect();
        let report = probe::run(&hosts);
        let probe_ms = ms(t);
        let (isp, warp_seen, isp_ms) = isp.join().unwrap_or((None, None, 0));
        let (dns, dns_ms) = dns.join().unwrap_or_else(|_| (("failed".into(), "failed".into()), 0));
        Facts { isp, warp_seen, isp_ms, dns, dns_ms, probe: report, probe_ms }
    }
}

fn step(id: &'static str, status: Status, ms: Option<u32>, detail: impl Into<String>) -> Step {
    Step { id, status, ms, detail: detail.into() }
}

/// The steps and conflicts for `cfg`, with what `facts` found.
/// `discord`: where discord.com goes by the rules (the end-to-end step
/// tests the proxy itself; the rules may send Discord elsewhere).
pub fn build(cfg: &Config, strategy: Strategy, facts: Facts, apps: Vec<AppCoverage>, running: &[String], discord: policy::Route, report: String) -> Doctor {
    let mut steps = Vec::new();

    // 1. TRustDPI's port answers as TRustDPI (this process or the window's).
    let t = Instant::now();
    let answering = crate::gecit_answers(cfg.port);
    steps.push(if answering {
        step("listener", Status::Ok, Some(ms(t)), format!("127.0.0.1:{}", cfg.port))
    } else {
        step("listener", Status::Fail, Some(ms(t)), format!("nothing answers as TRustDPI on 127.0.0.1:{}", cfg.port))
    });

    // 2. The system setting points at it.
    let ours = system::proxy_is_ours();
    steps.push(match (answering, cfg.system_proxy, ours) {
        (_, _, true) if answering => step("system_proxy", Status::Ok, None, "the PAC file is in use"),
        (false, _, _) => step("system_proxy", Status::Skip, None, "TRustDPI isn't running"),
        (true, false, _) => step("system_proxy", Status::Warn, None, "off (by choice): only programs set by hand use TRustDPI"),
        (true, true, _) => step("system_proxy", Status::Fail, None, "on in TRustDPI, but the system setting doesn't point at it"),
    });

    // 3. DNS.
    let (doh_answer, system_answer) = &facts.dns;
    steps.push(if !cfg.doh {
        step("resolver", Status::Warn, Some(facts.dns_ms), format!("DNS over HTTPS is off; system DNS: {system_answer}"))
    } else if doh_answer.starts_with("answered") {
        let first = resolvers::view(false).first.unwrap_or_default();
        step("resolver", Status::Ok, Some(facts.dns_ms), format!("DoH {doh_answer} · {first} first · system DNS: {system_answer}"))
    } else {
        step("resolver", Status::Fail, Some(facts.dns_ms), format!("DoH {doh_answer} · system DNS: {system_answer}"))
    });

    // 4. TCP + TLS to a blocked site, each way.
    let p = &facts.probe;
    let works = |s: Strategy| p.rows.iter().find(|r| r.strategy == s).is_some_and(|r| !r.outcomes.is_empty() && r.outcomes.iter().all(|(_, o)| matches!(o, probe::Outcome::Answered(_))));
    steps.push(if p.rows.iter().all(|r| r.outcomes.is_empty()) {
        step("tcp_tls", Status::Fail, Some(facts.probe_ms), "the test sites couldn't be looked up")
    } else if !p.blocked {
        step("tcp_tls", Status::Ok, Some(facts.probe_ms), "not blocked on this network")
    } else if works(strategy) {
        step("tcp_tls", Status::Ok, Some(facts.probe_ms), format!("blocked directly; {} (in use) gets through", strategy.label()))
    } else if let Some(best) = p.best {
        step("tcp_tls", Status::Warn, Some(facts.probe_ms), format!("blocked directly; {} gets through, {} (in use) doesn't", best.label(), strategy.label()))
    } else {
        step("tcp_tls", Status::Fail, Some(facts.probe_ms), "blocked; no method gets through (the addresses may be blocked too: try WARP)")
    });

    // 5. The network.
    let warp = system::warp_status();
    let warp_text = if !warp.installed {
        "WARP not installed"
    } else if warp.connected || facts.warp_seen == Some(true) {
        "WARP connected"
    } else {
        "WARP off"
    };
    steps.push(match &facts.isp {
        Some(isp) => step("provider", Status::Ok, Some(facts.isp_ms), format!("{isp} · {warp_text}")),
        None if system::network_fingerprint().is_none() => step("provider", Status::Fail, Some(facts.isp_ms), format!("offline · {warp_text}")),
        None => step("provider", Status::Warn, Some(facts.isp_ms), format!("unknown · {warp_text}")),
    });

    // 6. End to end: a blocked site fetched through TRustDPI's own proxy,
    // as a browser would (one request, 8 s at most).
    steps.push(if !answering {
        step("self_test", Status::Skip, None, "TRustDPI isn't running")
    } else {
        let t = Instant::now();
        match doh::through_proxy(cfg.port, "https://discord.com/api/v9/gateway", std::time::Duration::from_secs(8)) {
            // The proxy works, but the PAC file sends Discord elsewhere.
            Ok(code) if discord.via != policy::Via::Trustdpi => {
                step("self_test", Status::Warn, Some(ms(t)), format!("discord.com answered through TRustDPI's proxy (HTTP {code}), but by your settings it doesn't go through TRustDPI ({:?})", discord.rule))
            }
            Ok(code) => step("self_test", Status::Ok, Some(ms(t)), format!("discord.com answered through TRustDPI (HTTP {code})")),
            Err(e) => step("self_test", Status::Fail, Some(ms(t)), format!("discord.com through TRustDPI: {e}")),
        }
    });

    let warp_on = warp.installed && (warp.connected || facts.warp_seen == Some(true));

    // Conflicts.
    let mut conflicts = Vec::new();
    conflicts.push(if ours && !answering {
        step("stale_proxy", Status::Fail, None, "the system setting points at TRustDPI, which isn't running: programs that follow it have no internet")
    } else {
        step("stale_proxy", Status::Ok, None, "")
    });
    conflicts.push(match system::foreign_proxy(cfg.port) {
        Some(what) => step("foreign_proxy", Status::Warn, None, what),
        None => step("foreign_proxy", Status::Ok, None, ""),
    });
    conflicts.push(match packet_tools(running) {
        found if found.is_empty() => step("packet_tool", Status::Ok, None, ""),
        found => step(
            "packet_tool",
            Status::Warn,
            None,
            format!(
                "{} is running: it changes every program's traffic (and often DNS) by itself, also while TRustDPI is stopped; close it, or remove its service, if a site or a Wi-Fi sign-in page won't open",
                found.join(", ")
            ),
        ),
    });
    conflicts.push(if answering {
        step("port", Status::Ok, None, format!("127.0.0.1:{} is TRustDPI's", cfg.port))
    } else if std::net::TcpListener::bind(("127.0.0.1", cfg.port)).is_err() {
        step("port", Status::Fail, None, format!("127.0.0.1:{} is used by another program", cfg.port))
    } else {
        step("port", Status::Ok, None, format!("127.0.0.1:{} is free", cfg.port))
    });
    let t = Instant::now();
    conflicts.push(match doh::captive_portal() {
        Some(true) => step("captive_portal", Status::Warn, Some(ms(t)), "a sign-in page (Wi-Fi login) answers instead of the internet"),
        Some(false) => step("captive_portal", Status::Ok, Some(ms(t)), ""),
        None => step("captive_portal", Status::Skip, Some(ms(t)), "couldn't check"),
    });

    Doctor {
        version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
        at: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64),
        steps,
        conflicts,
        apps,
        warp: warp_on,
        report,
    }
}

/// Other bypass tools that rewrite packets system-wide (WinDivert), among
/// the running programs: they usually run as a service, so closing their
/// window, or TRustDPI, doesn't stop them.
fn packet_tools(running: &[String]) -> Vec<&'static str> {
    const TOOLS: [(&str, &[&str]); 2] = [("GoodbyeDPI", &["goodbyedpi.exe"]), ("zapret", &["winws.exe", "winws2.exe"])];
    TOOLS.iter().filter(|(_, exes)| running.iter().any(|r| exes.iter().any(|e| r.eq_ignore_ascii_case(e)))).map(|(name, _)| *name).collect()
}

/// An exported doctor run, saved in the Downloads folder (or home).
pub fn export(json: &str) -> Result<String, String> {
    save_json("trustdpi-doctor", json)
}

/// `json` saved as `<prefix>-<time>.json` in the Downloads folder (or
/// home); its path.
pub fn save_json(prefix: &str, json: &str) -> Result<String, String> {
    if json.len() > 2_000_000 || serde_json::from_str::<serde_json::Value>(json).is_err() {
        return Err("not JSON".into());
    }
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).ok_or("no home folder")?;
    let home = std::path::PathBuf::from(home);
    let dir = if home.join("Downloads").is_dir() { home.join("Downloads") } else { home };
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let path = dir.join(format!("{prefix}-{stamp}.json"));
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_packet_tools() {
        let running = ["explorer.exe", "GoodbyeDPI.exe"].map(String::from);
        assert_eq!(super::packet_tools(&running), ["GoodbyeDPI"]);
        assert!(super::packet_tools(&["gecit.exe".to_string()]).is_empty());
    }

    #[test]
    fn export_takes_only_json() {
        assert!(super::export("not json").is_err());
        assert!(super::export(&"x".repeat(2_000_001)).is_err());
    }
}
