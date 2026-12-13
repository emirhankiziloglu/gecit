//! Where a site's traffic goes, and why: one ordered set of rules, the same
//! the PAC file applies (see [`super::pac`]), so "Why this route?" can't
//! disagree with what happens.
//!
//! Order (first match wins):
//! 1. a local name or address (plain host name, localhost, *.local, a
//!    private or link-local IPv4 literal): direct;
//! 2. blocked in the hosts file (0.0.0.0): TRustDPI refuses it, as the
//!    system would;
//! 3. Gaming Safe Mode's game services, when on: direct;
//! 4. the user's exceptions: direct;
//! 5. all-sites mode: through TRustDPI;
//! 6. a listed site: through TRustDPI;
//! 7. an http:// address with HTTPS upgrade on: through TRustDPI;
//! 8. anything else: direct.
//!
//! The system proxy setting being off overrides all of it for programs that
//! follow it. Nothing here is per program: the PAC file only sees names.

use super::Live;
use serde::Serialize;

/// Game launchers and services: they aren't blocked, and some misbehave
/// behind a proxy. Gaming Safe Mode sends their web traffic directly. (Game
/// traffic itself is UDP and never goes through TRustDPI anyway.)
pub const GAMING_DOMAINS: [&str; 30] = [
    "steampowered.com",
    "steamcommunity.com",
    "steamcontent.com",
    "steamserver.net",
    "steamstatic.com",
    "steamgames.com",
    "valvesoftware.com",
    "epicgames.com",
    "epicgames.dev",
    "unrealengine.com",
    "riotgames.com",
    "riotcdn.net",
    "leagueoflegends.com",
    "playvalorant.com",
    "battle.net",
    "blizzard.com",
    "ea.com",
    "origin.com",
    "ubisoft.com",
    "ubi.com",
    "xboxlive.com",
    "playstation.net",
    "playstation.com",
    "rockstargames.com",
    "faceit.com",
    "nvidia.com",
    "gog.com",
    "minecraft.net",
    "mojang.com",
    "pubg.com",
];

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Via {
    /// Through TRustDPI (the ClientHello split as chosen).
    Trustdpi,
    /// Straight to the site, TRustDPI not involved.
    Direct,
    /// Refused (blocked in the hosts file).
    Blocked,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    Local,
    HostsBlocked,
    GamingSafe,
    Exception,
    AllSites,
    Listed,
    HttpUpgrade,
    NotListed,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub host: String,
    pub via: Via,
    pub rule: Rule,
    /// The list entry that matched (an exception, a listed site, a game domain).
    pub matched: Option<String>,
}

/// A plain host name, localhost, *.local, or a private / link-local / loopback
/// IPv4 literal: what the PAC file's first line sends directly.
pub fn local_name(host: &str) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    if h.is_empty() || !h.contains('.') || h == "localhost" || h.ends_with(".local") {
        return true;
    }
    match h.parse::<std::net::Ipv4Addr>() {
        Ok(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
        Err(_) => false,
    }
}

fn matching(sites: &[String], host: &str) -> Option<String> {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    sites.iter().find(|d| h == **d || h.strip_suffix(d.as_str()).is_some_and(|sub| sub.ends_with('.'))).cloned()
}

/// Where `host` goes. `http`: asked for as an http:// address.
/// `hosts_blocked`: the hosts file maps it to 0.0.0.0.
pub fn route(live: &Live, host: &str, http: bool, hosts_blocked: bool) -> Route {
    let host_lc = host.trim_end_matches('.').to_ascii_lowercase();
    let r = |via, rule, matched| Route { host: host_lc.clone(), via, rule, matched };
    if local_name(&host_lc) {
        return r(Via::Direct, Rule::Local, None);
    }
    if hosts_blocked {
        return r(Via::Blocked, Rule::HostsBlocked, None);
    }
    if live.gaming_safe {
        let games: Vec<String> = GAMING_DOMAINS.iter().map(|d| d.to_string()).collect();
        if let Some(m) = matching(&games, &host_lc) {
            return r(Via::Direct, Rule::GamingSafe, Some(m));
        }
    }
    if let Some(m) = matching(&live.excluded, &host_lc) {
        return r(Via::Direct, Rule::Exception, Some(m));
    }
    if live.route_all {
        return r(Via::Trustdpi, Rule::AllSites, None);
    }
    if let Some(m) = matching(&live.domains, &host_lc) {
        return r(Via::Trustdpi, Rule::Listed, Some(m));
    }
    if http && live.https_upgrade {
        return r(Via::Trustdpi, Rule::HttpUpgrade, None);
    }
    r(Via::Direct, Rule::NotListed, None)
}

