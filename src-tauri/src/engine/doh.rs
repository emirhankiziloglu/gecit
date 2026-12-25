//! Name lookups for the proxy: DNS over HTTPS first, the system's DNS after.
//!
//! Where Discord is blocked, the ISP's DNS answers for it with a wrong
//! address: Türk Telekom's router DNS gives 195.175.254.2 (its block page)
//! for discord.com. Cloudflare's and Google's resolvers are asked by IP
//! address over HTTPS, so there is no name to look up first and no plain DNS
//! for the ISP to rewrite. When none answers (blocked too, or offline), the
//! last address DoH gave for the name is used, else the system's resolver,
//! but never a block-page address it hands out. A name DoH answers with no
//! IPv4 address (IPv6-only ones such as ipv6.msftconnecttest.com) goes to
//! the system's resolver without counting as a DoH failure. (It used to
//! count: every half hour Windows' IPv6 check sent all lookups to the ISP's
//! DNS for 30 seconds.)
//!
//! A name only this network's own DNS knows (a dormitory's or a hotel's
//! Wi-Fi sign-in page, a company's intranet) doesn't exist for a public
//! resolver: when DoH says so for real, the system's DNS is asked too (see
//! [`network_only`]). wifi.gsb.gov.tr, the sign-in page of Türkiye's state
//! dormitories, is one: without this nobody there could sign in.
//!
//! The DoH client lives on a runtime of its own for the whole run. (It used
//! to be made on whichever runtime asked first; when that was the start-up
//! strategy test, its runtime ended with the test, every later DoH query
//! failed, and TRustDPI quietly fell back to the ISP's poisoned DNS.)

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// How long one resolver gets.
const ASK_TIMEOUT: Duration = Duration::from_secs(3);
/// The next resolver is asked this long after the one before, if no answer came yet.
const STAGGER: Duration = Duration::from_millis(400);
/// After all of them failed, DoH isn't tried again for this long.
const REST: Duration = Duration::from_secs(15);

struct Cache {
    names: HashMap<String, (Vec<IpAddr>, Instant)>,
    rest_until: Option<Instant>,
}

fn cache() -> &'static Mutex<Cache> {
    static C: OnceLock<Mutex<Cache>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(Cache { names: HashMap::new(), rest_until: None }))
}

/// The DoH runtime and its client, made once, used for the whole run.
fn doh() -> Option<&'static (tokio::runtime::Runtime, reqwest::Client)> {
    static D: OnceLock<Option<(tokio::runtime::Runtime, reqwest::Client)>> = OnceLock::new();
    D.get_or_init(|| {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).thread_name("gecit-doh").enable_all().build().ok()?;
        let client = {
            let _guard = rt.enter();
            // No redirects: a resolver can't send the question on to plain
            // HTTP or to a local address.
            reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none()).timeout(ASK_TIMEOUT).user_agent(concat!("Gecit/", env!("CARGO_PKG_VERSION"))).build().ok()?
        };
        Some((rt, client))
    })
    .as_ref()
}

/// For the diagnostic report: a fresh DoH answer for `name` (not from the
/// cache), and how long it took. Blocking.
pub fn ask_now(name: &str) -> Option<(Vec<IpAddr>, Duration)> {
    let (rt, client) = doh()?;
    let start = Instant::now();
    let found = rt.block_on(ask_all(client.clone(), name.to_ascii_lowercase(), Kind::A))?;
    Some((found.ips, start.elapsed()))
}

/// One test question to a resolver someone wants to add: its time in ms, or
/// why it can't be used. Blocking.
pub fn try_resolver(url: &str) -> Result<u32, String> {
    let (rt, client) = doh().ok_or("DNS over HTTPS isn't available")?;
    let start = Instant::now();
    match rt.block_on(ask(client, url, "example.com", Kind::A)) {
        Ok(found) if !found.ips.is_empty() => Ok(start.elapsed().as_millis().min(u128::from(u32::MAX)) as u32),
        Ok(_) => Err("it answered, but with no address for example.com".into()),
        Err(super::resolvers::Outcome::Timeout) => Err("no answer in 3 s".into()),
        Err(super::resolvers::Outcome::Http) => Err("couldn't reach it over HTTPS".into()),
        Err(super::resolvers::Outcome::Invalid) => Err("it doesn't speak the DNS JSON format (application/dns-json)".into()),
        Err(_) => Err("it failed the question (server failure)".into()),
    }
}

