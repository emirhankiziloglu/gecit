//! Network profiles: each network TRustDPI has been on, by an ID that says
//! nothing about it (a salted hash of its subnet; the salt is random and
//! never leaves this computer, so the same network has another ID on another
//! computer), with the last method that got past its filter.
//!
//! Back on a known network, with automatic choice on, that method is used at
//! once; the test still runs and has the last word.
//!
//! Known limit: two networks with the same IPv4 /24 (two homes both on
//! 192.168.1.x) look like one. The cost is a few seconds with the other
//! network's method until the test answers; nothing else is shared. Kept in networks.json
//! next to config.json, at most [`MAX`] networks (the least recently seen go).

use crate::engine::desync::Strategy;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::{Mutex, OnceLock};

pub const MAX: usize = 20;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Profile {
    pub id: String,
    /// The user's name for it; empty: unnamed.
    pub name: String,
    /// The last method that got past this network's filter (last known good).
    pub good: Option<Strategy>,
    /// When that was found (ms since the epoch).
    pub good_at: u64,
    /// The filter caught an unchanged ClientHello at the last test.
    pub blocked: Option<bool>,
    /// When TRustDPI was last on it (ms since the epoch).
    pub seen_at: u64,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Store {
    salt: String,
    profiles: Vec<Profile>,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn file() -> Option<std::path::PathBuf> {
    if cfg!(test) {
        return None;
    }
    crate::config::dir().map(|d| d.join("networks.json"))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn new_salt() -> String {
    let mut h = Sha256::new();
    h.update(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()).to_le_bytes());
    h.update(std::process::id().to_le_bytes());
    let local = 0u8;
    h.update((&local as *const u8 as usize).to_le_bytes());
    if let Ok(exe) = std::env::current_exe() {
        h.update(exe.to_string_lossy().as_bytes());
    }
    hex(&h.finalize())
}

fn store() -> &'static Mutex<Store> {
    static S: OnceLock<Mutex<Store>> = OnceLock::new();
    S.get_or_init(|| {
        let mut s: Store = file().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()).unwrap_or_default();
        if s.salt.len() < 32 {
            s.salt = new_salt();
            s.profiles.clear();
            save(&s);
        }
        Mutex::new(s)
    })
}

fn save(s: &Store) {
    let Some(f) = file() else { return };
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = f.with_extension("json.tmp");
    if let Ok(text) = serde_json::to_string_pretty(s) {
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &f);
        }
    }
}

/// The network part of a fingerprint: an IPv4 address's /24 (DHCP hands
/// out another last number now and then), an IPv6 /64 as it is.
pub fn network_of(fingerprint: &str) -> String {
    match fingerprint.parse::<std::net::Ipv4Addr>() {
        Ok(ip) => {
            let o = ip.octets();
            format!("{}.{}.{}.0/24", o[0], o[1], o[2])
        }
        Err(_) => fingerprint.to_string(),
    }
}

fn id_with(salt: &str, fingerprint: &str) -> String {
    let mut h = Sha256::new();
    h.update(salt.as_bytes());
    h.update(b"|");
    h.update(network_of(fingerprint).as_bytes());
    hex(&h.finalize()[..6])
}

/// The ID of the network with this fingerprint.
pub fn id_for(fingerprint: &str) -> String {
    let s = store().lock().unwrap_or_else(|e| e.into_inner());
    id_with(&s.salt, fingerprint)
}

/// The network this computer is on now; None: offline.
pub fn current_id() -> Option<String> {
    crate::system::network_fingerprint().map(|fp| id_for(&fp))
}

fn touch<'a>(s: &'a mut Store, id: &str) -> &'a mut Profile {
    if !s.profiles.iter().any(|p| p.id == id) {
        if s.profiles.len() >= MAX {
            // The least recently seen goes.
            if let Some(i) = s.profiles.iter().enumerate().min_by_key(|(_, p)| p.seen_at).map(|(i, _)| i) {
                s.profiles.remove(i);
            }
        }
        s.profiles.push(Profile { id: id.to_string(), ..Default::default() });
    }
    let p = s.profiles.iter_mut().find(|p| p.id == id).expect("just added");
    p.seen_at = now_ms();
    p
}

