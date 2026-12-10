//! The TLS side of the DPI bypass: finding the server name in a ClientHello,
//! and cutting the ClientHello's TLS record into several records so the name
//! never sits whole in one.
//!
//! A censor's DPI box reads the server name (SNI) out of the first TLS record
//! of a connection and resets the connection when it is a blocked one. Most
//! of them read a single record: when the name starts in one record and ends
//! in the next, they let the connection through. TLS allows a handshake
//! message to be split over records (RFC 8446 §5.1), so the server reads the
//! same ClientHello either way, and the handshake (and its transcript) is
//! untouched.

/// A TLS handshake record (content type 22).
const HANDSHAKE: u8 = 0x16;
/// A handshake message's type: ClientHello.
const CLIENT_HELLO: u8 = 0x01;
/// The server_name extension.
const SERVER_NAME: u16 = 0x0000;

fn u16_at(b: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]) as usize)
}

/// Whether a handshake `record` (header included) holds its whole first
/// message: a ClientHello bigger than one record goes on in the next ones.
pub fn whole_handshake(record: &[u8]) -> bool {
    if record.len() < 9 {
        return false;
    }
    let len = (record[6] as usize) << 16 | (record[7] as usize) << 8 | record[8] as usize;
    4 + len <= record.len() - 5
}

/// Whether `data` starts like a TLS handshake record (a ClientHello's), and
/// the length of that whole record (header included).
pub fn record_len(data: &[u8]) -> Option<usize> {
    if data.len() < 5 || data[0] != HANDSHAKE || data[1] != 3 {
        return None;
    }
    Some(5 + u16_at(data, 3)?)
}

/// Where the host name of a ClientHello record's server_name extension is:
/// its first byte's index in `record` and its length.
pub fn sni_span(record: &[u8]) -> Option<(usize, usize)> {
    let len = record_len(record)?;
    let record = record.get(..len)?;
    // Record header (5), handshake type (1) and length (3), version (2), random (32).
    let mut i = 5;
    if *record.get(i)? != CLIENT_HELLO {
        return None;
    }
    i += 4 + 2 + 32;
    i += 1 + *record.get(i)? as usize; // session id
    i += 2 + u16_at(record, i)?; // cipher suites
    i += 1 + *record.get(i)? as usize; // compression methods
    let end = (i + 2 + u16_at(record, i)?).min(record.len());
    i += 2;
    while i + 4 <= end {
        let (kind, size) = (u16_at(record, i)? as u16, u16_at(record, i + 2)?);
        let data = i + 4;
        if kind == SERVER_NAME {
            // List length (2), name type (1), name length (2), name.
            let name_len = u16_at(record, data + 3)?;
            let start = data + 5;
            return (*record.get(data + 2)? == 0 && start + name_len <= end && name_len > 0).then_some((start, name_len));
        }
        i = data + size;
    }
    None
}

/// The server name a ClientHello record asks for (for the log).
pub fn sni(record: &[u8]) -> Option<&str> {
    let (start, len) = sni_span(record)?;
    std::str::from_utf8(&record[start..start + len]).ok()
}

/// `record` (one whole TLS handshake record) as several records, cut at
/// `cuts` (offsets into the record's payload, the handshake bytes). Cuts out
/// of range or out of order are skipped. Anything that isn't one whole
/// handshake record comes back as it is, in one piece.
pub fn split_records(record: &[u8], cuts: &[usize]) -> Vec<Vec<u8>> {
    let Some(len) = record_len(record).filter(|&l| l == record.len() && l > 6) else {
        return vec![record.to_vec()];
    };
    let payload = &record[5..len];
    let piece = |bytes: &[u8]| {
        let mut r = Vec::with_capacity(5 + bytes.len());
        r.extend_from_slice(&record[..3]);
        r.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
        r.extend_from_slice(bytes);
        r
    };
    let mut out = Vec::new();
    let mut from = 0;
    for &cut in cuts {
        if cut > from && cut < payload.len() {
            out.push(piece(&payload[from..cut]));
            from = cut;
        }
    }
    out.push(piece(&payload[from..]));
    out
}

/// `record` (one whole ClientHello record) as two records cut after the
/// server name's first letter, or after the handshake's first byte when it
/// has no server name (ByeDPI's `--tlsrec 1+s`).
#[cfg(test)]
pub fn split_client_hello(record: &[u8]) -> Vec<Vec<u8>> {
    let cut = sni_span(record).map_or(1, |(start, _)| start - 5 + 1);
    split_records(record, &[cut])
}