/// A TXT record's text, over DoH (for the ISP's name). Blocking.
pub fn txt(name: &str) -> Option<String> {
    let (rt, client) = doh()?;
    rt.block_on(async {
        let answer: serde_json::Value = client
            .get("https://1.1.1.1/dns-query")
            .query(&[("name", name), ("type", "TXT")])
            .header("accept", "application/dns-json")
            // An uncached Team Cymru answer takes Cloudflare ~4 s.
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .ok()?
            .json()
            .await
            .ok()?;
        answer["Answer"].as_array()?.iter().find(|a| a["type"].as_u64() == Some(16))?["data"].as_str().map(|d| d.trim_matches('"').to_string())
    })
}

/// `url` fetched through TRustDPI's own proxy on 127.0.0.1:`port` (HTTP
/// CONNECT), the way a browser goes: the HTTP status, or why not. Blocking,
/// `limit` at most.
pub fn through_proxy(port: u16, url: &str, limit: Duration) -> Result<u16, String> {
    let (rt, _) = doh().ok_or("no runtime")?;
    let client = {
        let _guard = rt.enter();
        let proxy = reqwest::Proxy::all(format!("http://127.0.0.1:{port}")).map_err(|e| e.to_string())?;
        reqwest::Client::builder().proxy(proxy).timeout(limit).redirect(reqwest::redirect::Policy::limited(3)).user_agent(concat!("Gecit/", env!("CARGO_PKG_VERSION"))).build().map_err(|e| e.to_string())?
    };
    rt.block_on(async {
        let r = client.get(url).send().await.map_err(|e| {
            if e.is_timeout() {
                "no answer in time".to_string()
            } else if e.is_connect() {
                "couldn't connect".to_string()
            } else {
                "the connection failed".to_string()
            }
        })?;
        Ok(r.status().as_u16())
    })
}

/// Whether a sign-in page (a Wi-Fi login) answers instead of the internet:
/// Windows' own connectivity test, fetched directly, redirects not followed.
/// None: couldn't tell (offline, or the test itself didn't answer).
pub fn captive_portal() -> Option<bool> {
    let (rt, client) = doh()?;
    rt.block_on(async {
        let r = client.get("http://www.msftconnecttest.com/connecttest.txt").timeout(Duration::from_secs(5)).send().await.ok()?;
        if !r.status().is_success() {
            return Some(r.status().is_redirection());
        }
        Some(r.text().await.ok()?.trim() != "Microsoft Connect Test")
    })
}

/// A small text page fetched directly (not through any proxy). Blocking.
pub fn fetch_text(url: &str) -> Option<String> {
    let (rt, client) = doh()?;
    rt.block_on(async { client.get(url).timeout(Duration::from_secs(10)).send().await.ok()?.error_for_status().ok()?.text().await.ok() })
}

/// Whether `ip` is a known ISP block page, and whose.
pub fn block_page(ip: &IpAddr) -> bool {
    !block_page_owner(ip).is_empty()
}

pub fn block_page_owner(ip: &IpAddr) -> &'static str {
    match ip.to_string().as_str() {
        "195.175.254.2" => "Türk Telekom",
        "193.192.98.41" => "BTK",
        "213.14.227.50" => "Turkcell Superonline",
        "85.29.30.50" => "Vodafone",
        _ => "",
    }
}

/// Whether DoH is used at all (the setting); off: the system's DNS only.
pub static ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Addresses an ISP's DNS hands out instead of a blocked site's: block pages
/// and addresses that can't be the real site.
pub fn poisoned(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            const BLOCK_PAGES: [Ipv4Addr; 4] = [
                Ipv4Addr::new(195, 175, 254, 2), // Türk Telekom
                Ipv4Addr::new(193, 192, 98, 41), // BTK / TİB
                Ipv4Addr::new(213, 14, 227, 50), // Turkcell Superonline
                Ipv4Addr::new(85, 29, 30, 50),   // Vodafone
            ];
            // Not private addresses: a modem's page or a company's server
            // (router.asus.com, a VPN's names) is one, from the local DNS.
            BLOCK_PAGES.contains(v4) || v4.is_unspecified() || v4.is_loopback()
        }
        IpAddr::V6(v6) => v6.is_unspecified() || v6.is_loopback(),
    }
}