/// How a program follows the system proxy setting (what TRustDPI can reach
/// without touching the program).
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Follows {
    /// Its web traffic follows the system setting (the PAC file).
    Yes,
    /// Read once at start: started before TRustDPI, it goes directly.
    AtStart,
    /// Only part of it (the launcher's pages); downloads and the game itself
    /// may connect directly.
    Partly,
}

/// A program people ask about, and what TRustDPI can honestly do for it.
pub struct App {
    pub id: &'static str,
    pub name: &'static str,
    /// Process names (Windows; macOS names match without ".exe").
    pub exes: &'static [&'static str],
    /// A site of its, to show where its web traffic goes.
    pub site: &'static str,
    pub follows: Follows,
    /// It uses UDP (voice, game traffic): never through TRustDPI.
    pub udp: bool,
    pub game: bool,
}

pub const APPS: [App; 10] = [
    App { id: "chrome", name: "Chrome", exes: &["chrome.exe", "Google Chrome"], site: "www.google.com", follows: Follows::Yes, udp: false, game: false },
    App { id: "edge", name: "Edge", exes: &["msedge.exe", "Microsoft Edge"], site: "www.bing.com", follows: Follows::Yes, udp: false, game: false },
    App { id: "firefox", name: "Firefox", exes: &["firefox.exe", "firefox"], site: "www.mozilla.org", follows: Follows::Yes, udp: false, game: false },
    App { id: "discord", name: "Discord", exes: &["Discord.exe", "DiscordPTB.exe", "DiscordCanary.exe", "Discord"], site: "discord.com", follows: Follows::AtStart, udp: true, game: false },
    App { id: "steam", name: "Steam", exes: &["steam.exe", "steam_osx"], site: "store.steampowered.com", follows: Follows::Partly, udp: true, game: true },
    App { id: "epic", name: "Epic Games", exes: &["EpicGamesLauncher.exe", "EpicGamesLauncher"], site: "store.epicgames.com", follows: Follows::Partly, udp: true, game: true },
    App { id: "riot", name: "Riot Client", exes: &["RiotClientServices.exe", "Riot Client"], site: "auth.riotgames.com", follows: Follows::Partly, udp: true, game: true },
    App { id: "battlenet", name: "Battle.net", exes: &["Battle.net.exe", "Battle.net"], site: "account.battle.net", follows: Follows::Partly, udp: true, game: true },
    App { id: "roblox", name: "Roblox", exes: &["RobloxPlayerBeta.exe", "RobloxPlayer"], site: "www.roblox.com", follows: Follows::Partly, udp: true, game: true },
    App { id: "minecraft", name: "Minecraft", exes: &["MinecraftLauncher.exe", "Minecraft.exe", "minecraft-launcher"], site: "www.minecraft.net", follows: Follows::Partly, udp: false, game: true },
];

#[derive(Serialize, Clone, Debug)]
pub struct AppCoverage {
    pub id: &'static str,
    pub name: &'static str,
    pub running: bool,
    pub follows: Follows,
    pub udp: bool,
    pub game: bool,
    /// TRustDPI is running and the system proxy setting points at it: the
    /// route below is in effect (otherwise everything goes directly).
    pub active: bool,
    /// Where its web traffic would go by the rules, for an example site of
    /// its (`route.host`), and why.
    pub route: Route,
}

