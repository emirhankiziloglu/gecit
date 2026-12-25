//! TRustDPI's proxy on 127.0.0.1: SOCKS5 and HTTP (CONNECT, and plain
//! requests) on one port, told apart by the first byte. It also serves the
//! PAC file Windows' proxy setting points at (`/gecit.pac`).
//!
//! For each connection: the name is looked up over DNS over HTTPS, the
//! server is connected, and the connection's ClientHello is sent the way the
//! chosen [`Strategy`] says. Everything after that is passed along
//! untouched: the TLS itself is still between the app and the site, TRustDPI
//! can't read it.

use super::{doh, tls, Live, Stats, Strategy};
use std::collections::{HashMap, VecDeque};
use std::io;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// How long the rest of a ClientHello (or an HTTP request's head) may take.
const READ_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_HEAD: usize = 16 * 1024;
/// How long a program gets to say where it wants to go.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(30);

fn bad(what: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.into())
}

/// One accepted connection, start to end.
pub async fn handle(client: TcpStream, live: Arc<RwLock<Live>>, stats: Arc<Stats>) -> io::Result<()> {
    client.set_nodelay(true)?;
    let mut first = [0u8; 1];
    // A program that connects and says nothing doesn't hold a task forever.
    if tokio::time::timeout(HANDSHAKE_TIMEOUT, client.peek(&mut first)).await.map_err(|_| bad("nothing asked"))?? == 0 {
        return Ok(());
    }
    if first[0] == 5 {
        socks5(client, live, stats).await
    } else {
        http(client, live, stats).await
    }
}

// ---- SOCKS5 ----

const GENERAL_FAILURE: u8 = 0x01;
const HOST_UNREACHABLE: u8 = 0x04;
const REFUSED: u8 = 0x05;
const COMMAND_NOT_SUPPORTED: u8 = 0x07;
const ADDRESS_NOT_SUPPORTED: u8 = 0x08;

async fn socks_reply(client: &mut TcpStream, code: u8) -> io::Result<()> {
    client.write_all(&[5, code, 0, 1, 0, 0, 0, 0, 0, 0]).await
}

async fn socks5(mut client: TcpStream, live: Arc<RwLock<Live>>, stats: Arc<Stats>) -> io::Result<()> {
    let (host, port) = tokio::time::timeout(HANDSHAKE_TIMEOUT, socks5_request(&mut client)).await.map_err(|_| bad("SOCKS5: handshake timed out"))??;
    if is_self(&host, port, &live) {
        socks_reply(&mut client, REFUSED).await?;
        return Err(bad("SOCKS5: a connection to TRustDPI itself"));
    }
    let upstream = match connect(&host, port, &stats, 0, &live).await {
        Ok(u) => u,
        Err(e) => {
            let code = match e.kind() {
                io::ErrorKind::ConnectionRefused => REFUSED,
                io::ErrorKind::NotFound => HOST_UNREACHABLE,
                _ => GENERAL_FAILURE,
            };
            socks_reply(&mut client, code).await?;
            return Err(e);
        }
    };
    socks_reply(&mut client, 0).await?;
    relay(client, upstream, Vec::new(), &host, port, live, stats).await
}

/// The SOCKS5 greeting and request: where to connect.
async fn socks5_request(client: &mut TcpStream) -> io::Result<(String, u16)> {
    let mut head = [0u8; 2];
    client.read_exact(&mut head).await?;
    let mut methods = vec![0u8; head[1] as usize];
    client.read_exact(&mut methods).await?;
    if !methods.contains(&0) {
        client.write_all(&[5, 0xff]).await?;
        return Err(bad("SOCKS5: only no-authentication is supported"));
    }
    client.write_all(&[5, 0]).await?;

    let mut req = [0u8; 4];
    client.read_exact(&mut req).await?;
    let host = match req[3] {
        1 => {
            let mut ip = [0u8; 4];
            client.read_exact(&mut ip).await?;
            std::net::Ipv4Addr::from(ip).to_string()
        }
        3 => {
            let mut len = [0u8; 1];
            client.read_exact(&mut len).await?;
            let mut name = vec![0u8; len[0] as usize];
            client.read_exact(&mut name).await?;
            String::from_utf8(name).map_err(|_| bad("SOCKS5: bad host name"))?
        }
        4 => {
            let mut ip = [0u8; 16];
            client.read_exact(&mut ip).await?;
            std::net::Ipv6Addr::from(ip).to_string()
        }
        _ => {
            socks_reply(client, ADDRESS_NOT_SUPPORTED).await?;
            return Err(bad("SOCKS5: address type"));
        }
    };
    let mut port = [0u8; 2];
    client.read_exact(&mut port).await?;
    let port = u16::from_be_bytes(port);
    if req[1] != 1 {
        socks_reply(client, COMMAND_NOT_SUPPORTED).await?;
        return Err(bad("SOCKS5: only CONNECT is supported"));
    }
    Ok((host, port))
}

/// Whether `host:port` is this proxy itself (asked through itself, it would
/// connect to itself without end).
fn is_self(host: &str, port: u16, live: &Arc<RwLock<Live>>) -> bool {
    let own = live.read().unwrap_or_else(|e| e.into_inner()).port;
    if port != own {
        return false;
    }
    let host = host.trim_start_matches('[').trim_end_matches(']').trim_end_matches('.').to_ascii_lowercase();
    match host.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V6(v6)) => v6.is_loopback() || v6.is_unspecified() || v6.to_ipv4_mapped().is_some_and(|v4| v4.is_loopback() || v4.is_unspecified()),
        Ok(std::net::IpAddr::V4(v4)) => v4.is_loopback() || v4.is_unspecified(),
        Err(_) => host == "localhost" || host.ends_with(".localhost"),
    }
}

// ---- HTTP ----