// ---- Names of this network only ----

/// What the system's DNS said about a name DoH had no answer for.
#[derive(Clone)]
struct Here {
    /// It pointed at the local network.
    local: bool,
    /// A public resolver said there's no such name (rather than DoH being out).
    only_here: bool,
    /// Its addresses, and when they were asked: used again for a minute, so a
    /// page's every connection doesn't wait for both lookups.
    ips: Vec<IpAddr>,
    at: Instant,
}

/// How long this network's own names are kept.
const HERE_FOR: Duration = Duration::from_secs(60);

fn here() -> &'static Mutex<HashMap<String, Here>> {
    static H: OnceLock<Mutex<HashMap<String, Here>>> = OnceLock::new();
    H.get_or_init(Default::default)
}

fn key_of(host: &str) -> String {
    host.trim_end_matches('.').to_ascii_lowercase()
}

/// Whether `host` is this network's own (found by [`resolve`]): it may point
/// at a local address, and gets its traffic unchanged.
pub fn on_this_network(host: &str) -> bool {
    here().lock().unwrap_or_else(|e| e.into_inner()).get(&key_of(host)).is_some_and(|h| h.local || h.only_here)
}

/// Note what the system's DNS answered. False: not to be used, since the name
/// changed sides. A website whose own name turns from an internet address
/// into a local one is DNS rebinding (its page would read the modem's), so a
/// name keeps the side it was first seen on until the network changes, and
/// one DoH ever gave an address for never becomes a local one.
fn note_here(host: &str, addrs: &[SocketAddr], only_here: bool) -> bool {
    let key = key_of(host);
    let local = addrs.iter().any(|a| super::proxy::local_address(&a.ip()));
    if local && cache().lock().unwrap_or_else(|e| e.into_inner()).names.contains_key(&key) {
        return false;
    }
    let mut h = here().lock().unwrap_or_else(|e| e.into_inner());
    if h.get(&key).is_some_and(|seen| seen.local != local) {
        return false;
    }
    if h.len() >= 4096 {
        h.clear();
    }
    h.insert(key, Here { local, only_here, ips: addrs.iter().map(|a| a.ip()).collect(), at: Instant::now() });
    true
}

/// A name public DNS says doesn't exist: this network's DNS may know it.
/// Not asked when the user turned the system's DNS off as a fallback.
async fn network_only(host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
    let none = || io::Error::new(io::ErrorKind::NotFound, format!("{host}: no such name (DNS over HTTPS, nor this network's DNS)"));
    if !super::resolvers::SYSTEM_FALLBACK.load(std::sync::atomic::Ordering::Relaxed) {
        return Err(io::Error::new(io::ErrorKind::NotFound, format!("{host}: no such name (DNS over HTTPS)")));
    }
    let found = system(host, port).await.map_err(|_| none())?;
    if !note_here(host, &found, true) {
        return Err(none());
    }
    Ok(found)
}

/// For a site kept out of TRustDPI: the system's DNS, as without TRustDPI,
/// and DoH only when that has no usable address.
pub async fn resolve_direct(host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
    match system(host.trim_start_matches('[').trim_end_matches(']'), port).await {
        Ok(found) => Ok(found),
        Err(_) => resolve(host, port).await,
    }
}

/// Whether DoH was just found to be out (a Wi-Fi before its sign-in, say).
pub fn out() -> bool {
    cache().lock().unwrap_or_else(|e| e.into_inner()).rest_until.is_some_and(|t| t > Instant::now())
}

/// After a network change: every name is asked again, and "DoH is out" is
/// forgotten. The addresses stay as last-known ones, for when DoH can't be
/// reached on the new network either.
pub fn forget() {
    let now = Instant::now();
    let mut c = cache().lock().unwrap_or_else(|e| e.into_inner());
    for (_, until) in c.names.values_mut() {
        if *until > now {
            *until = now;
        }
    }
    c.rest_until = None;
    drop(c);
    here().lock().unwrap_or_else(|e| e.into_inner()).clear();
    super::resolvers::reset_health();
}

// ---- The hosts file ----
//
// DoH never reads the hosts file, so without this a name the user (or a
// program) pinned there would be looked up anew through TRustDPI: a block
// (`0.0.0.0 telemetry.example`) undone, a local name lost. Its entries win,
// as they would without TRustDPI.

