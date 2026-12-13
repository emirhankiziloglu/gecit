//! The ways TRustDPI can send a connection's first TLS message (the ClientHello)
//! so a DPI box can't read the server name in it.
//!
//! Which one works depends on the ISP's equipment. On Türk Telekom's network
//! (December 2026) a ClientHello cut into two TLS records gets through, and
//! one cut into two TCP segments does not; [`crate::engine::probe`] tries them
//! all in a couple of seconds and picks the first that works.

use super::tls;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Strategy {
    /// Nothing changed (to see whether a site is blocked at all).
    None,
    /// Two TLS records, cut after the server name's first letter, each in a
    /// TCP segment of its own. ByeDPI `--tlsrec 1+s --split`.
    #[default]
    TlsrecSni,
    /// The same two records in one TCP segment. ByeDPI `--tlsrec 1+s`.
    TlsrecSniOneSegment,
    /// Four records: after the handshake type, after the name's first
    /// letter and in the middle of the name; each in its own segment.
    TlsrecMulti,
    /// One record, sent as two TCP segments cut after the name's first
    /// letter. ByeDPI `--split 1+s`.
    TcpSni,
}

impl Strategy {
    /// The strategies that try to get past a block, best first.
    pub const BYPASSES: [Strategy; 4] = [Strategy::TlsrecSni, Strategy::TlsrecSniOneSegment, Strategy::TlsrecMulti, Strategy::TcpSni];

    pub fn label(self) -> &'static str {
        match self {
            Strategy::None => "none",
            Strategy::TlsrecSni => "tlsrec-sni",
            Strategy::TlsrecSniOneSegment => "tlsrec-sni-one-segment",
            Strategy::TlsrecMulti => "tlsrec-multi",
            Strategy::TcpSni => "tcp-sni",
        }
    }

    /// Whether the ClientHello goes out in more than one TLS record.
    pub fn splits_records(self) -> bool {
        matches!(self, Strategy::TlsrecSni | Strategy::TlsrecSniOneSegment | Strategy::TlsrecMulti)
    }

    pub fn from_label(s: &str) -> Option<Strategy> {
        [Strategy::None].into_iter().chain(Self::BYPASSES).find(|x| x.label() == s)
    }

    /// The writes to send `hello` (one whole ClientHello record) as: each
    /// element goes out in a `write` of its own, with Nagle off, so in a TCP
    /// segment of its own.
    pub fn writes(self, hello: &[u8]) -> Vec<Vec<u8>> {
        let span = tls::sni_span(hello);
        // The name's first letter, as an offset into the record's payload.
        let sni_cut = span.map_or(1, |(start, _)| start - 5 + 1);
        match self {
            Strategy::None => vec![hello.to_vec()],
            Strategy::TlsrecSni => tls::split_records(hello, &[sni_cut]),
            Strategy::TlsrecSniOneSegment => vec![tls::split_records(hello, &[sni_cut]).concat()],
            Strategy::TlsrecMulti => {
                let mid = span.map_or(sni_cut + 1, |(start, len)| start - 5 + (len / 2).max(2));
                tls::split_records(hello, &[1, sni_cut, mid])
            }
            Strategy::TcpSni => match span {
                Some((start, _)) if start + 1 < hello.len() => vec![hello[..start + 1].to_vec(), hello[start + 1..].to_vec()],
                _ => vec![hello[..1].to_vec(), hello[1..].to_vec()],
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_strategy_sends_the_same_handshake() {
        let hello = tls::probe_hello("gateway.discord.gg");
        for s in [Strategy::None].into_iter().chain(Strategy::BYPASSES) {
            let writes = s.writes(&hello);
            let bytes = writes.concat();
            // Record headers aside, the handshake bytes are the original's.
            let mut handshake = Vec::new();
            let mut i = 0;
            if s == Strategy::None || s == Strategy::TcpSni {
                assert_eq!(bytes, hello, "{s:?}");
                continue;
            }
            while i < bytes.len() {
                let len = tls::record_len(&bytes[i..]).expect("a record");
                handshake.extend_from_slice(&bytes[i + 5..i + len]);
                i += len;
            }
            assert_eq!(handshake, hello[5..], "{s:?}");
        }
    }

    #[test]
    fn labels_round_trip() {
        for s in [Strategy::None].into_iter().chain(Strategy::BYPASSES) {
            assert_eq!(Strategy::from_label(s.label()), Some(s));
        }
    }

    #[test]
    fn writes_per_strategy() {
        let hello = tls::probe_hello("discord.com");
        assert_eq!(Strategy::TlsrecSni.writes(&hello).len(), 2);
        assert_eq!(Strategy::TlsrecSniOneSegment.writes(&hello).len(), 1);
        assert_eq!(Strategy::TlsrecMulti.writes(&hello).len(), 4);
        assert_eq!(Strategy::TcpSni.writes(&hello).len(), 2);
    }
}