/// An HTTP request's head, read whole, and what came after it.
async fn read_head(client: &mut TcpStream) -> io::Result<(String, Vec<u8>)> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 2048];
    loop {
        let n = tokio::time::timeout(READ_TIMEOUT, client.read(&mut chunk)).await.map_err(|_| bad("HTTP: request head timed out"))??;
        if n == 0 {
            return Err(bad("HTTP: closed before the request head ended"));
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            let rest = buf.split_off(end + 4);
            return Ok((String::from_utf8_lossy(&buf).into_owned(), rest));
        }
        if buf.len() > MAX_HEAD {
            return Err(bad("HTTP: request head too large"));
        }
    }
}

/// `host:port` (or `[v6]:port`) with `default` when there's no port.
fn split_authority(authority: &str, default: u16) -> Option<(String, u16)> {
    let authority = authority.rsplit_once('@').map_or(authority, |(_, a)| a);
    if let Some(rest) = authority.strip_prefix('[') {
        let (host, after) = rest.split_once(']')?;
        let port = match after.strip_prefix(':') {
            Some(p) => p.parse().ok()?,
            None if after.is_empty() => default,
            None => return None,
        };
        return Some((host.to_string(), port));
    }
    let found = match authority.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse().ok()?),
        None => (authority.to_string(), default),
    };
    Some(found).filter(|(h, _)| !h.is_empty())
}

async fn respond(client: &mut TcpStream, status: &str, content_type: &str, body: &str) -> io::Result<()> {
    let head = format!("HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n", body.len());
    client.write_all(head.as_bytes()).await?;
    client.write_all(body.as_bytes()).await?;
    client.shutdown().await
}

async fn http(mut client: TcpStream, live: Arc<RwLock<Live>>, stats: Arc<Stats>) -> io::Result<()> {
    let (head, rest) = read_head(&mut client).await?;
    let line = head.lines().next().unwrap_or_default();
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());

    if method.eq_ignore_ascii_case("CONNECT") {
        let Some((host, port)) = split_authority(target, 443) else {
            return respond(&mut client, "400 Bad Request", "text/plain", "bad CONNECT target\n").await;
        };
        if is_self(&host, port, &live) {
            return respond(&mut client, "508 Loop Detected", "text/plain", "TRustDPI: that's TRustDPI itself\n").await;
        }
        let upstream = match connect(&host, port, &stats, 0, &live).await {
            Ok(u) => u,
            Err(e) => {
                let _ = respond(&mut client, "502 Bad Gateway", "text/plain", &format!("TRustDPI couldn't reach {host}:{port}: {e}\n")).await;
                return Err(e);
            }
        };
        client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n").await?;
        return relay(client, upstream, rest, &host, port, live, stats).await;
    }

    // Asked of the proxy itself: the PAC file, or a short status page. Only
    // under this PC's own names: a page on some other name that resolves to
    // 127.0.0.1 (DNS rebinding) mustn't read the site lists.
    if target.starts_with('/') {
        if !local_host_header(&head) {
            return respond(&mut client, "403 Forbidden", "text/plain", "TRustDPI: forbidden\n").await;
        }
        let (port, pac) = {
            let l = live.read().unwrap_or_else(|e| e.into_inner());
            (l.port, super::pac(l.port, &l.domains, &l.direct_list(), l.https_upgrade, l.route_all))
        };
        return if target.starts_with("/gecit.pac") || target.starts_with("/proxy.pac") {
            respond(&mut client, "200 OK", "application/x-ns-proxy-autoconfig", &pac).await
        } else {
            let body = format!("TRustDPI {} is running. SOCKS5 and HTTP proxy: 127.0.0.1:{port}\n", env!("CARGO_PKG_VERSION"));
            respond(&mut client, "200 OK", "text/plain; charset=utf-8", &body).await
        };
    }

    // A plain http:// request in absolute form, which servers accept as it is
    // (RFC 9112 §3.2.2): passed along whole.
    let Some(after_scheme) = target.strip_prefix("http://") else {
        return respond(&mut client, "400 Bad Request", "text/plain", "TRustDPI: unsupported request\n").await;
    };
    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or_default();
    let Some((host, port)) = split_authority(authority, 80) else {
        return respond(&mut client, "400 Bad Request", "text/plain", "bad request target\n").await;
    };
    if is_self(&host, port, &live) {
        return respond(&mut client, "508 Loop Detected", "text/plain", "TRustDPI: that's TRustDPI itself\n").await;
    }
    // A download over HTTPS instead, when the server can.
    let (upgrade, strategy, excluded) = {
        let l = live.read().unwrap_or_else(|e| e.into_inner());
        (l.https_upgrade, l.strategy, l.excluded(&host))
    };
    // Only a request with nothing after its head (no body, nothing
    // pipelined): the HTTPS try sends just the head.
    if upgrade && !excluded && port == 80 && super::upgrade::upgradable(method) && rest.is_empty() && !has_body(&head) {
        if let Some((tls, answer)) = super::upgrade::try_https(&host, &super::upgrade::origin_form(&head, &host, port), strategy).await {
            stats.note(&host);
            log::debug!("{host}: HTTP request fetched over HTTPS");
            client.write_all(&answer).await?;
            return pipe(client, tls, &stats).await;
        }
    }
    let mut upstream = match connect(&host, port, &stats, 0, &live).await {
        Ok(u) => u,
        Err(e) => {
            let _ = respond(&mut client, "502 Bad Gateway", "text/plain", &format!("TRustDPI couldn't reach {host}:{port}: {e}\n")).await;
            return Err(e);
        }
    };
    // One request per connection, so every request's Host is disguised
    // (an excluded site's or this network's own isn't: it gets the request as it was, but for
    // the proxy's own headers).
    let mut out = disguise_http(&head, true);
    if excluded || doh::on_this_network(&host) {
        out = out.replacen("\r\nhOSt:", "\r\nHost:", 1);
    }
    upstream.write_all(out.as_bytes()).await?;
    upstream.write_all(&rest).await?;
    stats.note(&host);
    pipe(client, upstream, &stats).await
}