/// Every known program, with where its web traffic goes as things are set.
/// `running`: the names of running programs.
pub fn coverage(live: &Live, running: &[String], active: bool) -> Vec<AppCoverage> {
    APPS.iter()
        .map(|a| AppCoverage {
            id: a.id,
            name: a.name,
            running: a.exes.iter().any(|e| running.iter().any(|r| r.eq_ignore_ascii_case(e))),
            follows: a.follows,
            udp: a.udp,
            game: a.game,
            active,
            route: route(live, a.site, false, false),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::desync::Strategy;

    fn live(all: bool, gaming: bool) -> Live {
        Live {
            port: 10801,
            strategy: Strategy::TlsrecSni,
            domains: vec!["discord.com".into(), "roblox.com".into()],
            excluded: vec!["bank.com.tr".into(), "steampowered.com".into()],
            https_upgrade: true,
            route_all: all,
            gaming_safe: gaming,
        }
    }

    /// The precedence, case by case: (all sites, gaming, host, http, hosts-blocked) → (via, rule, matched).
    #[test]
    fn precedence() {
        use Rule::*;
        use Via::*;
        /// (all sites, gaming, host, http, hosts-blocked, via, rule, matched)
        type Case<'a> = (bool, bool, &'a str, bool, bool, Via, Rule, Option<&'a str>);
        let cases: &[Case] = &[
            (true, false, "intranet", false, false, Direct, Local, None),
            (true, false, "printer.local", false, false, Direct, Local, None),
            (true, false, "192.168.1.1", false, false, Direct, Local, None),
            (true, false, "172.20.0.5", false, false, Direct, Local, None),
            (true, false, "localhost", false, false, Direct, Local, None),
            // local beats the hosts file and every list
            (true, true, "router.local", false, true, Direct, Local, None),
            (true, false, "adobe.io", false, true, Blocked, HostsBlocked, None),
            // hosts block beats the exceptions and the lists
            (true, false, "bank.com.tr", false, true, Blocked, HostsBlocked, None),
            (true, true, "store.steampowered.com", false, false, Direct, GamingSafe, Some("steampowered.com")),
            (true, true, "valorant.riotgames.com", false, false, Direct, GamingSafe, Some("riotgames.com")),
            // without Gaming Safe Mode a game domain follows the other rules
            (true, false, "riotgames.com", false, false, Trustdpi, AllSites, None),
            // an exception that is also a game domain: gaming wins when on (same result: direct)
            (true, true, "steampowered.com", false, false, Direct, GamingSafe, Some("steampowered.com")),
            (true, false, "steampowered.com", false, false, Direct, Exception, Some("steampowered.com")),
            (true, false, "online.bank.com.tr", false, false, Direct, Exception, Some("bank.com.tr")),
            // a look-alike isn't a subdomain
            (true, false, "notbank.com.tr", false, false, Trustdpi, AllSites, None),
            (true, false, "example.org", false, false, Trustdpi, AllSites, None),
            (false, false, "gateway.discord.com", false, false, Trustdpi, Listed, Some("discord.com")),
            (false, false, "DISCORD.COM.", false, false, Trustdpi, Listed, Some("discord.com")),
            (false, false, "example.org", true, false, Trustdpi, HttpUpgrade, None),
            (false, false, "example.org", false, false, Direct, NotListed, None),
            // Roblox is listed and isn't a game domain here: Gaming Safe Mode leaves it alone
            (false, true, "www.roblox.com", false, false, Trustdpi, Listed, Some("roblox.com")),
        ];
        for &(all, gaming, host, http, blocked, via, rule, matched) in cases {
            let got = route(&live(all, gaming), host, http, blocked);
            assert_eq!((got.via, got.rule, got.matched.as_deref()), (via, rule, matched), "{host} (all={all} gaming={gaming} http={http} blocked={blocked})");
        }
    }

    #[test]
    fn app_coverage() {
        let c = coverage(&live(true, true), &["steam.exe".to_string()], true);
        let steam = c.iter().find(|a| a.id == "steam").unwrap();
        assert!(steam.running && steam.udp);
        assert_eq!(steam.route.rule, Rule::GamingSafe);
        let roblox = c.iter().find(|a| a.id == "roblox").unwrap();
        assert_eq!(roblox.route.via, Via::Trustdpi, "Roblox is listed, not a game domain");
        assert_eq!(c.iter().find(|a| a.id == "chrome").unwrap().route.rule, Rule::AllSites);
    }

    /// The PAC file sends the same hosts directly that the policy does.
    #[test]
    fn pac_agrees_on_direct_lists() {
        let l = live(true, true);
        let pac = crate::engine::pac(l.port, &l.domains, &l.direct_list(), l.https_upgrade, l.route_all);
        for d in ["bank.com.tr", "steampowered.com", "riotgames.com"] {
            assert!(pac.contains(&format!("\"{d}\"")), "{d} missing from the PAC's direct list");
        }
        let l = live(true, false);
        let pac = crate::engine::pac(l.port, &l.domains, &l.direct_list(), l.https_upgrade, l.route_all);
        assert!(!pac.contains("\"riotgames.com\""));
    }
}