fn hosts_path() -> std::path::PathBuf {
    if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").map_or_else(|| std::path::PathBuf::from(r"C:\Windows"), std::path::PathBuf::from);
        root.join(r"System32\drivers\etc\hosts")
    } else {
        std::path::PathBuf::from("/etc/hosts")
    }
}

/// Whether the hosts file blocks `name` (only 0.0.0.0 / :: for it).
pub fn hosts_blocked(name: &str) -> bool {
    hosts_entry(name).is_some_and(|ips| {
        ips.iter().all(|ip| match ip {
            IpAddr::V4(v4) => v4.is_unspecified(),
            IpAddr::V6(v6) => v6.is_unspecified() || v6.to_ipv4_mapped().is_some_and(|v4| v4.is_unspecified()),
        })
    })
}

/// Whether `name` is in the hosts file.
pub fn in_hosts_file(name: &str) -> bool {
    hosts_entry(name).is_some()
}

/// The hosts file's names and addresses, read again when it changes.
fn hosts_entry(name: &str) -> Option<Vec<IpAddr>> {
    struct Hosts {
        modified: Option<std::time::SystemTime>,
        checked: Option<Instant>,
        read: Option<Instant>,
        names: HashMap<String, Vec<IpAddr>>,
    }
    static H: OnceLock<Mutex<Hosts>> = OnceLock::new();
    let mut h = H.get_or_init(|| Mutex::new(Hosts { modified: None, checked: None, read: None, names: HashMap::new() })).lock().unwrap_or_else(|e| e.into_inner());
    // A look at its date at most every 5 s; read when it changed, and every
    // minute anyway (a date can stay the same through an edit).
    if h.checked.map_or(true, |c| c.elapsed() > Duration::from_secs(5)) {
        h.checked = Some(Instant::now());
        let path = hosts_path();
        let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        if modified != h.modified || h.read.map_or(true, |r| r.elapsed() > Duration::from_secs(60)) {
            // Unreadable now (in use, say): the last good copy stays, and
            // it's tried again next time.
            if let Ok(bytes) = std::fs::read(&path) {
                h.names = parse_hosts(&String::from_utf8_lossy(&bytes));
                h.modified = modified;
                h.read = Some(Instant::now());
            }
        }
    }
    h.names.get(&name.trim_end_matches('.').to_ascii_lowercase()).cloned()
}

fn parse_hosts(text: &str) -> HashMap<String, Vec<IpAddr>> {
    let mut names: HashMap<String, Vec<IpAddr>> = HashMap::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default();
        let mut words = line.split_whitespace();
        // A scoped IPv6 address (fe80::1%lo0) is no use through a proxy: skipped.
        let Some(ip) = words.next().and_then(|w| w.parse::<IpAddr>().ok()) else { continue };
        for name in words {
            names.entry(name.to_ascii_lowercase()).or_default().push(ip);
        }
    }
    names
}

