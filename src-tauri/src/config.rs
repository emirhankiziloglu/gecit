//! TRustDPI's settings: `%APPDATA%\Gecit\config.json`.

use crate::engine::desync::Strategy;
use crate::system::ProxySetting;
use std::path::PathBuf;

/// Sites blocked in Türkiye that TRustDPI's way gets past (SNI filtering).
pub const DEFAULT_DOMAINS: &[&str] = &[
    // Discord
    "discord.com",
    "discordapp.com",
    "discordapp.net",
    "discord.gg",
    "discord.media",
    "discordcdn.com",
    "discord.dev",
    "discord.new",
    "discord.gift",
    "discordstatus.com",
    "dis.gd",
    // Roblox (in the browser)
    "roblox.com",
    "rbxcdn.com",
    "rbx.com",
    // Wattpad
    "wattpad.com",
];

pub const DEFAULT_PORT: u16 = 10801;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Config {
    /// The proxy's port on 127.0.0.1.
    pub port: u16,
    pub strategy: Strategy,
    /// Test the strategies at every start and use the best one.
    pub auto_strategy: bool,
    /// Point Windows' proxy setting at TRustDPI's PAC file while TRustDPI runs.
    pub system_proxy: bool,
    /// Look names up over DNS over HTTPS.
    pub doh: bool,
    /// Fetch `http://` downloads over HTTPS (Türk Telekom slows plain HTTP).
    pub https_upgrade: bool,
    /// Every site through TRustDPI (true), or only `domains`.
    pub route_all: bool,
    pub domains: Vec<String>,
    /// Sites that never go through TRustDPI (a bank, a work VPN's names, a
    /// program that misbehaves through it), in either mode.
    pub excluded: Vec<String>,
    /// "tr" or "en"; none: from Windows' language and region.
    pub language: Option<String>,
    /// "system", "light" or "dark".
    pub theme: String,
    /// Closing the window keeps TRustDPI running in the notification area.
    pub close_to_tray: bool,
    /// Look for a newer version on GitHub at start and twice a day.
    pub auto_update: bool,
    /// At sign-in, a Discord that started before TRustDPI (so without it) is
    /// restarted through TRustDPI.
    pub restart_discord_at_start: bool,
    /// The DoH resolvers to use (HTTPS addresses); empty: the defaults.
    pub dns_resolvers: Vec<String>,
    /// With DoH out, fall back to the system's (unencrypted) DNS.
    pub dns_system_fallback: bool,
    /// Gaming Safe Mode: game launchers' and services' sites go directly.
    pub gaming_safe: bool,
    /// The first-run guide was seen. A settings file from before the guide
    /// existed counts as seen (only new installs get it).
    #[serde(default = "seen_before")]
    pub onboarded: bool,
    /// Windows' proxy setting before TRustDPI changed it (put back on exit).
    pub previous_proxy: Option<ProxySetting>,
}

fn seen_before() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            port: DEFAULT_PORT,
            strategy: Strategy::default(),
            auto_strategy: true,
            system_proxy: true,
            doh: true,
            https_upgrade: true,
            route_all: true,
            domains: DEFAULT_DOMAINS.iter().map(|d| d.to_string()).collect(),
            excluded: Vec::new(),
            language: None,
            theme: "system".into(),
            close_to_tray: true,
            auto_update: true,
            restart_discord_at_start: true,
            dns_resolvers: Vec::new(),
            dns_system_fallback: true,
            gaming_safe: false,
            onboarded: false,
            previous_proxy: None,
        }
    }
}

pub fn dir() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        return std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support/Gecit"));
    }
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("Gecit")).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config").join("gecit")))
}

impl Config {
    pub fn load() -> Config {
        let Some(text) = dir().and_then(|d| std::fs::read_to_string(d.join("config.json")).ok()) else { return Config::default() };
        // A file saved by Notepad or PowerShell may start with a byte-order mark.
        match serde_json::from_str::<Config>(text.trim_start_matches('\u{feff}')) {
            Ok(mut c) => {
                if c.port < 1024 {
                    c.port = DEFAULT_PORT;
                }
                c
            }
            Err(e) => {
                // Kept aside, not overwritten: it may hold the proxy setting
                // to put back.
                log::warn!("config.json unreadable ({e}); using the defaults, the file kept as config.json.bad");
                if let Some(d) = dir() {
                    let _ = std::fs::copy(d.join("config.json"), d.join("config.json.bad"));
                }
                Config::default()
            }
        }
    }

    /// Saved, or why it couldn't be (also logged).
    pub fn save(&self) -> std::io::Result<()> {
        let r = self.write();
        if let Err(e) = &r {
            log::error!("couldn't save config.json: {e}");
        }
        r
    }

    fn write(&self) -> std::io::Result<()> {
        let d = dir().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no settings folder"))?;
        std::fs::create_dir_all(&d)?;
        let s = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        let tmp = d.join("config.json.tmp");
        std::fs::write(&tmp, s)?;
        std::fs::rename(&tmp, d.join("config.json"))
    }

    /// The PAC file's address (changes with the list, so browsers fetch it again).
    pub fn pac_url(&self) -> String {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.domains.hash(&mut h);
        self.excluded.hash(&mut h);
        self.gaming_safe.hash(&mut h);
        self.https_upgrade.hash(&mut h);
        self.route_all.hash(&mut h);
        format!("http://127.0.0.1:{}/gecit.pac?v={:x}", self.port, h.finish() & 0xffff_ffff)
    }
}

#[cfg(test)]
mod onboarding_tests {
    use super::Config;

    /// Only a new install gets the first-run guide: a settings file from
    /// before the guide existed counts as having seen it.
    #[test]
    fn existing_settings_skip_the_guide() {
        assert!(!Config::default().onboarded);
        let old: Config = serde_json::from_str(r#"{"port": 10801, "route_all": true}"#).unwrap();
        assert!(old.onboarded);
        let new: Config = serde_json::from_str(r#"{"onboarded": false}"#).unwrap();
        assert!(!new.onboarded);
    }
}
