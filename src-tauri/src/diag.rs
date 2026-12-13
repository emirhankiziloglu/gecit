//! The diagnostic report ("Tanılama raporu"): what someone on another ISP
//! can paste into a message so it's clear what works on their connection.
//!
//! It holds no browsing: no visited site, no IP address of theirs. The ISP's
//! name is looked up from the public address (Cloudflare tells it, Team
//! Cymru's DNS names its network), and only the name goes in the report.

use crate::engine::desync::Strategy;
use crate::engine::{doh, probe};
use std::fmt::Write as _;
use std::net::IpAddr;

/// The operating system and its version, as people would say it.
pub fn os_version() -> String {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_LOCAL_MACHINE;
        let key = winreg::RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
        let get = |name: &str| key.as_ref().ok().and_then(|k| k.get_value::<String, _>(name).ok());
        let build = get("CurrentBuild").unwrap_or_default();
        // Windows 11 still says "Windows 10" in ProductName; the build tells.
        let name = match build.parse::<u32>() {
            Ok(b) if b >= 22000 => "Windows 11".to_string(),
            _ => get("ProductName").unwrap_or_else(|| "Windows".into()),
        };
        format!("{name} {} (build {build})", get("DisplayVersion").unwrap_or_default())
    }
    #[cfg(target_os = "macos")]
    {
        let v = std::process::Command::new("/usr/bin/sw_vers").arg("-productVersion").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        format!("macOS {v}")
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        std::env::consts::OS.to_string()
    }
}

/// The ISP's name and network number ("TTNET, TR (AS9121)"), and whether
/// Cloudflare sees WARP. The address itself is only used for the lookup.
pub fn isp() -> (Option<String>, Option<bool>) {
    let Some(trace) = twice(|| doh::fetch_text("https://1.1.1.1/cdn-cgi/trace")) else { return (None, None) };
    let field = |k: &str| trace.lines().find_map(|l| l.strip_prefix(k).map(str::to_string));
    let warp = field("warp=").map(|w| w != "off");
    let Some(IpAddr::V4(ip)) = field("ip=").and_then(|ip| ip.parse().ok()) else { return (None, warp) };
    let o = ip.octets();
    // "9121 | 85.96.0.0/12 | TR | ripencc | 2003-…": the network number.
    let asn = twice(|| doh::txt(&format!("{}.{}.{}.{}.origin.asn.cymru.com", o[3], o[2], o[1], o[0])))
        .and_then(|t| t.split('|').next().map(|a| a.trim().to_string()))
        .filter(|a| a.chars().all(|c| c.is_ascii_digit()) && !a.is_empty());
    let Some(asn) = asn else { return (None, warp) };
    // "9121 | TR | ripencc | 2001-… | TTNET, TR": its name.
    let name = twice(|| doh::txt(&format!("AS{asn}.asn.cymru.com"))).and_then(|t| t.rsplit('|').next().map(|n| n.trim().to_string())).filter(|n| !n.is_empty());
    (
        Some(match name {
            Some(n) => format!("{n} (AS{asn})"),
            None => format!("AS{asn}"),
        }),
        warp,
    )
}

/// A lookup that can drop once on a busy network: tried a second time.
fn twice<T>(f: impl Fn() -> Option<T>) -> Option<T> {
    f().or_else(f)
}

/// How discord.com is resolved: over DoH, and by the system's DNS (the
/// ISP's, usually), which may hand out a block page. What kind of answer
/// came, not the addresses (a rewritten answer could be anyone's).
pub fn dns_check(host: &str) -> (String, String) {
    let doh = match doh::ask_now(host) {
        Some((ips, took)) if !ips.is_empty() => format!("answered ({} ms)", took.as_millis()),
        Some(_) => "no address".into(),
        None => "unanswered (DoH may be blocked)".into(),
    };
    // The system's resolver has no deadline of its own: 5 s here.
    let (tx, rx) = std::sync::mpsc::channel();
    let name = host.to_string();
    std::thread::spawn(move || {
        let _ = tx.send(std::net::ToSocketAddrs::to_socket_addrs(&(name.as_str(), 443)).map(|a| a.map(|a| a.ip()).collect::<Vec<IpAddr>>()));
    });
    let system = match rx.recv_timeout(std::time::Duration::from_secs(5)) {
        Ok(Ok(ips)) => match ips.iter().find(|ip| doh::block_page(ip)) {
            Some(ip) => format!("a block page ({})", doh::block_page_owner(ip)),
            None if ips.is_empty() => "no address".into(),
            None if ips.iter().any(|ip| ip.is_loopback() || ip.is_unspecified()) => "a fake address (DNS block)".into(),
            None => "an address that looks real".into(),
        },
        Ok(Err(_)) => "failed".into(),
        Err(_) => "no answer in 5 s".into(),
    };
    (doh, system)
}

/// The strategy test's table, one line per way.
pub fn probe_lines(report: &probe::Report, out: &mut String) {
    for row in &report.rows {
        let cells: Vec<String> = row
            .outcomes
            .iter()
            .map(|(host, o)| match o {
                probe::Outcome::Answered(ms) => format!("{host} ok {ms} ms"),
                probe::Outcome::Blocked => format!("{host} blocked"),
                probe::Outcome::NoConnection => format!("{host} no connection"),
            })
            .collect();
        let _ = writeln!(out, "  {:<24} {}", row.strategy.label(), cells.join(" · "));
    }
    if !report.unresolved.is_empty() {
        let _ = writeln!(out, "  not resolved: {}", report.unresolved.join(", "));
    }
    let _ = writeln!(
        out,
        "  → {}",
        match (report.blocked, report.best) {
            (false, _) => "not blocked on this connection".to_string(),
            (true, Some(s)) => format!("blocked; works: {}", s.label()),
            (true, None) => "blocked; no method got through".to_string(),
        }
    );
}

/// The ways learned this session, counted, without the sites.
pub fn learned_line(counts: &[(Strategy, usize)]) -> String {
    if counts.is_empty() {
        return "none".into();
    }
    counts.iter().map(|(s, n)| format!("{} ×{n}", s.label())).collect::<Vec<_>>().join(" · ")
}
