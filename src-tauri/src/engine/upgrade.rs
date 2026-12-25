//! HTTP downloads fetched over HTTPS.
//!
//! Türk Telekom slows unencrypted HTTP (port 80) to a crawl: on the same line
//! in December 2026 a file from dl.google.com came at 0.28 MB/s over HTTP and
//! 62 MB/s over HTTPS. Most download servers (CDNs: Google, Fastly, Akamai,
//! Cloudflare) serve the same files over both, so when an app asks TRustDPI for
//! an `http://` address, TRustDPI asks the same server for it over HTTPS and
//! hands the answer back as plain HTTP. The app sees nothing different.
//!
//! Only GET and HEAD are upgraded (downloads; nothing with a body). When the
//! server has no HTTPS, its certificate doesn't check out, or it answers the
//! HTTPS request with an error (4xx/5xx), the request goes over plain HTTP as
//! before. The TLS ClientHello is sent the way the chosen strategy says, so a
//! blocked site's name is hidden here too.

use super::desync::Strategy;
use super::{doh, tls};
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::TcpStream;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_HEAD: usize = 64 * 1024;

/// A stream whose first write, when it is one whole TLS record (the
/// ClientHello), goes out the strategy's way; everything else passes through.
pub struct Desync<S> {
    inner: S,
    strategy: Strategy,
    first: bool,
    queue: Vec<Vec<u8>>,
    at: (usize, usize),
    queued_len: usize,
}