/// A plain HTTP request head with its Host header's name in mixed case
/// (`hOSt:`): header names are case-insensitive, so servers read it the
/// same, but filters matching `Host:` miss it (ByeDPI's `--mod-http=h`).
/// `close`: ask for the connection to end after the answer.
fn disguise_http(head: &str, close: bool) -> String {
    let mut out = String::with_capacity(head.len() + 20);
    for (i, line) in head.split("\r\n").enumerate() {
        if i > 0 && line.is_empty() {
            break;
        }
        let name = line.split(':').next().unwrap_or_default().trim().to_ascii_lowercase();
        if i > 0 && close && (name == "connection" || name == "proxy-connection" || name == "keep-alive") {
            continue;
        }
        // Meant for a proxy, never for the site.
        if i > 0 && name == "proxy-authorization" {
            continue;
        }
        if i > 0 && name == "host" {
            out.push_str("hOSt:");
            out.push_str(line.split_once(':').map_or("", |(_, v)| v));
        } else {
            out.push_str(line);
        }
        out.push_str("\r\n");
    }
    if close {
        out.push_str("Connection: close\r\n");
    }
    out.push_str("\r\n");
    out
}

/// Whether the request's Host (if any) is this PC: 127.0.0.1, localhost, ::1.
fn local_host_header(head: &str) -> bool {
    let Some(value) = head.split("\r\n").skip(1).find_map(|l| l.split_once(':').filter(|(n, _)| n.trim().eq_ignore_ascii_case("host")).map(|(_, v)| v.trim().to_ascii_lowercase())) else {
        return true;
    };
    let host = split_authority(&value, 80).map(|(h, _)| h).unwrap_or(value);
    matches!(host.as_str(), "127.0.0.1" | "localhost" | "::1")
}

/// Whether a request head says a body follows.
fn has_body(head: &str) -> bool {
    head.split("\r\n").skip(1).any(|line| {
        let (name, value) = line.split_once(':').unwrap_or((line, ""));
        let name = name.trim().to_ascii_lowercase();
        (name == "content-length" && value.trim() != "0") || name == "transfer-encoding"
    })
}

/// Whether `data` starts like a plain HTTP request whose head is all there.
fn http_request_head(data: &[u8]) -> Option<usize> {
    const METHODS: [&[u8]; 8] = [b"GET ", b"POST ", b"HEAD ", b"PUT ", b"DELETE ", b"OPTIONS ", b"PATCH ", b"CONNECT "];
    if !METHODS.iter().any(|m| data.starts_with(m)) {
        return None;
    }
    data.windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4)
}

// ---- Both ----

/// A connection to `host:port`, the name looked up over DoH. `turn`: which
/// try this is; each starts at the next address.
async fn connect(host: &str, port: u16, stats: &Stats, turn: usize, live: &Arc<RwLock<Live>>) -> io::Result<TcpStream> {
    let excluded = live.read().unwrap_or_else(|e| e.into_inner()).excluded(host);
    let found = if excluded { doh::resolve_direct(host, port).await } else { doh::resolve(host, port).await };
    let mut addrs = found.inspect_err(|e| {
        stats.failed.fetch_add(1, Ordering::Relaxed);
        note_failure(host, e);
    })?;
    // A name pointing at this PC or the home network: a website could use
    // that to reach the modem's page through TRustDPI, past the browser's
    // guard against it. Asked for by address, or excluded by the user, fine;
    // so is a name only this network knows (a Wi-Fi's sign-in page).
    let literal = host.trim_start_matches('[').trim_end_matches(']').parse::<std::net::IpAddr>().is_ok();
    // A name the user pinned in the hosts file is theirs to point anywhere.
    if !literal && !doh::in_hosts_file(host) && !excluded && !doh::on_this_network(host) {
        let before = addrs.len();
        addrs.retain(|a| !local_address(&a.ip()));
        if addrs.is_empty() && before > 0 {
            stats.failed.fetch_add(1, Ordering::Relaxed);
            note_failure(host, &io::Error::other("points at a local network address; refused"));
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("{host} points at a local network address; add it to TRustDPI's “Keep out of TRustDPI” list to open it")));
        }
    }
    let mut last = None;
    let start = if addrs.is_empty() { 0 } else { turn % addrs.len() };
    for addr in addrs.iter().cycle().skip(start).take(addrs.len().min(4)) {
        match tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(addr)).await {
            Ok(Ok(s)) => {
                s.set_nodelay(true)?;
                keep_alive(&s);
                return Ok(s);
            }
            Ok(Err(e)) => last = Some(e),
            Err(_) => last = Some(io::Error::new(io::ErrorKind::TimedOut, "connect timed out")),
        }
    }
    stats.failed.fetch_add(1, Ordering::Relaxed);
    let e = last.unwrap_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("no address for {host}")));
    note_failure(host, &e);
    Err(e)
}

/// A failed connection in the log, once per site every 10 minutes (the
/// dashboard only counts them).
fn note_failure(host: &str, e: &io::Error) {
    static SEEN: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();
    let mut seen = SEEN.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    // Many sites failing at once (a blocklist): start over rather than scan.
    if seen.len() >= 1024 {
        seen.clear();
    }
    if seen.get(host).is_some_and(|at| at.elapsed() < Duration::from_secs(600)) {
        return;
    }
    seen.insert(host.to_string(), Instant::now());
    log::info!("{host}: couldn't connect ({e})");
}

