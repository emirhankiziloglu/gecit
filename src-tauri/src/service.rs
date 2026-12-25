//! TRustDPI's running state, shared by the window (Tauri commands), the
//! notification-area icon and the exit path.

use crate::config::Config;
use crate::engine::desync::Strategy;
use crate::engine::probe::{Outcome, Report};
use crate::engine::{doh, normalize_domain, policy, Engine, Live, Stats};
use crate::system;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

pub struct Core {
    pub cfg: Mutex<Config>,
    pub live: Arc<RwLock<Live>>,
    pub stats: Arc<Stats>,
    engine: Mutex<Option<Engine>>,
    error: Mutex<Option<String>>,
    proxy_on: AtomicBool,
    probe: Arc<Mutex<ProbeState>>,
    /// When Discord was last started through TRustDPI (ms since the epoch; 0: never).
    discord_restarted_at: AtomicU64,
    /// When the proxy setting last went on: a program started before it
    /// didn't read it.
    proxy_applied_at: Mutex<Option<std::time::SystemTime>>,
    /// The last answer to "did this Discord start before TRustDPI?", by the
    /// time its oldest process started (asking costs a PowerShell run).
    discord_checked: Mutex<std::collections::HashMap<&'static str, (std::time::SystemTime, Option<bool>)>>,
    /// When TRustDPI last saw the network change (ms since the epoch; 0: not yet).
    network_changed_at: AtomicU64,
}

#[derive(Default)]
struct ProbeState {
    running: bool,
    report: Option<(Report, u64)>,
}

// ---- What the window reads ----

#[derive(Serialize)]
pub struct State {
    version: &'static str,
    /// "windows", "macos" or "linux": the window's controls differ.
    platform: &'static str,
    running: bool,
    port: u16,
    error: Option<String>,
    proxy_on: bool,
    strategy: Strategy,
    auto_strategy: bool,
    system_proxy: bool,
    doh: bool,
    https_upgrade: bool,
    route_all: bool,
    gaming_safe: bool,
    onboarded: bool,
    autostart: bool,
    close_to_tray: bool,
    auto_update: bool,
    restart_discord_at_start: bool,
    update: crate::update::UpdateView,
    language: String,
    theme: String,
    domains: Vec<String>,
    excluded: Vec<String>,
    default_domains: Vec<String>,
    pac_url: String,
    discord_restarted_at: Option<u64>,
    /// When the network last changed (and the methods were tested again).
    network_changed_at: Option<u64>,
    stats: StatsView,
    probe: ProbeView,
    dns: crate::engine::resolvers::DnsView,
    networks: NetworksView,
}

#[derive(Serialize)]
struct NetworksView {
    /// The network this computer is on now (its ID); None: offline.
    current: Option<String>,
    list: Vec<crate::profiles::Profile>,
}

#[derive(Serialize)]
struct StatsView {
    total: u64,
    failed: u64,
    /// When Discord's traffic last went through TRustDPI (ms), if it did.
    discord_seen: Option<u64>,
}

#[derive(Serialize)]
struct ProbeView {
    running: bool,
    /// When the last test finished (ms since the Unix epoch).
    at: Option<u64>,
    blocked: Option<bool>,
    best: Option<Strategy>,
    rows: Vec<RowView>,
    unresolved: Vec<String>,
}

#[derive(Serialize)]
struct RowView {
    strategy: Strategy,
    results: Vec<ResultView>,
}

#[derive(Serialize)]
struct ResultView {
    host: String,
    /// "ok", "blocked" or "offline".
    outcome: &'static str,
    ms: Option<u32>,
}

/// One site tried the ways TRustDPI knows ("Site açılmıyor mu?").
#[derive(Serialize)]
pub struct SiteTest {
    host: String,
    /// The name could be looked up.
    resolved: bool,
    /// Unchanged: "ok", "blocked" or "offline".
    direct: &'static str,
    /// The ways that got an answer, fastest first, with milliseconds.
    works: Vec<(Strategy, u32)>,
    /// The way TRustDPI uses now got an answer.
    current_works: bool,
    /// Whether this site goes through TRustDPI as things are set.
    routed: bool,
    excluded: bool,
    /// Where it goes, and the rule that decides it.
    route: policy::Route,
}

#[derive(Serialize)]
pub struct DiscordView {
    name: &'static str,
    path: String,
    running: bool,
    drover: bool,
    /// Running since before TRustDPI's proxy setting, not through TRustDPI: it
    /// didn't read the setting, so it can't get past the block.
    before_gecit: bool,
}

/// A DNS measurement is running / was asked to stop.
static DNS_MEASURING: AtomicBool = AtomicBool::new(false);
static DNS_CANCEL: AtomicBool = AtomicBool::new(false);

impl Core {
    /// Measure every active resolver on the test names, on a thread of its own.
    pub fn measure_dns(&self) {
        if DNS_MEASURING.swap(true, Ordering::SeqCst) {
            return;
        }
        DNS_CANCEL.store(false, Ordering::SeqCst);
        std::thread::spawn(|| {
            doh::measure(&DNS_CANCEL);
            DNS_MEASURING.store(false, Ordering::SeqCst);
        });
    }

    pub fn cancel_dns_measure(&self) {
        DNS_CANCEL.store(true, Ordering::SeqCst);
    }
}