/// `host`'s addresses on `port`.
pub async fn resolve(host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
    if let Ok(ip) = host.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>() {
        return Ok(vec![SocketAddr::new(ip, port)]);
    }
    if let Some(ips) = hosts_entry(host) {
        // Blocked there (0.0.0.0, ::): it stays blocked through TRustDPI too.
        // 127.0.0.1 is a local name (a developer's site, say): it connects.
        let unspecified = |ip: &IpAddr| match ip {
            IpAddr::V4(v4) => v4.is_unspecified(),
            IpAddr::V6(v6) => v6.is_unspecified() || v6.to_ipv4_mapped().is_some_and(|v4| v4.is_unspecified()),
        };
        if ips.iter().all(unspecified) {
            return Err(io::Error::new(io::ErrorKind::NotFound, format!("{host} is blocked in the hosts file")));
        }
        return Ok(ips.into_iter().map(|ip| SocketAddr::new(ip, port)).collect());
    }
    // DoH turned off: the system's DNS, not what DoH said before.
    if !ENABLED.load(std::sync::atomic::Ordering::Relaxed) {
        return system(host, port).await;
    }
    let key = key_of(host);
    let now = Instant::now();
    let at = |ips: &[IpAddr]| ips.iter().map(|ip| SocketAddr::new(*ip, port)).collect::<Vec<_>>();
    let (skip_doh, stale) = {
        let c = cache().lock().unwrap_or_else(|e| e.into_inner());
        let known = c.names.get(&key);
        if let Some((ips, until)) = known {
            if *until > now {
                return Ok(at(ips));
            }
        }
        let resting = c.rest_until.is_some_and(|t| t > now);
        (resting || !ENABLED.load(std::sync::atomic::Ordering::Relaxed), known.map(|(ips, _)| ips.clone()))
    };
    let known_here = here().lock().unwrap_or_else(|e| e.into_inner()).get(&key).filter(|h| h.only_here && h.at.elapsed() < HERE_FOR).map(|h| at(&h.ips));
    if let Some(found) = known_here.filter(|_| super::resolvers::SYSTEM_FALLBACK.load(std::sync::atomic::Ordering::Relaxed)) {
        return Ok(found);
    }
    let doh_on = ENABLED.load(std::sync::atomic::Ordering::Relaxed);
    if !skip_doh {
        if let Some((rt, client)) = doh() {
            let (client, name) = (client.clone(), key.clone());
            let keep = |ips: &[IpAddr], ttl: Duration| {
                let mut c = cache().lock().unwrap_or_else(|e| e.into_inner());
                if c.names.len() >= 4096 {
                    // Kept a day past their time (for when DoH is out), no longer.
                    c.names.retain(|_, (_, until)| *until + Duration::from_secs(24 * 60 * 60) > now);
                }
                c.names.insert(key.clone(), (ips.to_vec(), now + ttl));
            };
            let (c4, n4) = (client.clone(), key.clone());
            let answer = rt.spawn(async move { ask_all(c4, n4, Kind::A).await }).await.ok().flatten();
            match answer {
                Some(found) if !found.ips.is_empty() => {
                    keep(&found.ips, found.ttl);
                    return Ok(at(&found.ips));
                }
                // No such name on the internet: it may be this network's own.
                Some(found) if found.no_such_name && found.from_zone => return network_only(host, port).await,
                // A resolver that blocks (ads, malware) says so without the
                // zone's record: that stands, the ISP's DNS isn't asked.
                Some(found) if found.no_such_name => {
                    return Err(io::Error::new(io::ErrorKind::NotFound, format!("{host}: no such name (DNS over HTTPS)")));
                }
                // The name exists, with no IPv4 address: its IPv6 ones, over DoH too.
                Some(_) => {
                    let six = rt.spawn(async move { ask_all(client, name, Kind::Aaaa).await }).await.ok().flatten();
                    match six {
                        Some(found) if !found.ips.is_empty() => {
                            keep(&found.ips, found.ttl);
                            return Ok(at(&found.ips));
                        }
                        Some(_) => return Err(io::Error::new(io::ErrorKind::NotFound, format!("{host} has no address (DNS over HTTPS)"))),
                        None => {}
                    }
                }
                None => {}
            }
        }
        log::warn!("DNS over HTTPS unanswered for {key}; trying again in {}s", REST.as_secs());
        cache().lock().unwrap_or_else(|e| e.into_inner()).rest_until = Some(now + REST);
    }
    // DoH is out for now: the last address it gave beats the ISP's DNS, which
    // may hand out a block page.
    if doh_on {
        if let Some(ips) = stale {
            return Ok(at(&ips));
        }
    }
    plain_dns(host, port).await
}

/// The system's (unencrypted) DNS while DoH is on but couldn't answer:
/// counted, so it's never silent, and refused if the user turned it off.
async fn plain_dns(host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
    use super::resolvers::{SYSTEM_FALLBACK, SYSTEM_FALLBACKS};
    if !SYSTEM_FALLBACK.load(std::sync::atomic::Ordering::Relaxed) {
        return Err(io::Error::new(io::ErrorKind::NotFound, format!("{host}: DNS over HTTPS couldn't answer, and falling back to the system's DNS is off")));
    }
    SYSTEM_FALLBACKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let found = system(host, port).await?;
    // Before a Wi-Fi's sign-in DoH is out, and the sign-in page is often on a
    // local address: noted, so the proxy lets it through.
    if !note_here(host, &found, false) {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("{host} now points at another kind of address; refused")));
    }
    Ok(found)
}