/// This PC, the home network, or a link-local address.
pub fn local_address(ip: &std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => v4.is_private() || v4.is_loopback() || v4.is_link_local() || v4.is_unspecified(),
        std::net::IpAddr::V6(v6) => {
            let first = v6.segments()[0];
            v6.is_loopback() || v6.is_unspecified() || (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80 || v6.to_ipv4_mapped().is_some_and(|v4| local_address(&std::net::IpAddr::V4(v4)))
        }
    }
}

/// The first flight (the ClientHello, sent the strategy's way), then both
/// directions untouched.
async fn relay(mut client: TcpStream, mut upstream: TcpStream, mut first: Vec<u8>, host: &str, port: u16, live: Arc<RwLock<Live>>, stats: Arc<Stats>) -> io::Result<()> {
    stats.note(host);
    let key = super::host_key(host, port);
    if first.is_empty() {
        // TLS clients speak first; should the server instead, just relay.
        let mut buf = vec![0u8; 16 * 1024];
        let n = tokio::select! {
            r = client.read(&mut buf) => r?,
            _ = upstream.readable() => 0,
        };
        buf.truncate(n);
        first = buf;
    }
    // A TLS record's 5-byte header can come in pieces too.
    while first.first() == Some(&0x16) && first.len() < 5 {
        let mut more = [0u8; 5];
        let got = tokio::time::timeout(READ_TIMEOUT, client.read(&mut more[..5 - first.len()])).await.map_err(|_| bad("ClientHello timed out"))??;
        if got == 0 {
            return Ok(());
        }
        first.extend_from_slice(&more[..got]);
    }
    if let Some(want) = tls::record_len(&first) {
        while first.len() < want {
            let mut more = vec![0u8; want - first.len()];
            let got = tokio::time::timeout(READ_TIMEOUT, client.read(&mut more)).await.map_err(|_| bad("ClientHello timed out"))??;
            if got == 0 {
                return Ok(());
            }
            first.extend_from_slice(&more[..got]);
        }
        let (chosen, listed, excluded) = {
            let l = live.read().unwrap_or_else(|e| e.into_inner());
            (l.strategy, l.listed(host), l.excluded(host) || doh::on_this_network(host))
        };
        let (hello, rest) = first.split_at(want);
        if excluded {
            // Kept out of TRustDPI by the user, yet sent here (a program using
            // the manual proxy), or this network's own name, which no filter
            // is in front of: passed along untouched.
            upstream.write_all(&first).await?;
            return pipe(client, upstream, &stats).await;
        }
        if !tls::whole_handshake(hello) {
            // A ClientHello going on in more records (very large): waiting
            // for the server's answer before passing the rest would stall it.
            send_hello(&mut upstream, hello, rest, chosen).await?;
            return pipe(client, upstream, &stats).await;
        }
        let way = learned(&key).unwrap_or(chosen);
        let mut plan = attempts(way, listed);
        if way == Strategy::None && chosen != Strategy::None {
            // Learned "as it is" for this server; should that stop working,
            // the chosen ways still come after.
            for s in attempts(chosen, listed) {
                if !plan.contains(&s) {
                    plan.push(s);
                }
            }
            plan.truncate(4);
        }
        let mut plan: VecDeque<Strategy> = plan.into();
        let mut tried: Vec<Strategy> = Vec::new();
        let mut upstream = Some(upstream);
        while let Some(strategy) = plan.pop_front() {
            let turn = tried.len();
            tried.push(strategy);
            let last = plan.is_empty();
            let up = match upstream.take() {
                Some(up) => Ok(up),
                None => connect(host, port, &stats, turn, &live).await,
            };
            let mut up = match up {
                Ok(up) => up,
                Err(e) if last => return Err(e),
                Err(e) => {
                    log::debug!("{host}:{port}: reconnecting failed ({e})");
                    continue;
                }
            };
            if let Err(e) = send_hello(&mut up, hello, rest, strategy).await {
                if last {
                    return Err(e);
                }
                log::debug!("{host}:{port}: ClientHello as {} not sent ({e})", strategy.label());
                continue;
            }
            // The server's first answer, or a sign the ClientHello was
            // stopped: a reset, the connection closed, or silence. Out of
            // other ways, it gets as long as it needs.
            let wait = if last {
                LAST_ANSWER
            } else if listed {
                FIRST_ANSWER
            } else {
                OTHER_FIRST_ANSWER
            };
            let mut reply = vec![0u8; 16 * 1024];
            let why = match tokio::time::timeout(wait, up.read(&mut reply)).await {
                Ok(Ok(n)) if n > 0 => {
                    let refused = refuses_split_hello(&reply[..n], strategy);
                    let then: Vec<Strategy> = if refused { whole_hello_ways(&tried) } else { Vec::new() };
                    if then.is_empty() {
                        if turn > 0 {
                            log::info!("{host}:{port}: no answer as {}; {} worked", tried[0].label(), strategy.label());
                        }
                        learn(&key, strategy, chosen);
                        client.write_all(&reply[..n]).await?;
                        return pipe(client, up, &stats).await;
                    }
                    // This server won't take a ClientHello in pieces of TLS
                    // records; other record splits won't do either.
                    plan = then.into();
                    "a TLS alert".to_string()
                }
                Ok(Ok(_)) => "closed".to_string(),
                Ok(Err(e)) => e.to_string(),
                Err(_) => format!("nothing in {:.1}s", wait.as_secs_f32()),
            };
            if plan.is_empty() && !why.starts_with("nothing") && strategy.splits_records() {
                // Turned away straight off each time: possibly the server,
                // not a filter, refusing the split.
                plan = whole_hello_ways(&tried).into();
            }
            log::debug!("{host}:{port}: ClientHello for {} as {} unanswered ({why}); trying again", tls::sni(hello).unwrap_or("(no name)"), strategy.label());
        }
        return Ok(());
    } else if let Some(end) = http_request_head(&first) {
        // Plain HTTP through a tunnel (SOCKS5 or CONNECT to port 80): over
        // HTTPS when the server can, else as it is with the Host disguised.
        let (upgrade, strategy, excluded) = {
            let l = live.read().unwrap_or_else(|e| e.into_inner());
            (l.https_upgrade, l.strategy, l.excluded(host) || doh::on_this_network(host))
        };
        if excluded {
            upstream.write_all(&first).await?;
            return pipe(client, upstream, &stats).await;
        }
        let head_text = String::from_utf8_lossy(&first[..end]).into_owned();
        let method = head_text.split(' ').next().unwrap_or_default();
        if upgrade && port == 80 && super::upgrade::upgradable(method) && first.len() == end && !has_body(&head_text) {
            if let Some((mut tls, answer)) = super::upgrade::try_https(host, &super::upgrade::origin_form(&head_text, host, port), strategy).await {
                log::debug!("{host}: HTTP request (tunnel) fetched over HTTPS");
                drop(upstream);
                tls.write_all(&first[end..]).await?;
                client.write_all(&answer).await?;
                return pipe(client, tls, &stats).await;
            }
        }
        let head = disguise_http(&String::from_utf8_lossy(&first[..end]), false);
        upstream.write_all(head.as_bytes()).await?;
        upstream.write_all(&first[end..]).await?;
    } else if !first.is_empty() {
        upstream.write_all(&first).await?;
    }
    pipe(client, upstream, &stats).await
}