/// TRustDPI is on network `id` now; its profile.
pub fn seen(id: &str) -> Profile {
    let mut s = store().lock().unwrap_or_else(|e| e.into_inner());
    let p = touch(&mut s, id).clone();
    save(&s);
    p
}

/// A test on network `id` finished: `best` got past its filter (None: no
/// method did, the last known good stays).
pub fn record(id: &str, best: Option<Strategy>, blocked: bool) {
    let mut s = store().lock().unwrap_or_else(|e| e.into_inner());
    let p = touch(&mut s, id);
    p.blocked = Some(blocked);
    if let Some(b) = best {
        p.good = Some(b);
        p.good_at = now_ms();
    }
    save(&s);
}

pub fn get(id: &str) -> Option<Profile> {
    store().lock().unwrap_or_else(|e| e.into_inner()).profiles.iter().find(|p| p.id == id).cloned()
}

/// Every known network, most recently seen first.
pub fn list() -> Vec<Profile> {
    let mut l = store().lock().unwrap_or_else(|e| e.into_inner()).profiles.clone();
    l.sort_by_key(|p| std::cmp::Reverse(p.seen_at));
    l
}

pub fn rename(id: &str, name: &str) -> Result<(), String> {
    let name: String = name.trim().chars().filter(|c| !c.is_control()).take(40).collect();
    let mut s = store().lock().unwrap_or_else(|e| e.into_inner());
    let p = s.profiles.iter_mut().find(|p| p.id == id).ok_or("no such network")?;
    p.name = name;
    save(&s);
    Ok(())
}

pub fn forget(id: &str) {
    let mut s = store().lock().unwrap_or_else(|e| e.into_inner());
    s.profiles.retain(|p| p.id != id);
    save(&s);
}

/// For the settings export: the profiles, without the salt (IDs only match
/// on this computer anyway).
pub fn export() -> Vec<Profile> {
    list()
}

/// From a settings export: names and last known good methods for networks
/// this computer knows by the same ID (an export from this computer);
/// newer wins. How many were taken.
pub fn import(profiles: &[Profile]) -> usize {
    let mut s = store().lock().unwrap_or_else(|e| e.into_inner());
    let mut n = 0;
    for p in profiles.iter().filter(|p| p.id.len() == 12 && p.id.chars().all(|c| c.is_ascii_hexdigit())) {
        let room = s.profiles.len() < MAX;
        match s.profiles.iter_mut().find(|q| q.id == p.id) {
            Some(q) => {
                if q.name.is_empty() {
                    q.name = p.name.chars().take(40).collect();
                }
                if p.good_at > q.good_at {
                    q.good = p.good;
                    q.good_at = p.good_at;
                }
            }
            None if room => {
                let mut p = p.clone();
                p.name = p.name.chars().take(40).collect();
                s.profiles.push(p);
            }
            None => continue,
        }
        n += 1;
    }
    save(&s);
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_say_nothing_and_follow_the_subnet() {
        assert_eq!(network_of("192.168.1.23"), "192.168.1.0/24");
        assert_eq!(network_of("2a02:ff0:1:2::/64"), "2a02:ff0:1:2::/64");
        let a = id_with("salt-one", "192.168.1.23");
        assert_eq!(a, id_with("salt-one", "192.168.1.77"), "same /24, same network");
        assert_ne!(a, id_with("salt-one", "192.168.2.23"));
        assert_ne!(a, id_with("salt-two", "192.168.1.23"), "another computer, another ID");
        assert_eq!(a.len(), 12);
        assert!(!a.contains("192"));
    }

    #[test]
    fn last_known_good_and_the_cap() {
        let id = id_for("10.9.8.7");
        record(&id, Some(Strategy::TcpSni), true);
        let p = get(&id).unwrap();
        assert_eq!((p.good, p.blocked), (Some(Strategy::TcpSni), Some(true)));
        // A test where nothing worked keeps the last known good.
        record(&id, None, true);
        assert_eq!(get(&id).unwrap().good, Some(Strategy::TcpSni));
        rename(&id, "  Ev\u{7}  ").unwrap();
        assert_eq!(get(&id).unwrap().name, "Ev");
        for i in 0..(MAX + 5) {
            std::thread::sleep(std::time::Duration::from_millis(1));
            seen(&id_for(&format!("172.31.{i}.1")));
        }
        assert!(list().len() <= MAX);
        forget(&id);
        assert!(get(&id).is_none());
    }
}