/// The system's DNS, without block-page addresses.
async fn system(host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
    let all: Vec<SocketAddr> = tokio::net::lookup_host((host, port)).await?.collect();
    let found: Vec<SocketAddr> = all.iter().copied().filter(|a| !poisoned(&a.ip())).collect();
    if found.is_empty() {
        if !all.is_empty() {
            log::warn!("the system's DNS gave {host} a block-page address ({}); not using it", all[0].ip());
        }
        return Err(io::Error::new(io::ErrorKind::NotFound, format!("no usable address for {host}")));
    }
    Ok(found)
}

/// Which record a question asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    A,
    Aaaa,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::A => "A",
            Kind::Aaaa => "AAAA",
        }
    }
    fn code(self) -> u64 {
        match self {
            Kind::A => 1,
            Kind::Aaaa => 28,
        }
    }
}

/// A resolver's answer: the addresses, how long they may be kept, and
/// whether it said there's no such name (NXDOMAIN).
#[derive(Clone, Debug)]
pub struct Found {
    pub ips: Vec<IpAddr>,
    pub ttl: Duration,
    pub no_such_name: bool,
    /// "No such name" came with the zone's own record (SOA), as a real one
    /// does (RFC 2308); a blocking resolver's made-up one doesn't.
    pub from_zone: bool,
}

/// The first answer from the resolvers, asked a moment apart: a slow or
/// dropped query to one doesn't hold the lookup up. An empty answer (no
/// address) is still an answer; it's kept in case no one has addresses.
/// A question already sent runs on after the answer, so a slow resolver's
/// time (or timeout) is still recorded; one not yet sent isn't sent.
async fn ask_all(client: reqwest::Client, name: String, kind: Kind) -> Option<Found> {
    use std::sync::atomic::{AtomicBool, Ordering};
    let answered = std::sync::Arc::new(AtomicBool::new(false));
    let mut set = tokio::task::JoinSet::new();
    for (i, url) in super::resolvers::ordered().into_iter().enumerate() {
        let (client, name, answered) = (client.clone(), name.clone(), answered.clone());
        set.spawn(async move {
            tokio::time::sleep(STAGGER * i as u32).await;
            if answered.load(Ordering::Relaxed) {
                return None;
            }
            ask_recorded(&client, &url, &name, kind).await
        });
    }
    let mut empty = None;
    while let Some(done) = set.join_next().await {
        match done.ok().flatten() {
            Some(found) if !found.ips.is_empty() => {
                answered.store(true, Ordering::Relaxed);
                set.detach_all();
                return Some(found);
            }
            Some(none) => empty = Some(none),
            None => {}
        }
    }
    empty
}

/// One resolver's A records for `name`, and how long they may be kept.
/// [`ask`], timed and written into the resolver's record.
async fn ask_recorded(client: &reqwest::Client, url: &str, name: &str, kind: Kind) -> Option<Found> {
    use super::resolvers::{record, Outcome};
    let start = Instant::now();
    match ask(client, url, name, kind).await {
        Ok(found) => {
            record(url, Outcome::Answered(start.elapsed().as_millis().min(u128::from(u32::MAX)) as u32));
            Some(found)
        }
        Err(outcome) => {
            record(url, outcome);
            None
        }
    }
}

/// Ask every active resolver for the test names (one after another per
/// resolver, resolvers side by side), recording each; stops early when
/// `cancel` is set. Blocking; a few seconds at most.
pub fn measure(cancel: &'static std::sync::atomic::AtomicBool) {
    let Some((rt, client)) = doh() else { return };
    rt.block_on(async {
        let mut set = tokio::task::JoinSet::new();
        for url in super::resolvers::active_urls() {
            let client = client.clone();
            set.spawn(async move {
                for name in super::resolvers::TEST_NAMES {
                    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                        return;
                    }
                    let _ = ask_recorded(&client, &url, name, Kind::A).await;
                }
            });
        }
        while set.join_next().await.is_some() {}
    });
}