impl<S> Desync<S> {
    pub fn new(inner: S, strategy: Strategy) -> Self {
        Desync { inner, strategy, first: true, queue: Vec::new(), at: (0, 0), queued_len: 0 }
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Desync<S> {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        if this.queue.is_empty() {
            if std::mem::take(&mut this.first) && tls::record_len(buf) == Some(buf.len()) {
                this.queue = this.strategy.writes(buf);
                this.at = (0, 0);
                this.queued_len = buf.len();
            } else {
                return Pin::new(&mut this.inner).poll_write(cx, buf);
            }
        }
        // The pieces one by one, each flushed (with Nagle off, a segment each).
        while this.at.0 < this.queue.len() {
            let piece = &this.queue[this.at.0][this.at.1..];
            match Pin::new(&mut this.inner).poll_write(cx, piece) {
                Poll::Ready(Ok(n)) => {
                    this.at.1 += n;
                    if this.at.1 == this.queue[this.at.0].len() {
                        this.at = (this.at.0 + 1, 0);
                        if let Poll::Ready(Err(e)) = Pin::new(&mut this.inner).poll_flush(cx) {
                            return Poll::Ready(Err(e));
                        }
                    }
                }
                other => return other,
            }
        }
        this.queue.clear();
        Poll::Ready(Ok(this.queued_len))
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_shutdown(cx)
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Desync<S> {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_read(cx, buf)
    }
}

pub type Upgraded = tokio_native_tls::TlsStream<Desync<TcpStream>>;

/// Whether a request with this method may be upgraded.
pub fn upgradable(method: &str) -> bool {
    method.eq_ignore_ascii_case("GET") || method.eq_ignore_ascii_case("HEAD")
}

/// A request head in absolute form (`GET http://host/path HTTP/1.1`, as sent
/// to a proxy) in origin form (`GET /path HTTP/1.1`), without proxy headers
/// and with a Host header. Origin-form heads come back as they are, minus
/// the proxy headers.
pub fn origin_form(head: &str, host: &str, port: u16) -> String {
    let mut out = String::with_capacity(head.len());
    let mut has_host = false;
    for (i, line) in head.split("\r\n").enumerate() {
        if i == 0 {
            let mut parts = line.splitn(3, ' ');
            let (method, target, version) = (parts.next().unwrap_or(""), parts.next().unwrap_or("/"), parts.next().unwrap_or("HTTP/1.1"));
            let path = match target.strip_prefix("http://") {
                Some(rest) => match rest.find(['/', '?']) {
                    Some(i) if rest.as_bytes()[i] == b'/' => rest[i..].to_string(),
                    Some(i) => format!("/{}", &rest[i..]),
                    None => "/".to_string(),
                },
                None => target.to_string(),
            };
            out.push_str(&format!("{method} {path} {version}\r\n"));
            continue;
        }
        if line.is_empty() {
            break;
        }
        let name = line.split(':').next().unwrap_or_default().trim().to_ascii_lowercase();
        // One request per connection: should the program reuse it, its next
        // request (maybe for another site) mustn't reach this server.
        if name == "proxy-connection" || name == "proxy-authorization" || name == "connection" || name == "keep-alive" {
            continue;
        }
        if name == "host" {
            has_host = true;
        }
        out.push_str(line);
        out.push_str("\r\n");
    }
    if !has_host {
        if port == 80 {
            out.push_str(&format!("Host: {host}\r\n"))
        } else {
            out.push_str(&format!("Host: {host}:{port}\r\n"))
        }
    }
    out.push_str("Connection: close\r\n\r\n");
    out
}

/// An HTTP response head's status code.
pub fn status_of(head: &[u8]) -> Option<u16> {
    let line = head.split(|b| *b == b'\n').next()?;
    let text = std::str::from_utf8(line).ok()?;
    let mut parts = text.split_whitespace();
    parts.next().filter(|v| v.starts_with("HTTP/"))?;
    parts.next()?.parse().ok()
}

/// Send `request` (an origin-form head) to `host` over HTTPS. The answer's
/// head (and whatever came with it) and the stream, unless the server can't
/// do HTTPS or answered with an error, in which case the caller goes on over
/// plain HTTP.
pub async fn try_https(host: &str, request: &str, strategy: Strategy) -> Option<(Upgraded, Vec<u8>)> {
    if connectivity_check(host) || no_https_recently(host) {
        return None;
    }
    let result = attempt(host, request, strategy).await;
    // With DoH out nothing was tried: that says nothing about the server.
    if result.is_none() && !doh::out() {
        remember_no_https(host);
    }
    result
}

/// Addresses systems and browsers fetch over plain HTTP to notice a Wi-Fi's
/// sign-in page: over HTTPS the redirect to it would never come.
fn connectivity_check(host: &str) -> bool {
    const CHECKS: [&str; 7] = ["msftconnecttest.com", "msftncsi.com", "captive.apple.com", "detectportal.firefox.com", "connectivitycheck.gstatic.com", "connectivitycheck.android.com", "neverssl.com"];
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    CHECKS.iter().any(|d| host == *d || host.strip_suffix(d).is_some_and(|sub| sub.ends_with('.')))
}

/// Servers that couldn't do it lately, so the next requests don't wait for
/// another failed try: when they were found out.
fn no_https() -> &'static std::sync::Mutex<std::collections::HashMap<String, std::time::Instant>> {
    static M: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, std::time::Instant>>> = std::sync::OnceLock::new();
    M.get_or_init(Default::default)
}

const NO_HTTPS_FOR: Duration = Duration::from_secs(600);

fn no_https_recently(host: &str) -> bool {
    let mut m = no_https().lock().unwrap_or_else(|e| e.into_inner());
    m.retain(|_, at| at.elapsed() < NO_HTTPS_FOR);
    m.contains_key(&host.to_ascii_lowercase())
}

fn remember_no_https(host: &str) {
    no_https().lock().unwrap_or_else(|e| e.into_inner()).insert(host.to_ascii_lowercase(), std::time::Instant::now());
}

async fn attempt(host: &str, request: &str, strategy: Strategy) -> Option<(Upgraded, Vec<u8>)> {
    let attempt = async {
        let addrs = doh::resolve(host, 443).await.ok()?;
        // DoH out: likely a Wi-Fi waiting for its sign-in, which answers plain
        // HTTP only; trying HTTPS would hold its page up for many seconds.
        if doh::out() {
            return None;
        }
        let mut tcp = None;
        // Not to this PC or the home network by a name (see proxy::connect).
        for addr in addrs.iter().filter(|a| !super::proxy::local_address(&a.ip())).take(3) {
            if let Ok(Ok(s)) = tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(addr)).await {
                super::proxy::keep_alive(&s);
                tcp = Some(s);
                break;
            }
        }
        let tcp = tcp?;
        tcp.set_nodelay(true).ok()?;
        let connector = tokio_native_tls::TlsConnector::from(native_tls::TlsConnector::new().ok()?);
        let mut stream = connector.connect(host, Desync::new(tcp, strategy)).await.map_err(|e| log::debug!("https upgrade: {host}: TLS failed: {e}")).ok()?;
        stream.write_all(request.as_bytes()).await.ok()?;
        stream.flush().await.ok()?;
        // The answer's head, to see whether it's an error.
        let mut got = Vec::with_capacity(4096);
        let mut chunk = [0u8; 8192];
        loop {
            let n = stream.read(&mut chunk).await.ok()?;
            if n == 0 {
                return None;
            }
            got.extend_from_slice(&chunk[..n]);
            if got.windows(4).any(|w| w == b"\r\n\r\n") {
                break;
            }
            if got.len() > MAX_HEAD {
                return None;
            }
        }
        match status_of(&got) {
            Some(code) if code < 400 => Some((stream, got)),
            code => {
                log::debug!("https upgrade: {host} answered {code:?} over HTTPS; using HTTP");
                None
            }
        }
    };
    tokio::time::timeout(ANSWER_TIMEOUT, attempt).await.ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absolute_to_origin_form() {
        let head = "GET http://dl.google.com/linux/x.deb?a=1 HTTP/1.1\r\nHost: dl.google.com\r\nProxy-Connection: keep-alive\r\nRange: bytes=0-99\r\n\r\n";
        assert_eq!(origin_form(head, "dl.google.com", 80), "GET /linux/x.deb?a=1 HTTP/1.1\r\nHost: dl.google.com\r\nRange: bytes=0-99\r\nConnection: close\r\n\r\n");
        let head = "GET http://example.com HTTP/1.1\r\nAccept: */*\r\n\r\n";
        assert_eq!(origin_form(head, "example.com", 80), "GET / HTTP/1.1\r\nAccept: */*\r\nHost: example.com\r\nConnection: close\r\n\r\n");
        let head = "HEAD http://example.com?x HTTP/1.1\r\nHost: example.com\r\n\r\n";
        assert_eq!(origin_form(head, "example.com", 80), "HEAD /?x HTTP/1.1\r\nHost: example.com\r\nConnection: close\r\n\r\n");
        let head = "GET /a HTTP/1.1\r\nHost: example.com\r\nConnection: keep-alive\r\n\r\n";
        assert_eq!(origin_form(head, "example.com", 80), "GET /a HTTP/1.1\r\nHost: example.com\r\nConnection: close\r\n\r\n");
    }

    #[test]
    fn sign_in_checks_stay_http() {
        assert!(connectivity_check("www.msftconnecttest.com") && connectivity_check("captive.apple.com") && connectivity_check("NEVERSSL.com."));
        assert!(!connectivity_check("apple.com") && !connectivity_check("notneverssl.com"));
    }

    #[test]
    fn status_codes() {
        assert_eq!(status_of(b"HTTP/1.1 206 Partial Content\r\n"), Some(206));
        assert_eq!(status_of(b"HTTP/1.1 404 Not Found\r\n\r\n"), Some(404));
        assert_eq!(status_of(b"garbage"), None);
        assert!(upgradable("get") && upgradable("HEAD") && !upgradable("POST"));
    }
}