/// TCP keepalive on a connection to a site: after 30 s of silence, a probe
/// every 10 s. The program's own keepalive only reaches TRustDPI (the
/// loopback side); without this, a quiet connection (Discord's to its image
/// server, say) is dropped by the network after a few minutes without
/// either end hearing of it, and the next request on it hangs ~20 s. With
/// it, the network keeps the connection, or a dead one is found and closed
/// so the program opens a new one at once.
pub(crate) fn keep_alive(s: &TcpStream) {
    let ka = socket2::TcpKeepalive::new().with_time(Duration::from_secs(30)).with_interval(Duration::from_secs(10));
    if let Err(e) = socket2::SockRef::from(s).set_tcp_keepalive(&ka) {
        log::debug!("TCP keepalive not set: {e}");
    }
}

/// Both directions untouched until either side closes; counted (open
/// connections, bytes each way) for the cockpit, nothing else.
async fn pipe<U: AsyncRead + AsyncWrite + Unpin>(client: TcpStream, mut upstream: U, stats: &Arc<Stats>) -> io::Result<()> {
    stats.active.fetch_add(1, Ordering::Relaxed);
    let _open = Open(stats.clone());
    let mut client = Counted { inner: client, stats: stats.clone() };
    tokio::io::copy_bidirectional(&mut client, &mut upstream).await.map(|_| ())
}

/// One open relayed connection, while it lives.
struct Open(Arc<Stats>);

impl Drop for Open {
    fn drop(&mut self) {
        self.0.active.fetch_sub(1, Ordering::Relaxed);
    }
}

/// The program's side of a connection: what's read from it went up, what's
/// written to it came down.
struct Counted {
    inner: TcpStream,
    stats: Arc<Stats>,
}

impl AsyncRead for Counted {
    fn poll_read(self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>, buf: &mut tokio::io::ReadBuf<'_>) -> std::task::Poll<io::Result<()>> {
        let this = self.get_mut();
        let before = buf.filled().len();
        let r = std::pin::Pin::new(&mut this.inner).poll_read(cx, buf);
        if let std::task::Poll::Ready(Ok(())) = &r {
            this.stats.up.fetch_add((buf.filled().len() - before) as u64, Ordering::Relaxed);
        }
        r
    }
}