/// One resolver's `kind` records for `name`, and how long they may be kept;
/// or what went wrong. No such name (NXDOMAIN) is an answer, with no address.
async fn ask(client: &reqwest::Client, url: &str, name: &str, kind: Kind) -> Result<Found, super::resolvers::Outcome> {
    use super::resolvers::Outcome;
    let response = client.get(url).query(&[("name", name), ("type", kind.name())]).header("accept", "application/dns-json").send().await.map_err(|e| if e.is_timeout() { Outcome::Timeout } else { Outcome::Http })?;
    // A redirect (not followed) is a failure too.
    if !response.status().is_success() {
        return Err(Outcome::Http);
    }
    let answer: serde_json::Value = response.json().await.map_err(|e| if e.is_timeout() { Outcome::Timeout } else { Outcome::Invalid })?;
    // 0: answered; 3: no such name. Anything else is the resolver failing.
    let no_such_name = match answer.get("Status").and_then(serde_json::Value::as_u64) {
        Some(0) => false,
        Some(3) => true,
        Some(_) => return Err(Outcome::ServFail),
        None => return Err(Outcome::Invalid),
    };
    let mut ttl = u64::MAX;
    let ips: Vec<IpAddr> = answer["Answer"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter(|a| a["type"].as_u64() == Some(kind.code()))
        .filter_map(|a| {
            ttl = ttl.min(a["TTL"].as_u64().unwrap_or(300));
            a["data"].as_str()?.parse().ok()
        })
        .filter(|ip| !poisoned(ip))
        .collect();
    let from_zone = answer["Authority"].as_array().is_some_and(|a| a.iter().any(|r| r["type"].as_u64() == Some(6)));
    Ok(Found { ips, ttl: Duration::from_secs(ttl.clamp(60, 3600)), no_such_name, from_zone })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_file_lines() {
        let h = parse_hosts("# comment\n0.0.0.0 adobe.io  cc-api.adobe.io # blocked\n192.168.1.5 nas.home\n::1 localhost\n\nnot-an-ip name\n");
        assert_eq!(h.get("adobe.io"), Some(&vec!["0.0.0.0".parse().unwrap()]));
        assert_eq!(h.get("cc-api.adobe.io"), Some(&vec!["0.0.0.0".parse().unwrap()]));
        assert_eq!(h.get("nas.home"), Some(&vec!["192.168.1.5".parse().unwrap()]));
        assert!(!h.contains_key("name"));
    }

    #[test]
    fn block_pages_are_poisoned() {
        assert!(poisoned(&"195.175.254.2".parse().unwrap()));
        assert!(poisoned(&"127.0.0.1".parse().unwrap()));
        assert!(!poisoned(&"192.168.1.1".parse().unwrap()));
        assert!(!poisoned(&"162.159.135.232".parse().unwrap()));
    }

    /// A sign-in page on a local address is let through; a website turning
    /// from the internet to the local network (DNS rebinding) isn't.
    #[test]
    fn names_of_this_network() {
        let at = |ip: &str| vec![SocketAddr::new(ip.parse().unwrap(), 443)];
        assert!(!on_this_network("wifi.dorm.test"));
        assert!(note_here("wifi.dorm.test", &at("10.20.0.1"), true));
        assert!(on_this_network("WIFI.dorm.test."));
        assert!(!note_here("wifi.dorm.test", &at("93.184.216.34"), true), "changed sides");
        // Known nowhere else, yet on an internet address: still this network's.
        assert!(note_here("portal.dorm.test", &at("93.184.216.34"), true));
        assert!(on_this_network("portal.dorm.test"));
        assert!(!note_here("portal.dorm.test", &at("192.168.1.1"), true), "rebinding");
        // DoH out, an ordinary site: nothing special about it.
        assert!(note_here("site.test", &at("93.184.216.34"), false));
        assert!(!on_this_network("site.test"));
        // DoH once gave it an address: never a local one after.
        cache().lock().unwrap().names.insert("evil.test".into(), (vec!["93.184.216.34".parse().unwrap()], Instant::now()));
        assert!(!note_here("evil.test", &at("192.168.1.1"), true));
        assert!(!on_this_network("evil.test"));
    }

    /// The bug this module had: a lookup from a short-lived runtime (the
    /// start-up test) must not break lookups from the proxy's runtime.
    #[test]
    fn survives_the_runtime_that_asked_first() {
        let first = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let a = first.block_on(resolve("one.one.one.one", 443));
        drop(first);
        let second = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        let b = second.block_on(resolve("dns.google", 443));
        // Offline CI may fail both; what matters is that the second doesn't
        // fail where the first worked.
        if a.is_ok() {
            assert!(b.is_ok(), "DoH broke after the first runtime ended: {b:?}");
        }
    }
}