/// Network changes seen; a strategy test started on an older one is redone.
static NETWORK_GEN: AtomicU64 = AtomicU64::new(0);
/// A network change asked for the next test's result to be applied.
static RETEST_APPLIES: AtomicBool = AtomicBool::new(false);

/// Strategy choices made by hand: a strategy test started before one
/// doesn't apply its result.
static MANUAL_PICKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The local date and time, "2026-12-12 15:10 UTC+03:00", without a date crate.
fn chrono_like_now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let offset = local_offset_secs();
    let t = secs + offset;
    let (days, rem) = (t.div_euclid(86_400), t.rem_euclid(86_400));
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02} UTC{}{:02}:{:02}", rem / 3600, rem % 3600 / 60, if offset < 0 { '-' } else { '+' }, offset.abs() / 3600, offset.abs() % 3600 / 60)
}

/// This PC's offset from UTC in seconds.
fn local_offset_secs() -> i64 {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_LOCAL_MACHINE;
        // Bias is minutes to add to local time to get UTC; ActiveTimeBias includes summer time.
        winreg::RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SYSTEM\CurrentControlSet\Control\TimeZoneInformation").and_then(|k| k.get_value::<u32, _>("ActiveTimeBias")).map_or(0, |b| -i64::from(b as i32) * 60)
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("/bin/date")
            .arg("+%z")
            .output()
            .ok()
            .and_then(|o| {
                let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                let sign = if s.starts_with('-') { -1 } else { 1 };
                let digits = s.trim_start_matches(['+', '-']);
                Some(sign * (digits.get(0..2)?.parse::<i64>().ok()? * 3600 + digits.get(2..4)?.parse::<i64>().ok()? * 60))
            })
            .unwrap_or(0)
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

impl Core {
    pub fn new() -> Arc<Core> {
        let cfg = Config::load();
        if let Some(l) = &cfg.language {
            crate::lang::set(l);
        }
        doh::ENABLED.store(cfg.doh, Ordering::Relaxed);
        crate::engine::resolvers::set_active(&cfg.dns_resolvers);
        crate::engine::resolvers::SYSTEM_FALLBACK.store(cfg.dns_system_fallback, Ordering::Relaxed);
        let live = Arc::new(RwLock::new(Live {
            port: cfg.port,
            strategy: cfg.strategy,
            domains: cfg.domains.clone(),
            excluded: cfg.excluded.clone(),
            https_upgrade: cfg.https_upgrade,
            route_all: cfg.route_all,
            gaming_safe: cfg.gaming_safe,
        }));
        Arc::new(Core {
            cfg: Mutex::new(cfg),
            live,
            stats: Arc::new(Stats::default()),
            engine: Mutex::new(None),
            error: Mutex::new(None),
            proxy_on: AtomicBool::new(false),
            probe: Arc::new(Mutex::new(ProbeState::default())),
            discord_restarted_at: AtomicU64::new(0),
            proxy_applied_at: Mutex::new(None),
            discord_checked: Mutex::new(Default::default()),
            network_changed_at: AtomicU64::new(0),
        })
    }

    pub fn running(&self) -> bool {
        self.engine.lock().unwrap().is_some()
    }

    pub fn state(&self) -> State {
        let cfg = self.cfg.lock().unwrap().clone();
        let engine_port = self.engine.lock().unwrap().as_ref().map(|e| e.addr.port());
        let probe = self.probe.lock().unwrap();
        let s = &self.stats;
        State {
            version: env!("CARGO_PKG_VERSION"),
            platform: if cfg!(windows) {
                "windows"
            } else if cfg!(target_os = "macos") {
                "macos"
            } else {
                "linux"
            },
            running: engine_port.is_some(),
            port: engine_port.unwrap_or(cfg.port),
            error: self.error.lock().unwrap().clone(),
            proxy_on: self.proxy_on.load(Ordering::Relaxed),
            strategy: self.live.read().unwrap().strategy,
            auto_strategy: cfg.auto_strategy,
            system_proxy: cfg.system_proxy,
            doh: cfg.doh,
            https_upgrade: cfg.https_upgrade,
            route_all: cfg.route_all,
            gaming_safe: cfg.gaming_safe,
            onboarded: cfg.onboarded,
            autostart: system::autostart(),
            close_to_tray: cfg.close_to_tray,
            auto_update: cfg.auto_update,
            restart_discord_at_start: cfg.restart_discord_at_start,
            update: crate::update::view(),
            language: crate::lang::code().into(),
            theme: cfg.theme.clone(),
            pac_url: cfg.pac_url(),
            domains: cfg.domains.clone(),
            excluded: cfg.excluded.clone(),
            discord_restarted_at: Some(self.discord_restarted_at.load(Ordering::Relaxed)).filter(|t| *t > 0),
            network_changed_at: Some(self.network_changed_at.load(Ordering::Relaxed)).filter(|t| *t > 0),
            default_domains: crate::config::DEFAULT_DOMAINS.iter().map(|d| d.to_string()).collect(),
            stats: StatsView { total: s.total.load(Ordering::Relaxed), failed: s.failed.load(Ordering::Relaxed), discord_seen: Some(s.discord_seen.load(Ordering::Relaxed)).filter(|t| *t > 0) },
            dns: crate::engine::resolvers::view(DNS_MEASURING.load(Ordering::Relaxed)),
            networks: NetworksView { current: crate::profiles::current_id(), list: crate::profiles::list() },
            probe: ProbeView {
                running: probe.running,
                at: probe.report.as_ref().map(|(_, at)| *at),
                blocked: probe.report.as_ref().map(|(r, _)| r.blocked),
                best: probe.report.as_ref().and_then(|(r, _)| r.best),
                unresolved: probe.report.as_ref().map(|(r, _)| r.unresolved.clone()).unwrap_or_default(),
                rows: probe
                    .report
                    .as_ref()
                    .map(|(r, _)| {
                        r.rows
                            .iter()
                            .map(|row| RowView {
                                strategy: row.strategy,
                                results: row
                                    .outcomes
                                    .iter()
                                    .map(|(host, o)| match o {
                                        Outcome::Answered(ms) => ResultView { host: host.clone(), outcome: "ok", ms: Some(*ms) },
                                        Outcome::Blocked => ResultView { host: host.clone(), outcome: "blocked", ms: None },
                                        Outcome::NoConnection => ResultView { host: host.clone(), outcome: "offline", ms: None },
                                    })
                                    .collect(),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            },
        }
    }

    pub fn start(&self) -> Result<(), String> {
        let mut engine = self.engine.lock().unwrap();
        if engine.is_some() {
            drop(engine);
            // Running, but the proxy setting may have failed before: again.
            if self.cfg.lock().unwrap().system_proxy && !self.proxy_on.load(Ordering::Relaxed) {
                self.apply_system_proxy(true).inspect_err(|e| *self.error.lock().unwrap() = Some(e.clone()))?;
                *self.error.lock().unwrap() = None;
            }
            return Ok(());
        }
        let port = self.cfg.lock().unwrap().port;
        crate::cockpit::start(self.stats.clone());
        match Engine::start(port, self.live.clone(), self.stats.clone()) {
            Ok(e) => {
                *engine = Some(e);
                drop(engine);
                *self.error.lock().unwrap() = None;
                self.stats.reset();
                if self.cfg.lock().unwrap().system_proxy {
                    self.apply_system_proxy(true).inspect_err(|e| *self.error.lock().unwrap() = Some(e.clone()))?;
                }
                Ok(())
            }
            Err(e) => {
                log::error!("couldn't listen on port {port}: {e}");
                // A setting left pointing at TRustDPI (a crash) would leave every
                // program without internet while nothing listens: put it back.
                if system::proxy_is_ours() {
                    let previous = self.cfg.lock().unwrap().previous_proxy.clone();
                    if let Err(e) = system::stop_using_script(previous.as_ref()) {
                        log::error!("couldn't put Windows' proxy setting back: {e}");
                    }
                }
                let msg = format!("127.0.0.1:{port}: {e}");
                *self.error.lock().unwrap() = Some(msg.clone());
                Err(msg)
            }
        }
    }

    /// Stop: the proxy setting first. If it can't be put back the proxy
    /// keeps running (programs pointed at it still get through) and the
    /// error is shown, rather than leaving Windows on a proxy that's gone.
    pub fn stop(&self) -> Result<(), String> {
        if let Err(e) = self.apply_system_proxy(false) {
            *self.error.lock().unwrap() = Some(e.clone());
            return Err(e);
        }
        if let Some(e) = self.engine.lock().unwrap().take() {
            e.stop();
        }
        Ok(())
    }

    pub fn apply_system_proxy(&self, on: bool) -> Result<(), String> {
        if on {
            let url = self.cfg.lock().unwrap().pac_url();
            let port = self.engine.lock().unwrap().as_ref().map_or(self.cfg.lock().unwrap().port, |e| e.addr.port());
            // What to put back, on disk before anything changes: should
            // TRustDPI die right after, it's still known.
            if let Some(before) = system::snapshot().map_err(|e| e.to_string())? {
                let mut cfg = self.cfg.lock().unwrap();
                cfg.previous_proxy = Some(before);
                cfg.save().map_err(|e| {
                    log::error!("couldn't save the proxy setting to put back: {e}");
                    format!("couldn't save settings: {e}")
                })?;
            }
            system::use_script(&url, &format!("127.0.0.1:{port}")).map_err(|e| {
                log::error!("couldn't set Windows' proxy setting: {e}");
                e.to_string()
            })?;
            if !self.proxy_on.swap(true, Ordering::Relaxed) {
                *self.proxy_applied_at.lock().unwrap() = Some(std::time::SystemTime::now());
            }
            log::info!("Windows proxy setting: {url}");
        } else if self.proxy_on.load(Ordering::Relaxed) {
            let previous = self.cfg.lock().unwrap().previous_proxy.clone();
            system::stop_using_script(previous.as_ref()).map_err(|e| {
                log::error!("couldn't put Windows' proxy setting back: {e}");
                e.to_string()
            })?;
            // Only now: a setting not put back is tried again next time.
            self.proxy_on.store(false, Ordering::Relaxed);
            *self.proxy_applied_at.lock().unwrap() = None;
        }
        Ok(())
    }

    /// The diagnostic report (a few seconds: it tests the methods afresh).
    /// The plain-text diagnostic report (a few seconds: the methods are
    /// tested afresh).
    pub fn diagnostics(&self) -> String {
        self.report_text(&crate::doctor::Facts::gather())
    }

    /// Doctor: the report, and the same facts as steps, conflicts and the
    /// programs ([`crate::doctor`]).
    pub fn doctor(&self) -> crate::doctor::Doctor {
        let facts = crate::doctor::Facts::gather();
        let report = self.report_text(&facts);
        let cfg = self.cfg.lock().unwrap().clone();
        let running = running_exes();
        // Whichever TRustDPI answers (this one or the window's, for the CLI).
        let active = crate::gecit_answers(cfg.port) && system::proxy_is_ours();
        let (strategy, apps, discord) = {
            let l = self.live.read().unwrap();
            (l.strategy, policy::coverage(&l, &running, active), policy::route(&l, "discord.com", false, doh::hosts_blocked("discord.com")))
        };
        crate::doctor::build(&cfg, strategy, facts, apps, &running, discord, report)
    }

    fn report_text(&self, facts: &crate::doctor::Facts) -> String {
        use std::fmt::Write as _;
        let cfg = self.cfg.lock().unwrap().clone();
        let strategy = self.live.read().unwrap().strategy;
        let mut out = String::new();
        let now = chrono_like_now();
        let _ = writeln!(out, "TRustDPI {} diagnostics · {now}", env!("CARGO_PKG_VERSION"));
        let _ = writeln!(out, "System: {} · {}", crate::diag::os_version(), std::env::consts::ARCH);

        let (isp, warp_seen) = (facts.isp.clone(), facts.warp_seen);
        let fp = system::network_fingerprint();
        let warp = system::warp_status();
        let _ = writeln!(
            out,
            "Network: {} · {} · WARP {}",
            isp.unwrap_or_else(|| "ISP unknown".into()),
            match &fp {
                None => "offline".to_string(),
                Some(f) if f.contains(':') => "IPv6 only".to_string(),
                Some(_) => "IPv4".to_string(),
            },
            if !warp.installed {
                "not installed".to_string()
            } else if warp.connected || warp_seen == Some(true) {
                "connected".to_string()
            } else {
                "off".to_string()
            }
        );
        let _ = writeln!(
            out,
            "TRustDPI: {} · system proxy {} · {} · port {} · DoH {} · HTTPS upgrade {}",
            if self.running() { "running" } else { "stopped" },
            if self.proxy_on.load(Ordering::Relaxed) {
                "on"
            } else if cfg.system_proxy && self.running() {
                "NOT applied"
            } else {
                "off"
            },
            if cfg.route_all { "all sites".to_string() } else { format!("{} listed sites", cfg.domains.len()) },
            cfg.port,
            if cfg.doh { "on" } else { "off" },
            if cfg.https_upgrade { "on" } else { "off" },
        );
        let _ = writeln!(out, "Method: {} ({}) · exceptions: {}", strategy.label(), if cfg.auto_strategy { "automatic" } else { "chosen by hand" }, cfg.excluded.len());
        // Which kind of error, not its text (that can hold details).
        if let Some(e) = self.error.lock().unwrap().clone() {
            let kind = if e.starts_with("127.0.0.1:") { "couldn't listen on its port (another program may use it)" } else { "the system proxy setting couldn't be changed" };
            let _ = writeln!(out, "Error: {kind}");
        }

        let (doh_answer, system_answer) = facts.dns.clone();
        let _ = writeln!(out, "\nDNS for discord.com:\n  DoH: {doh_answer}\n  system DNS: {system_answer}");

        let _ = writeln!(out, "\nTest (each way, Discord's three services):");
        crate::diag::probe_lines(&facts.probe, &mut out);

        let _ = writeln!(out, "\nThis session: {} connections, {} failed", self.stats.total.load(Ordering::Relaxed), self.stats.failed.load(Ordering::Relaxed));
        let _ = writeln!(out, "Needed another way: {}", crate::diag::learned_line(&crate::engine::proxy::learned_counts()));
        for d in self.discord() {
            let _ = writeln!(
                out,
                "{}: {}{}",
                d.name,
                if !d.running {
                    "closed"
                } else if d.before_gecit {
                    "running, opened before TRustDPI"
                } else {
                    "running"
                },
                if d.drover { " · SplitWire drover installed" } else { "" }
            );
        }
        out
    }

    /// Another network (Wi-Fi to a phone's hotspot, a cable, WARP, back
    /// online after sleep): its filter may want another way. What was learned
    /// on the last one goes, and the methods are tested again (and the best
    /// one taken, with automatic choice on).
    pub fn network_changed(&self, from: &str, to: &str) {
        log::info!("network changed ({from} → {to}); testing the methods again");
        self.network_changed_at.store(now_ms(), Ordering::Relaxed);
        doh::forget();
        crate::engine::forget_learned_ways();
        let auto = self.cfg.lock().unwrap().auto_strategy;
        // A test under way (on the old network) sees this and starts over.
        NETWORK_GEN.fetch_add(1, Ordering::SeqCst);
        if auto {
            RETEST_APPLIES.store(true, Ordering::SeqCst);
        }
        self.use_known_network(auto);
        if self.running() {
            self.run_probe(auto);
        }
    }

    /// On a network TRustDPI knows, with automatic choice on: its last known
    /// good method at once (the test that follows has the last word).
    pub fn use_known_network(&self, auto: bool) {
        let Some(id) = crate::profiles::current_id() else { return };
        let p = crate::profiles::seen(&id);
        if !auto {
            return;
        }
        if let Some(good) = p.good {
            let mut l = self.live.write().unwrap();
            if l.strategy != good {
                log::info!("a known network: {} (its last known good) until the test says otherwise", good.label());
                l.strategy = good;
                crate::engine::forget_learned_ways();
            }
        }
    }

    /// Test the strategies on a thread of its own; with `apply`, switch to
    /// the best one.
    pub fn run_probe(&self, apply: bool) {
        {
            let mut p = self.probe.lock().unwrap();
            if p.running {
                return;
            }
            p.running = true;
        }
        let (probe, live) = (self.probe.clone(), self.live.clone());
        let picks = MANUAL_PICKS.load(Ordering::SeqCst);
        std::thread::spawn(move || {
            let hosts: Vec<String> = crate::engine::probe::TEST_HOSTS.iter().map(|h| h.to_string()).collect();
            let mut apply = apply;
            // The network changed while testing: that result is the old
            // network's; again (applied if the change asked for it).
            let report = loop {
                let generation = NETWORK_GEN.load(Ordering::SeqCst);
                let report = crate::engine::probe::run(&hosts);
                if NETWORK_GEN.load(Ordering::SeqCst) == generation {
                    break report;
                }
                apply |= RETEST_APPLIES.swap(false, Ordering::SeqCst);
            };
            RETEST_APPLIES.store(false, Ordering::SeqCst);
            log::info!("strategy test: blocked={} best={:?}", report.blocked, report.best.map(Strategy::label));
            // This network's last known good (unless nothing could be tested).
            if report.rows.iter().any(|r| !r.outcomes.is_empty()) {
                if let Some(id) = crate::profiles::current_id() {
                    crate::profiles::record(&id, report.best, report.blocked);
                }
            }
            if apply {
                if let Some(best) = report.best {
                    // Unless a strategy was picked (or automatic turned off)
                    // by hand meanwhile.
                    let mut l = live.write().unwrap();
                    if MANUAL_PICKS.load(Ordering::SeqCst) == picks && l.strategy != best {
                        l.strategy = best;
                        crate::engine::forget_learned_ways();
                    }
                }
            }
            let mut p = probe.lock().unwrap();
            p.running = false;
            p.report = Some((report, now_ms()));
        });
    }

    /// Change a setting (the window's switches); `value` as JSON.
    pub fn set(&self, key: &str, value: serde_json::Value) -> Result<(), String> {
        let as_bool = || value.as_bool().ok_or_else(|| format!("{key}: expected true or false"));
        match key {
            "strategy" => {
                let s = value.as_str().and_then(Strategy::from_label).ok_or("unknown strategy")?;
                MANUAL_PICKS.fetch_add(1, Ordering::SeqCst);
                self.live.write().unwrap().strategy = s;
                // Ways learned for the old strategy mustn't overrule the new one.
                crate::engine::forget_learned_ways();
                let mut cfg = self.cfg.lock().unwrap();
                cfg.strategy = s;
                cfg.auto_strategy = false;
            }
            "auto_strategy" => {
                MANUAL_PICKS.fetch_add(1, Ordering::SeqCst);
                self.cfg.lock().unwrap().auto_strategy = as_bool()?;
            }
            "system_proxy" => {
                let on = as_bool()?;
                self.cfg.lock().unwrap().system_proxy = on;
                let _ = self.cfg.lock().unwrap().save();
                if self.running() {
                    self.apply_system_proxy(on)?;
                }
                return Ok(());
            }
            "doh" => {
                let on = as_bool()?;
                doh::ENABLED.store(on, Ordering::Relaxed);
                self.cfg.lock().unwrap().doh = on;
            }
            "route_all" => {
                let on = as_bool()?;
                self.live.write().unwrap().route_all = on;
                self.cfg.lock().unwrap().route_all = on;
                let _ = self.cfg.lock().unwrap().save();
                // A new PAC address, so browsers fetch the new rules.
                if self.proxy_on.load(Ordering::Relaxed) {
                    self.apply_system_proxy(true)?;
                }
                return Ok(());
            }
            "onboarded" => self.cfg.lock().unwrap().onboarded = as_bool()?,
            "network_name" => {
                let id = value.get("id").and_then(|v| v.as_str()).ok_or("network_name: id")?;
                let name = value.get("name").and_then(|v| v.as_str()).ok_or("network_name: name")?;
                return crate::profiles::rename(id, name);
            }
            "forget_network" => {
                crate::profiles::forget(value.as_str().ok_or("forget_network: an ID")?);
                return Ok(());
            }
            "use_last_good" => {
                // This network's last known good, as a pick by hand for now
                // (automatic choice, if on, stays on).
                let id = value.as_str().ok_or("use_last_good: an ID")?;
                let good = crate::profiles::get(id).and_then(|p| p.good).ok_or("no method has worked on that network yet")?;
                MANUAL_PICKS.fetch_add(1, Ordering::SeqCst);
                self.live.write().unwrap().strategy = good;
                crate::engine::forget_learned_ways();
                self.cfg.lock().unwrap().strategy = good;
            }
            "gaming_safe" => {
                let on = as_bool()?;
                self.live.write().unwrap().gaming_safe = on;
                self.cfg.lock().unwrap().gaming_safe = on;
                let _ = self.cfg.lock().unwrap().save();
                // A new PAC address, so browsers fetch the new rules.
                if self.proxy_on.load(Ordering::Relaxed) {
                    self.apply_system_proxy(true)?;
                }
                return Ok(());
            }
            "https_upgrade" => {
                let on = as_bool()?;
                self.live.write().unwrap().https_upgrade = on;
                self.cfg.lock().unwrap().https_upgrade = on;
                let _ = self.cfg.lock().unwrap().save();
                // A new PAC address and rules (all http:// through TRustDPI, or not).
                if self.proxy_on.load(Ordering::Relaxed) {
                    self.apply_system_proxy(true)?;
                }
                return Ok(());
            }
            "autostart" => system::set_autostart(as_bool()?).map_err(|e| e.to_string())?,
            "close_to_tray" => self.cfg.lock().unwrap().close_to_tray = as_bool()?,
            "restart_discord_at_start" => self.cfg.lock().unwrap().restart_discord_at_start = as_bool()?,
            "dns_system_fallback" => {
                let on = as_bool()?;
                crate::engine::resolvers::SYSTEM_FALLBACK.store(on, Ordering::Relaxed);
                self.cfg.lock().unwrap().dns_system_fallback = on;
            }
            "dns_resolvers" => {
                let mut list: Vec<String> = Vec::new();
                for v in value.as_array().ok_or("dns_resolvers: a list")? {
                    let url = crate::engine::resolvers::validate_url(v.as_str().ok_or("dns_resolvers: addresses")?)?;
                    if !list.contains(&url) {
                        list.push(url);
                    }
                }
                if list.is_empty() {
                    return Err("keep at least one resolver".into());
                }
                crate::engine::resolvers::set_active(&list);
                self.cfg.lock().unwrap().dns_resolvers = list;
            }
            "auto_update" => self.cfg.lock().unwrap().auto_update = as_bool()?,
            "language" => {
                let l = value.as_str().filter(|l| crate::lang::CODES.contains(l)).ok_or("language: tr, en, ru or es")?;
                crate::lang::set(l);
                self.cfg.lock().unwrap().language = Some(l.into());
            }
            "theme" => {
                let t = value.as_str().filter(|t| ["system", "light", "dark"].contains(t)).ok_or("theme: system, light or dark")?;
                self.cfg.lock().unwrap().theme = t.into();
            }
            "port" => {
                let port = value.as_u64().filter(|p| (1024..=65535).contains(p)).ok_or("port: 1024–65535")? as u16;
                let was_running = self.running();
                // A port another program holds: keep the working one.
                if was_running && port != self.cfg.lock().unwrap().port {
                    std::net::TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("127.0.0.1:{port}: {e}"))?;
                }
                if was_running {
                    self.stop()?;
                }
                self.cfg.lock().unwrap().port = port;
                let _ = self.cfg.lock().unwrap().save();
                if was_running {
                    self.start()?;
                }
                return Ok(());
            }
            "domains" | "excluded" => {
                let list: Vec<String> = value.as_array().ok_or("a list of sites")?.iter().filter_map(|v| v.as_str().and_then(normalize_domain)).fold(Vec::new(), |mut acc, d| {
                    if !acc.contains(&d) {
                        acc.push(d);
                    }
                    acc
                });
                if key == "domains" {
                    self.live.write().unwrap().domains = list.clone();
                    self.cfg.lock().unwrap().domains = list;
                } else {
                    self.live.write().unwrap().excluded = list.clone();
                    self.cfg.lock().unwrap().excluded = list;
                }
                let _ = self.cfg.lock().unwrap().save();
                // A new PAC address, so browsers fetch the new list.
                if self.proxy_on.load(Ordering::Relaxed) {
                    self.apply_system_proxy(true)?;
                }
                return Ok(());
            }
            _ => return Err(format!("unknown setting {key}")),
        }
        let _ = self.cfg.lock().unwrap().save();
        Ok(())
    }

    pub fn discord(&self) -> Vec<DiscordView> {
        let running = running_exes();
        system::discord_installs()
            .into_iter()
            .map(|d| {
                let running = running.iter().any(|r| r.eq_ignore_ascii_case(d.exe));
                DiscordView { name: d.name, path: d.dir.display().to_string(), before_gecit: running && self.discord_before_gecit(&d), running, drover: system::drover_installed(&d) }
            })
            .collect()
    }

    pub fn warp(&self) -> system::Warp {
        system::warp_status()
    }

    pub fn set_warp(&self, on: bool) -> Result<system::Warp, String> {
        system::set_warp(on).map_err(|e| e.to_string())?;
        // warp-cli returns once asked; the tunnel takes a moment to come up.
        for _ in 0..20 {
            let w = system::warp_status();
            if w.connected == on || (!on && !w.state.eq_ignore_ascii_case("connecting")) {
                return Ok(w);
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        Ok(system::warp_status())
    }

    /// Whether `d` runs since before the proxy setting went on, and wasn't
    /// started through TRustDPI.
    pub fn discord_before_gecit(&self, d: &system::Discord) -> bool {
        self.discord_early(d).is_some()
    }

    /// For a Discord that runs since before the proxy setting went on and
    /// surely wasn't started through TRustDPI: how long before. None when it
    /// isn't so, or when that couldn't be told.
    fn discord_early(&self, d: &system::Discord) -> Option<std::time::Duration> {
        if !self.proxy_on.load(Ordering::Relaxed) {
            return None;
        }
        let applied = (*self.proxy_applied_at.lock().unwrap())?;
        let started = system::oldest_start(d.exe)?;
        let early = applied.duration_since(started).ok().filter(|e| !e.is_zero())?;
        let cached = self.discord_checked.lock().unwrap().get(d.name).filter(|(at, _)| *at == started).map(|(_, w)| *w);
        let with_proxy = match cached {
            Some(w) => w,
            None => {
                let w = system::started_with_proxy(d.exe);
                // Only an answer is kept: a failed query is asked again.
                if w.is_some() {
                    self.discord_checked.lock().unwrap().insert(d.name, (started, w));
                }
                w
            }
        };
        (with_proxy == Some(false)).then_some(early)
    }

    /// The sign-in race only: a Discord that opened at most two minutes
    /// before TRustDPI applied the setting (an older one may well work, through
    /// a TRustDPI that ran before; that's only shown, never closed by itself).
    pub fn discord_lost_race(&self, d: &system::Discord) -> bool {
        self.discord_early(d).is_some_and(|e| e <= std::time::Duration::from_secs(120))
    }

    pub fn restart_discord(&self, name: &str) -> Result<(), String> {
        self.restart_discord_as(name, false)
    }

    /// `in_tray`: without its window, as at sign-in.
    pub fn restart_discord_as(&self, name: &str, in_tray: bool) -> Result<(), String> {
        let port = self.engine.lock().unwrap().as_ref().map(|e| e.addr.port()).ok_or("TRustDPI isn't running")?;
        let d = system::discord_installs().into_iter().find(|d| d.name == name).ok_or("not installed")?;
        system::restart_discord(&d, port, in_tray).map_err(|e| e.to_string())?;
        self.discord_restarted_at.store(now_ms(), Ordering::Relaxed);
        Ok(())
    }

    /// Try every way on one site (blocking, a few seconds at most).
    pub fn test_site(&self, site: &str) -> Result<SiteTest, String> {
        let host = normalize_domain(site).ok_or("not a site address")?;
        let report = crate::engine::probe::run(std::slice::from_ref(&host));
        let outcome = |s: Strategy| report.rows.iter().find(|r| r.strategy == s).and_then(|r| r.outcomes.first().map(|(_, o)| *o));
        let mut works: Vec<(Strategy, u32)> = Strategy::BYPASSES
            .into_iter()
            .filter_map(|s| match outcome(s) {
                Some(Outcome::Answered(ms)) => Some((s, ms)),
                _ => None,
            })
            .collect();
        works.sort_by_key(|(_, ms)| *ms);
        let (current, route) = {
            let l = self.live.read().unwrap();
            (l.strategy, policy::route(&l, &host, false, doh::hosts_blocked(&host)))
        };
        let routed = route.via == policy::Via::Trustdpi;
        let excluded = matches!(route.rule, policy::Rule::Exception | policy::Rule::GamingSafe);
        Ok(SiteTest {
            resolved: report.unresolved.is_empty(),
            direct: match outcome(Strategy::None) {
                Some(Outcome::Answered(_)) => "ok",
                Some(Outcome::Blocked) => "blocked",
                _ => "offline",
            },
            current_works: works.iter().any(|(s, _)| *s == current),
            works,
            routed,
            excluded,
            route,
            host,
        })
    }

    /// The settings to move to another computer or keep as a backup, as JSON
    /// (not the proxy setting to put back, nor anything else about this PC).
    pub fn export_settings(&self) -> String {
        let c = self.cfg.lock().unwrap().clone();
        let settings = serde_json::json!({
            "strategy": c.strategy,
            "auto_strategy": c.auto_strategy,
            "system_proxy": c.system_proxy,
            "doh": c.doh,
            "dns_resolvers": if c.dns_resolvers.is_empty() { crate::engine::resolvers::default_urls() } else { c.dns_resolvers.clone() },
            "dns_system_fallback": c.dns_system_fallback,
            "https_upgrade": c.https_upgrade,
            "route_all": c.route_all,
            "domains": c.domains,
            "excluded": c.excluded,
            "gaming_safe": c.gaming_safe,
            "language": c.language,
            "theme": c.theme,
            "close_to_tray": c.close_to_tray,
            "auto_update": c.auto_update,
            "restart_discord_at_start": c.restart_discord_at_start,
            "port": c.port,
        });
        let doc = serde_json::json!({
            "format": SETTINGS_FORMAT,
            "version": 1,
            "app": env!("CARGO_PKG_VERSION"),
            "settings": settings,
            "networks": crate::profiles::export(),
        });
        serde_json::to_string_pretty(&doc).unwrap_or_default()
    }

    /// Settings from [`Self::export_settings`]: each one checked and applied
    /// as if switched in the window (those that differ), the rest left. What
    /// was applied, what was refused (and why), and how many networks.
    pub fn import_settings(&self, json: &str) -> Result<ImportReport, String> {
        let doc: serde_json::Value = serde_json::from_str(json.trim_start_matches('\u{feff}')).map_err(|_| "not a TRustDPI settings file (not JSON)".to_string())?;
        if doc.get("format").and_then(|f| f.as_str()) != Some(SETTINGS_FORMAT) {
            return Err("not a TRustDPI settings file".into());
        }
        if doc.get("version").and_then(|v| v.as_u64()).map_or(true, |v| v > 1) {
            return Err("made by a newer TRustDPI: update first".into());
        }
        let settings = doc.get("settings").and_then(|s| s.as_object()).ok_or("no settings in it")?;
        let mut report = ImportReport::default();
        // The method before automatic choice (picking one turns it off), the
        // port last (it restarts the proxy).
        for key in SETTINGS_ORDER {
            let Some(value) = settings.get(key) else { continue };
            // Against the settings as they are now, after the keys before
            // (picking a method turns automatic choice off, say).
            let now: serde_json::Value = serde_json::from_str(&self.export_settings()).unwrap_or_default();
            if value.is_null() || now["settings"].get(key) == Some(value) {
                continue;
            }
            // A site list from a file: one entry that isn't a site address
            // refuses the whole list (a broken file mustn't quietly drop rules).
            if matches!(key, "domains" | "excluded") {
                let bad = value.as_array().map_or(Some("not a list".to_string()), |a| {
                    a.iter().find(|v| v.as_str().and_then(normalize_domain).is_none()).map(|v| format!("not a site address: {}", v.as_str().unwrap_or("?").chars().take(60).collect::<String>()))
                });
                if let Some(why) = bad {
                    report.refused.push((key.to_string(), why));
                    continue;
                }
            }
            match self.set(key, value.clone()) {
                Ok(()) => report.applied.push(key.to_string()),
                Err(e) => report.refused.push((key.to_string(), e)),
            }
        }
        for key in settings.keys().filter(|k| !SETTINGS_ORDER.contains(&k.as_str())) {
            report.refused.push((key.clone(), "unknown setting".into()));
        }
        if let Some(list) = doc.get("networks").and_then(|n| serde_json::from_value::<Vec<crate::profiles::Profile>>(n.clone()).ok()) {
            report.networks = crate::profiles::import(&list);
        }
        Ok(report)
    }

    /// Where `site` goes as things are set, and why ("Why this route?").
    /// Instant: nothing is tried.
    pub fn explain_route(&self, site: &str) -> Result<policy::Route, String> {
        let l = self.live.read().unwrap();
        explain(&l, site)
    }

    /// The programs people ask about: running or not, whether they follow
    /// the system proxy setting, UDP, and where their web traffic goes.
    pub fn app_coverage(&self) -> Vec<policy::AppCoverage> {
        let running = running_exes();
        let active = self.running() && self.proxy_on.load(Ordering::Relaxed);
        let l = self.live.read().unwrap();
        policy::coverage(&l, &running, active)
    }
}

const SETTINGS_FORMAT: &str = "trustdpi-settings";

/// The settings a settings file may hold, in the order they're applied.
const SETTINGS_ORDER: [&str; 17] = [
    "strategy",
    "auto_strategy",
    "doh",
    "dns_resolvers",
    "dns_system_fallback",
    "https_upgrade",
    "route_all",
    "domains",
    "excluded",
    "gaming_safe",
    "language",
    "theme",
    "close_to_tray",
    "auto_update",
    "restart_discord_at_start",
    "system_proxy",
    "port",
];

#[derive(Serialize, Default, Debug)]
pub struct ImportReport {
    pub applied: Vec<String>,
    pub refused: Vec<(String, String)>,
    pub networks: usize,
}

/// [`policy::route`] for what someone typed: a site, an address, a local name.
pub fn explain(live: &Live, site: &str) -> Result<policy::Route, String> {
    let trimmed = site.trim();
    let http = trimmed.to_ascii_lowercase().starts_with("http://");
    let host = normalize_domain(trimmed)
        .or_else(|| {
            // A plain local name or an address, which normalize_domain refuses.
            let bare = trimmed.trim_start_matches("http://").trim_start_matches("https://").split(['/', ':']).next().unwrap_or("").to_ascii_lowercase();
            (!bare.is_empty() && bare.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')).then_some(bare)
        })
        .ok_or("not a site address")?;
    let blocked = doh::hosts_blocked(&host);
    Ok(policy::route(live, &host, http, blocked))
}

/// The names of running programs (for Discord's "running" badge).
fn running_exes() -> Vec<String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("tasklist").args(["/FO", "CSV", "/NH"]).creation_flags(0x0800_0000).output();
        out.map(|o| String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| l.split(',').next().map(|n| n.trim_matches('"').to_string())).collect()).unwrap_or_default()
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("/bin/ps").args(["-axco", "comm="]).output().map(|o| String::from_utf8_lossy(&o.stdout).lines().map(|l| l.trim().to_string()).collect()).unwrap_or_default()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    Vec::new()
}