impl AsyncWrite for Counted {
    fn poll_write(self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>, buf: &[u8]) -> std::task::Poll<io::Result<usize>> {
        let this = self.get_mut();
        let r = std::pin::Pin::new(&mut this.inner).poll_write(cx, buf);
        if let std::task::Poll::Ready(Ok(n)) = &r {
            this.stats.down.fetch_add(*n as u64, Ordering::Relaxed);
        }
        r
    }
    fn poll_flush(self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<io::Result<()>> {
        std::pin::Pin::new(&mut self.get_mut().inner).poll_flush(cx)
    }
    fn poll_shutdown(self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<io::Result<()>> {
        std::pin::Pin::new(&mut self.get_mut().inner).poll_shutdown(cx)
    }
}

// ---- Trying again ----
//
// A filter doesn't stop every ClientHello the same way every time, and a
// way that works for one server can fail for another. So a ClientHello the
// server doesn't answer in a few seconds (reset, closed, or silence) is
// sent again on a new connection, the next way, before the app notices.
// The app's TLS hasn't started yet, so nothing is lost. A way that worked
// after the chosen one failed is used first for that server for a while.
//
// Not every server takes a ClientHello in several TLS records: some answer
// with an alert, some (Microsoft's, with a browser's big post-quantum
// ClientHello) say nothing. For a listed site that's most likely the filter,
// so the other TLS-record ways come next; for any other site (all-sites
// mode) the ClientHello goes whole next, split across TCP segments, then as
// it is.

/// How long a server gets to answer a ClientHello before it's sent again.
const FIRST_ANSWER: Duration = Duration::from_secs(4);
/// The same for a site off the list: a whole ClientHello comes next, and
/// that's fine for any server that isn't filtered.
const OTHER_FIRST_ANSWER: Duration = Duration::from_millis(2500);
/// How long the last way tried gets.
const LAST_ANSWER: Duration = Duration::from_secs(60);
/// How long a way found by trying again is kept for its server.
const LEARNED_FOR: Duration = Duration::from_secs(10 * 60);
/// How long it's kept when the server refused the TLS-record split (that's
/// how the server is, not a filter's mood).
const WHOLE_LEARNED_FOR: Duration = Duration::from_secs(6 * 60 * 60);

/// Some servers answer a ClientHello split into several TLS records with a
/// fatal alert (it's allowed, but many TLS stacks never accept it).
fn refuses_split_hello(reply: &[u8], strategy: Strategy) -> bool {
    reply.first() == Some(&0x15) && strategy.splits_records()
}

/// For a server that refuses a ClientHello in pieces of TLS records: the
/// ClientHello in one record split across TCP segments, then as it is.
fn whole_hello_ways(tried: &[Strategy]) -> Vec<Strategy> {
    [Strategy::TcpSni, Strategy::None].into_iter().filter(|s| !tried.contains(s)).collect()
}

/// The ways to try for one connection: `first`, then for a `listed` site
/// the other TLS-record ones, for any other the whole-ClientHello ones and
/// one more TLS-record way (with no bypass chosen, just that).
fn attempts(first: Strategy, listed: bool) -> Vec<Strategy> {
    if first == Strategy::None {
        return vec![first];
    }
    let records = [Strategy::TlsrecSniOneSegment, Strategy::TlsrecSni, Strategy::TlsrecMulti];
    let (next, len) = if listed { (records.to_vec(), 3) } else { ([Strategy::TcpSni, Strategy::None].into_iter().chain(records).collect(), 4) };
    let mut plan = vec![first];
    for s in next {
        if !plan.contains(&s) {
            plan.push(s);
        }
    }
    plan.truncate(len);
    plan
}

/// Per server: the way that worked after the chosen one didn't, and until when.
fn learned_ways() -> &'static Mutex<HashMap<String, (Strategy, Instant)>> {
    static L: OnceLock<Mutex<HashMap<String, (Strategy, Instant)>>> = OnceLock::new();
    L.get_or_init(Default::default)
}

/// The way that last worked for `key` after the chosen one didn't.
fn learned(key: &str) -> Option<Strategy> {
    let ways = learned_ways().lock().unwrap_or_else(|e| e.into_inner());
    ways.get(key).filter(|(_, until)| Instant::now() < *until).map(|(s, _)| *s)
}

fn learn(key: &str, worked: Strategy, chosen: Strategy) {
    let mut ways = learned_ways().lock().unwrap_or_else(|e| e.into_inner());
    if worked == chosen {
        ways.remove(key);
    } else {
        let keep = if chosen.splits_records() && !worked.splits_records() { WHOLE_LEARNED_FOR } else { LEARNED_FOR };
        if ways.len() >= 2048 {
            let now = Instant::now();
            ways.retain(|_, (_, until)| *until > now);
        }
        ways.insert(key.to_string(), (worked, Instant::now() + keep));
    }
}

/// The ways learned and still in use, counted per way (no sites).
pub fn learned_counts() -> Vec<(Strategy, usize)> {
    let now = Instant::now();
    let ways = learned_ways().lock().unwrap_or_else(|e| e.into_inner());
    let mut counts: Vec<(Strategy, usize)> = Vec::new();
    for (s, until) in ways.values() {
        if *until > now {
            match counts.iter_mut().find(|(x, _)| x == s) {
                Some((_, n)) => *n += 1,
                None => counts.push((*s, 1)),
            }
        }
    }
    counts.sort_by_key(|c| std::cmp::Reverse(c.1));
    counts
}

/// Everything learned goes (the strategy was changed).
pub fn forget_learned_ways() {
    learned_ways().lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// The ClientHello the `strategy`'s way, then whatever followed it.
async fn send_hello(up: &mut TcpStream, hello: &[u8], rest: &[u8], strategy: Strategy) -> io::Result<()> {
    for w in strategy.writes(hello) {
        up.write_all(&w).await?;
        up.flush().await?;
    }
    up.write_all(rest).await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cockpit's counters: a relayed connection is open while it lives,
    /// and the bytes each way are counted from the program's side.
    #[test]
    fn pipe_counts_bytes_and_open_connections() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let stats = Arc::new(Stats::default());
            let program_side = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let server_side = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let (pa, sa) = (program_side.local_addr().unwrap(), server_side.local_addr().unwrap());
            let mut program = TcpStream::connect(pa).await.unwrap();
            let (client, _) = program_side.accept().await.unwrap();
            let upstream = TcpStream::connect(sa).await.unwrap();
            let (mut server, _) = server_side.accept().await.unwrap();
            let s = stats.clone();
            let relay = tokio::spawn(async move { pipe(client, upstream, &s).await });
            program.write_all(&[1u8; 1000]).await.unwrap();
            let mut got = vec![0u8; 1000];
            server.read_exact(&mut got).await.unwrap();
            server.write_all(&[2u8; 5000]).await.unwrap();
            let mut back = vec![0u8; 5000];
            program.read_exact(&mut back).await.unwrap();
            assert_eq!(stats.active.load(Ordering::Relaxed), 1);
            drop(program);
            drop(server);
            let _ = relay.await;
            assert_eq!(stats.up.load(Ordering::Relaxed), 1000);
            assert_eq!(stats.down.load(Ordering::Relaxed), 5000);
            assert_eq!(stats.active.load(Ordering::Relaxed), 0);
        });
    }

    #[test]
    fn host_header_disguised() {
        let head = "GET http://discord.com/ HTTP/1.1\r\nHost: discord.com\r\nProxy-Connection: keep-alive\r\nAccept: */*\r\n\r\n";
        assert_eq!(disguise_http(head, true), "GET http://discord.com/ HTTP/1.1\r\nhOSt: discord.com\r\nAccept: */*\r\nConnection: close\r\n\r\n");
        let head = "GET / HTTP/1.1\r\nhost: discord.com\r\nConnection: keep-alive\r\n\r\n";
        assert_eq!(disguise_http(head, false), "GET / HTTP/1.1\r\nhOSt: discord.com\r\nConnection: keep-alive\r\n\r\n");
        assert_eq!(http_request_head(head.as_bytes()), Some(head.len()));
        assert_eq!(http_request_head(b"\x16\x03\x01"), None);
        let head = "GET http://a.com/ HTTP/1.1\r\nHost: a.com\r\nProxy-Authorization: Basic eDp5\r\n\r\n";
        assert!(!disguise_http(head, true).contains("eDp5"));
    }

    #[test]
    fn local_addresses_and_hosts() {
        for ip in ["192.168.1.1", "10.0.0.2", "127.0.0.1", "169.254.1.1", "::1", "fd00::1", "fe80::1", "::ffff:192.168.0.1"] {
            assert!(local_address(&ip.parse().unwrap()), "{ip}");
        }
        for ip in ["162.159.135.232", "2606:4700::1111"] {
            assert!(!local_address(&ip.parse().unwrap()), "{ip}");
        }
        assert!(local_host_header("GET /gecit.pac HTTP/1.1\r\nHost: 127.0.0.1:10801\r\n\r\n"));
        assert!(local_host_header("GET / HTTP/1.1\r\nhost: localhost\r\n\r\n"));
        assert!(local_host_header("GET / HTTP/1.0\r\n\r\n"));
        assert!(!local_host_header("GET /gecit.pac HTTP/1.1\r\nHost: evil.example:10801\r\n\r\n"));
    }

    #[test]
    fn bodies_and_loops() {
        assert!(!has_body("GET / HTTP/1.1\r\nHost: a\r\n\r\n"));
        assert!(!has_body("GET / HTTP/1.1\r\nContent-Length: 0\r\n\r\n"));
        assert!(has_body("GET / HTTP/1.1\r\ncontent-length: 12\r\n\r\n"));
        assert!(has_body("GET / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n"));
        let live = Arc::new(RwLock::new(Live { port: 10801, strategy: Strategy::TlsrecSni, domains: Vec::new(), excluded: Vec::new(), https_upgrade: false, route_all: true, gaming_safe: false }));
        assert!(is_self("127.0.0.1", 10801, &live));
        assert!(is_self("LOCALHOST", 10801, &live));
        assert!(is_self("[::1]", 10801, &live));
        assert!(is_self("[::ffff:127.0.0.1]", 10801, &live));
        assert!(is_self("127.0.0.2", 10801, &live));
        assert!(!is_self("127.0.0.1", 10802, &live));
        assert!(!is_self("discord.com", 10801, &live));
    }

    /// A ClientHello bigger than one TLS record goes through whole, without
    /// waiting for an answer to its first record.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_client_hello_in_two_records_isnt_held_up() {
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let server_port = server.local_addr().unwrap().port();
        // A handshake message of 300 bytes, in records of 200 and 104.
        let mut msg = vec![1u8, 0, 1, 40];
        msg.resize(304, 7);
        let mut flight = vec![0x16, 3, 1, 0, 200];
        flight.extend_from_slice(&msg[..200]);
        flight.extend_from_slice(&[0x16, 3, 1, 0, 104]);
        flight.extend_from_slice(&msg[200..]);
        let want = flight.len();
        tokio::spawn(async move {
            let (mut s, _) = server.accept().await.unwrap();
            let mut got = Vec::new();
            let mut buf = vec![0u8; 4096];
            while got.len() < want {
                let n = s.read(&mut buf).await.unwrap();
                if n == 0 {
                    break;
                }
                got.extend_from_slice(&buf[..n]);
            }
            s.write_all(b"\x16\x03\x03ok").await.unwrap();
            tokio::time::sleep(Duration::from_secs(2)).await;
        });

        let mut app = app_through_proxy(server_port, true).await;
        app.write_all(&flight[..205]).await.unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        app.write_all(&flight[205..]).await.unwrap();
        let mut answer = [0u8; 5];
        tokio::time::timeout(Duration::from_secs(3), app.read_exact(&mut answer)).await.expect("held up").unwrap();
        assert_eq!(&answer, b"\x16\x03\x03ok");
    }

    #[test]
    fn fallbacks_are_the_other_tls_record_ways() {
        use Strategy::*;
        assert_eq!(attempts(TlsrecSni, true), vec![TlsrecSni, TlsrecSniOneSegment, TlsrecMulti]);
        assert_eq!(attempts(TlsrecSniOneSegment, true), vec![TlsrecSniOneSegment, TlsrecSni, TlsrecMulti]);
        assert_eq!(attempts(TcpSni, true), vec![TcpSni, TlsrecSniOneSegment, TlsrecSni]);
        assert_eq!(attempts(None, true), vec![None]);
    }

    #[test]
    fn other_sites_fall_back_to_a_whole_client_hello() {
        use Strategy::*;
        assert_eq!(attempts(TlsrecSni, false), vec![TlsrecSni, TcpSni, None, TlsrecSniOneSegment]);
        assert_eq!(attempts(TcpSni, false), vec![TcpSni, None, TlsrecSniOneSegment, TlsrecSni]);
        assert_eq!(attempts(None, false), vec![None]);
        assert_eq!(whole_hello_ways(&[TlsrecSni, TcpSni]), vec![None]);
    }

    #[test]
    fn listed_sites() {
        let live = |all| Live { port: 1, strategy: Strategy::TlsrecSni, domains: vec!["discord.com".into()], excluded: vec!["bank.com.tr".into()], https_upgrade: false, route_all: all, gaming_safe: false };
        assert!(live(true).listed("discord.com"));
        assert!(live(true).listed("Gateway.Discord.com."));
        assert!(!live(true).listed("notdiscord.com"));
        assert!(!live(true).listed("microsoft.com"));
        assert!(!live(false).listed("microsoft.com"));
        assert!(live(true).excluded("online.bank.com.tr") && !live(true).excluded("discord.com"));
    }

    /// A ClientHello the server drops (as a filter's reset would) is sent
    /// again on a new connection; the app only sees the answer.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_dropped_client_hello_is_sent_again() {
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let server_port = server.local_addr().unwrap().port();
        tokio::spawn(async move {
            for turn in 0..2 {
                let (mut s, _) = server.accept().await.unwrap();
                let mut buf = vec![0u8; 4096];
                while let Ok(Ok(n)) = tokio::time::timeout(Duration::from_millis(300), s.read(&mut buf)).await {
                    if n == 0 {
                        break;
                    }
                }
                if turn == 1 {
                    s.write_all(b"\x16\x03\x03hi").await.unwrap();
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            }
        });

        let mut app = app_through_proxy(server_port, true).await;
        app.write_all(&tls::probe_hello("discord.com")).await.unwrap();
        let mut answer = [0u8; 5];
        tokio::time::timeout(Duration::from_secs(10), app.read_exact(&mut answer)).await.expect("no answer").unwrap();
        assert_eq!(&answer, b"\x16\x03\x03hi");
        assert_eq!(learned(&format!("127.0.0.1:{server_port}")), Some(Strategy::TlsrecSniOneSegment));
    }

    /// A server that answers a ClientHello in several TLS records with an
    /// alert gets it in one record (split across TCP segments) instead.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_server_refusing_split_records_gets_one_record() {
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let server_port = server.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let (mut s, _) = server.accept().await.unwrap();
                let mut got = Vec::new();
                let mut buf = vec![0u8; 4096];
                while let Ok(Ok(n)) = tokio::time::timeout(Duration::from_millis(300), s.read(&mut buf)).await {
                    if n == 0 {
                        break;
                    }
                    got.extend_from_slice(&buf[..n]);
                }
                if tls::record_len(&got) == Some(got.len()) {
                    s.write_all(b"\x16\x03\x03ok").await.unwrap();
                    tokio::time::sleep(Duration::from_secs(2)).await;
                } else {
                    // handshake_failure, like nginx/OpenSSL builds that refuse it
                    s.write_all(b"\x15\x03\x03\x00\x02\x02\x28").await.unwrap();
                }
            }
        });

        let mut app = app_through_proxy(server_port, true).await;
        app.write_all(&tls::probe_hello("example.com")).await.unwrap();
        let mut answer = [0u8; 5];
        tokio::time::timeout(Duration::from_secs(10), app.read_exact(&mut answer)).await.expect("no answer").unwrap();
        assert_eq!(&answer, b"\x16\x03\x03ok");
        assert_eq!(learned(&format!("127.0.0.1:{server_port}")), Some(Strategy::TcpSni));
    }

    /// A site off the list whose server says nothing to a ClientHello in
    /// several TLS records gets it whole next.
    #[tokio::test(flavor = "multi_thread")]
    async fn another_site_silent_to_split_records_gets_one_record() {
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let server_port = server.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let (mut s, _) = server.accept().await.unwrap();
                tokio::spawn(async move {
                    let mut got = Vec::new();
                    let mut buf = vec![0u8; 4096];
                    while let Ok(Ok(n)) = tokio::time::timeout(Duration::from_millis(300), s.read(&mut buf)).await {
                        if n == 0 {
                            break;
                        }
                        got.extend_from_slice(&buf[..n]);
                    }
                    if tls::record_len(&got) == Some(got.len()) {
                        s.write_all(b"ok").await.unwrap();
                    }
                    tokio::time::sleep(Duration::from_secs(8)).await;
                });
            }
        });

        let mut app = app_through_proxy(server_port, false).await;
        app.write_all(&tls::probe_hello("example.org")).await.unwrap();
        let mut answer = [0u8; 5];
        tokio::time::timeout(Duration::from_secs(10), app.read_exact(&mut answer)).await.expect("no answer").unwrap();
        assert_eq!(&answer, b"ok");
        assert_eq!(learned(&format!("127.0.0.1:{server_port}")), Some(Strategy::TcpSni));
    }

    /// An app connected through a proxy (tlsrec-sni, all sites) to the
    /// server on `server_port`, the tunnel set up; `listed`, the server is
    /// one of the proxy's sites.
    async fn app_through_proxy(server_port: u16, listed: bool) -> TcpStream {
        let proxy = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy_addr = proxy.local_addr().unwrap();
        let domains = if listed { vec!["127.0.0.1".to_string()] } else { Vec::new() };
        let live = Arc::new(RwLock::new(Live { port: proxy_addr.port(), strategy: Strategy::TlsrecSni, domains, excluded: Vec::new(), https_upgrade: false, route_all: true, gaming_safe: false }));
        tokio::spawn(async move {
            let (c, _) = proxy.accept().await.unwrap();
            let _ = handle(c, live, Arc::new(Stats::default())).await;
        });

        let mut app = TcpStream::connect(proxy_addr).await.unwrap();
        app.write_all(format!("CONNECT 127.0.0.1:{server_port} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes()).await.unwrap();
        let mut established = Vec::new();
        while !established.ends_with(b"\r\n\r\n") {
            let mut b = [0u8; 1];
            app.read_exact(&mut b).await.unwrap();
            established.push(b[0]);
        }
        assert!(established.starts_with(b"HTTP/1.1 200"));
        app
    }

    #[test]
    fn authorities() {
        assert_eq!(split_authority("discord.com:443", 80), Some(("discord.com".into(), 443)));
        assert_eq!(split_authority("discord.com", 80), Some(("discord.com".into(), 80)));
        assert_eq!(split_authority("[::1]:8080", 80), Some(("::1".into(), 8080)));
        assert_eq!(split_authority("[::1]", 443), Some(("::1".into(), 443)));
        assert_eq!(split_authority("user:pw@example.com:81", 80), Some(("example.com".into(), 81)));
        assert_eq!(split_authority(":443", 80), None);
        assert_eq!(split_authority("x:notaport", 80), None);
    }
}