/// A plain TLS 1.2 ClientHello for `host`: what the reachability check sends
/// to see whether a censor resets a connection that names `host`. Any
/// answer from the server (a ServerHello or an alert) means it got through.
pub fn probe_hello(host: &str) -> Vec<u8> {
    fn ext(out: &mut Vec<u8>, kind: u16, data: &[u8]) {
        out.extend_from_slice(&kind.to_be_bytes());
        out.extend_from_slice(&(data.len() as u16).to_be_bytes());
        out.extend_from_slice(data);
    }
    let name = host.as_bytes();
    let mut sni = Vec::new();
    sni.extend_from_slice(&((name.len() + 3) as u16).to_be_bytes());
    sni.push(0);
    sni.extend_from_slice(&(name.len() as u16).to_be_bytes());
    sni.extend_from_slice(name);
    let mut exts = Vec::new();
    ext(&mut exts, SERVER_NAME, &sni);
    // x25519, secp256r1, secp384r1.
    ext(&mut exts, 0x000a, &[0, 6, 0, 0x1d, 0, 0x17, 0, 0x18]);
    ext(&mut exts, 0x000b, &[1, 0]);
    // ECDSA P-256 SHA-256, RSA-PSS SHA-256, RSA PKCS#1 SHA-256, ECDSA P-384 SHA-384.
    ext(&mut exts, 0x000d, &[0, 8, 4, 3, 8, 4, 4, 1, 5, 3]);
    ext(&mut exts, 0x0010, b"\x00\x09\x08http/1.1");

    let mut body = vec![3, 3];
    let mut seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0x9e37_79b9, |d| d.as_nanos() as u64) | 1;
    for _ in 0..32 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        body.push(seed as u8);
    }
    body.push(0);
    // ECDHE ECDSA/RSA with AES-GCM and ChaCha20-Poly1305.
    body.extend_from_slice(&[0, 12, 0xc0, 0x2b, 0xc0, 0x2f, 0xc0, 0x2c, 0xc0, 0x30, 0xcc, 0xa9, 0xcc, 0xa8]);
    body.extend_from_slice(&[1, 0]);
    body.extend_from_slice(&(exts.len() as u16).to_be_bytes());
    body.extend_from_slice(&exts);

    let mut record = vec![HANDSHAKE, 3, 1];
    record.extend_from_slice(&((body.len() + 4) as u16).to_be_bytes());
    record.push(CLIENT_HELLO);
    record.extend_from_slice(&(body.len() as u32).to_be_bytes()[1..]);
    record.extend_from_slice(&body);
    record
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_handshakes() {
        let hello = probe_hello("discord.com");
        assert!(whole_handshake(&hello));
        let mut cut = vec![0x16, 3, 1, 0, 8, 1, 0, 1, 0];
        cut.extend_from_slice(&[0; 4]);
        assert!(!whole_handshake(&cut));
        assert!(!whole_handshake(&[0x16, 3, 1]));
    }

    #[test]
    fn finds_the_name_in_a_client_hello() {
        let hello = probe_hello("discord.com");
        assert_eq!(record_len(&hello), Some(hello.len()));
        assert_eq!(sni(&hello), Some("discord.com"));
    }

    #[test]
    fn cuts_after_the_names_first_letter() {
        let hello = probe_hello("gateway.discord.gg");
        let (start, _) = sni_span(&hello).unwrap();
        let parts = split_client_hello(&hello);
        assert_eq!(parts.len(), 2);
        // Each piece is a handshake record of its own, with the original's version.
        for p in &parts {
            assert_eq!(record_len(p), Some(p.len()));
            assert_eq!(&p[..3], &hello[..3]);
        }
        // The first ends on the name's first letter; the second holds the rest of it.
        assert_eq!(*parts[0].last().unwrap(), b'g');
        assert!(parts[1][5..].starts_with(b"ateway.discord.gg"));
        assert_eq!(parts[0].len() - 5, start - 5 + 1);
        // Joined back, the handshake bytes are the original's.
        let joined: Vec<u8> = parts.iter().flat_map(|p| p[5..].to_vec()).collect();
        assert_eq!(joined, hello[5..]);
    }

    #[test]
    fn several_cuts() {
        let hello = probe_hello("discord.com");
        let (start, len) = sni_span(&hello).unwrap();
        let p = start - 5;
        let parts = split_records(&hello, &[1, p + 1, p + len / 2, 0, p + 1, 99_999]);
        assert_eq!(parts.len(), 4);
        let joined: Vec<u8> = parts.iter().flat_map(|p| p[5..].to_vec()).collect();
        assert_eq!(joined, hello[5..]);
    }

    #[test]
    fn leaves_anything_else_whole() {
        let get = b"GET / HTTP/1.1\r\nHost: discord.com\r\n\r\n".to_vec();
        assert_eq!(split_client_hello(&get), vec![get.clone()]);
        let mut short = probe_hello("discord.com");
        short.pop();
        assert_eq!(split_client_hello(&short).len(), 1);
    }
}
