#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! TRustDPI: gets Discord (and other sites blocked by SNI filtering) past
//! Türkiye's DPI, from one small program with no services, drivers or
//! administrator rights. See README.md.

mod bench;
mod cockpit;
mod config;
mod diag;
mod doctor;
mod engine;
mod gui;
mod lang;
#[cfg(any(target_os = "macos", test))]
mod mac_proxy;
mod profiles;
mod service;
mod system;
mod update;

use engine::desync::Strategy;
use std::sync::{Arc, RwLock};

const HELP: &str = "TRustDPI — DPI bypass for Discord and other blocked sites

USAGE:
  gecit                       open the window (the usual way)
  gecit --minimized           open it minimized (how it starts with Windows)
  gecit --check [HOST...]     test which strategy gets past this connection's filter
  gecit --serve [--port N] [--strategy NAME]
                              run only the proxy (SOCKS5 + HTTP on 127.0.0.1), no window
  gecit --restore-proxy       put Windows' proxy setting back (after a crash)
  gecit --warp on|off|status  connect or disconnect Cloudflare WARP (the installed client)
  gecit --update              download and install the latest version, if it's newer
  gecit --dns [URL]           measure the DoH resolvers (or one HTTPS resolver address) on this network
  gecit --bench               an optional speed test: 5 small downloads (500 kB) from Cloudflare's
                              speed test, directly and through TRustDPI (which must be running)
  gecit --why SITE            where SITE's traffic goes as set, and which rule decides it
  gecit --report [--json]     a diagnostic report (--json: the doctor's steps, conflicts and programs too) to paste when asking for help (no sites, no IP)

STRATEGIES: tlsrec-sni (default), tlsrec-sni-one-segment, tlsrec-multi, tcp-sni, none

Made by Emirhan Kızıloğlu — https://emirhankiziloglu.com
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();

    // Started by TRustDPI itself: waits for it to end, then puts the proxy
    // setting back if it ended without doing so (a crash, Task Manager).
    if has("--guard") {
        if let Some(pid) = value("--guard").and_then(|p| p.parse().ok()) {
            system::wait_for_exit(pid);
            std::thread::sleep(std::time::Duration::from_millis(500));
            put_proxy_back_unless_running("TRustDPI ended without putting the proxy setting back");
        }
        return;
    }

    if has("--help") || has("-h") || has("--check") || has("--serve") || has("--restore-proxy") || has("--warp") || has("--update") || has("--report") || has("--dns") || has("--why") || has("--bench") {
        attach_console();
        init_log(true);
        if has("--help") || has("-h") {
            print!("{HELP}");
        } else if has("--check") {
            check(args.iter().skip_while(|a| *a != "--check").skip(1).filter(|a| !a.starts_with("--")).cloned().collect());
        } else if has("--warp") {
            let w = match value("--warp").as_deref() {
                Some("on") => system::set_warp(true).map(|_| ()),
                Some("off") => system::set_warp(false).map(|_| ()),
                _ => Ok(()),
            };
            if let Err(e) = w {
                eprintln!("WARP: {e}");
            }
            // The tunnel takes a moment to come up or down.
            let want = value("--warp");
            let mut status = system::warp_status();
            for _ in 0..20 {
                if want.as_deref() == Some("on") && status.connected || want.as_deref() == Some("off") && !status.connected || !matches!(want.as_deref(), Some("on" | "off")) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
                status = system::warp_status();
            }
            if status.installed {
                println!("WARP: {}{}", status.state, status.reason.map(|r| format!(" ({r})")).unwrap_or_default());
            } else {
                println!("Cloudflare WARP isn't installed: https://one.one.one.one/");
            }
        } else if has("--bench") {
            match bench::run(config::Config::load().port) {
                Ok(b) => println!("{}", serde_json::to_string_pretty(&b).unwrap_or_default()),
                Err(e) => eprintln!("speed test: {e}"),
            }
        } else if has("--why") {
            why(value("--why").unwrap_or_default());
        } else if has("--dns") {
            dns_lab(value("--dns").filter(|v| !v.starts_with("--")));
        } else if has("--report") && has("--json") {
            let d = service::Core::new().doctor();
            println!("{}", serde_json::to_string_pretty(&d).unwrap_or_default());
        } else if has("--report") {
            // The same report as Settings → Troubleshooting, for the console
            // (TRustDPI itself not running in this process).
            let report = service::Core::new().diagnostics();
            // This process isn't the TRustDPI that may be running; say which is.
            let running = gecit_answers(config::Config::load().port);
            let report = if running {
                // This process's proxy setting and session say nothing about
                // the window's: left out (Settings → Troubleshooting has them).
                report
                    .replacen("TRustDPI: stopped · system proxy off · ", "TRustDPI: running (in the window; this report is from the console) · ", 1)
                    .lines()
                    .filter(|l| !l.starts_with("This session:") && !l.starts_with("Needed another way:"))
                    .map(|l| {
                        format!(
                            "{l}
"
                        )
                    })
                    .collect::<String>()
            } else {
                report.replacen("TRustDPI: stopped", "TRustDPI: not running", 1)
            };
            print!("{report}");
        } else if has("--update") {
            update_now();
        } else if has("--restore-proxy") && has("--at-sign-in") {
            // After Windows went down with TRustDPI running: unless TRustDPI is
            // started again at sign-in, its setting would leave no internet.
            std::thread::sleep(std::time::Duration::from_secs(20));
            if !put_proxy_back_unless_running("the proxy setting was still TRustDPI's at sign-in") {
                // TRustDPI started at sign-in: Windows used up the entry it had
                // set again, so it's set once more for next time.
                system::set_restore_at_sign_in(true);
            }
        } else if has("--restore-proxy") {
            let cfg = config::Config::load();
            match system::stop_using_script(cfg.previous_proxy.as_ref()) {
                Ok(()) => println!("Windows' proxy setting is back to how it was."),
                Err(e) => eprintln!("Couldn't change Windows' proxy setting: {e}"),
            }
        } else {
            let port = value("--port").and_then(|p| p.parse().ok()).unwrap_or(config::DEFAULT_PORT);
            let strategy = match value("--strategy") {
                Some(s) => Strategy::from_label(&s).unwrap_or_else(|| {
                    eprintln!("unknown strategy {s:?}\n\n{HELP}");
                    std::process::exit(2)
                }),
                None => Strategy::default(),
            };
            serve(port, strategy);
        }
        return;
    }

    init_log(false);
    log::info!("TRustDPI {} starting", env!("CARGO_PKG_VERSION"));
    gui::run(has("--minimized"));
}

/// `--dns`: the DNS Health Lab from the console. The configured resolvers
/// (or `url` alone) asked for the test names; per resolver the median, p95
/// and failures. Nothing is saved.
/// `--why`: the route for one site, with the settings as saved.
fn why(site: String) {
    let cfg = config::Config::load();
    let live = engine::Live { port: cfg.port, strategy: cfg.strategy, domains: cfg.domains, excluded: cfg.excluded, https_upgrade: cfg.https_upgrade, route_all: cfg.route_all, gaming_safe: cfg.gaming_safe };
    match service::explain(&live, &site) {
        Ok(r) => {
            let via = match r.via {
                engine::policy::Via::Trustdpi => "through TRustDPI",
                engine::policy::Via::Direct => "directly (TRustDPI isn't involved)",
                engine::policy::Via::Blocked => "nowhere: refused",
            };
            let because = match r.rule {
                engine::policy::Rule::Local => "it's a local name or address".to_string(),
                engine::policy::Rule::HostsBlocked => "the hosts file blocks it (0.0.0.0)".to_string(),
                engine::policy::Rule::GamingSafe => format!("Gaming Safe Mode is on and it's a game service ({})", r.matched.unwrap_or_default()),
                engine::policy::Rule::Exception => format!("it's an exception ({})", r.matched.unwrap_or_default()),
                engine::policy::Rule::AllSites => "every site goes through TRustDPI".to_string(),
                engine::policy::Rule::Listed => format!("it's on the list ({})", r.matched.unwrap_or_default()),
                engine::policy::Rule::HttpUpgrade => "it's an http:// address and HTTPS upgrade is on".to_string(),
                engine::policy::Rule::NotListed => "it isn't on the list".to_string(),
            };
            println!("{}: {via}, because {because}.", r.host);
            if !cfg.system_proxy {
                println!("(The system proxy setting is off: programs that follow it connect directly anyway.)");
            }
        }
        Err(e) => eprintln!("{e}"),
    }
}

fn dns_lab(url: Option<String>) {
    use engine::resolvers;
    let cfg = config::Config::load();
    match url {
        Some(u) => match resolvers::validate_url(&u) {
            Ok(u) => resolvers::set_active(&[u]),
            Err(e) => {
                eprintln!("{u}: {e}");
                std::process::exit(2);
            }
        },
        None => resolvers::set_active(&cfg.dns_resolvers),
    }
    static NEVER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    println!("Asking {} resolver(s) for {} ...", resolvers::active_urls().len(), resolvers::TEST_NAMES.join(", "));
    for _ in 0..3 {
        engine::doh::measure(&NEVER);
    }
    let view = resolvers::view(false);
    println!("{:<16} {:>8} {:>8} {:>8}  address", "resolver", "median", "p95", "failed");
    for r in view.resolvers.iter().filter(|r| r.active) {
        let ms = |v: Option<u32>| v.map_or("-".to_string(), |m| format!("{m} ms"));
        println!("{:<16} {:>8} {:>8} {:>8}  {}", r.name, ms(r.median_ms), ms(r.p95_ms), format!("{}/{}", r.errors, r.samples), r.url);
    }
    println!("First: {} ({})", view.first.unwrap_or_else(|| "-".into()), view.reason);
}

/// Whether a TRustDPI answers on `port` (not just any program there).
fn gecit_answers(port: u16) -> bool {
    use std::io::{Read, Write};
    let Ok(mut s) = std::net::TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], port)), std::time::Duration::from_secs(2)) else { return false };
    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(3)));
    if s.write_all(b"GET / HTTP/1.0\r\n\r\n").is_err() {
        return false;
    }
    let mut answer = Vec::new();
    let _ = s.take(4096).read_to_end(&mut answer);
    String::from_utf8_lossy(&answer).contains("is running")
}

/// The proxy setting back as it was before TRustDPI, if it's still TRustDPI's
/// and no TRustDPI is there to answer it. False: a TRustDPI is running.
fn put_proxy_back_unless_running(why: &str) -> bool {
    if !system::proxy_is_ours() {
        return true;
    }
    let cfg = config::Config::load();
    if gecit_answers(cfg.port) {
        return false;
    }
    init_log(false);
    match system::stop_using_script(cfg.previous_proxy.as_ref()) {
        Ok(()) => log::warn!("{why}; put back"),
        Err(e) => log::error!("{why}; couldn't put it back: {e}"),
    }
    true
}

/// `--update`: the latest version, from the console. A running TRustDPI isn't
/// restarted (the setup closes it; a portable or Mac one keeps running the
/// old version until it's opened again).
fn update_now() {
    println!("TRustDPI {}: checking GitHub ...", update::current());
    match update::check() {
        Ok(false) => println!("Up to date."),
        Ok(true) => {
            println!("TRustDPI {} is out; downloading ...", update::view().latest.unwrap_or_default());
            match update::install().and_then(update::relaunch_setup_only) {
                Ok(()) => println!("Done."),
                Err(e) => {
                    eprintln!("Update failed: {e}");
                    std::process::exit(1);
                }
            }
        }
        Err(e) => {
            eprintln!("Couldn't check for updates: {e}");
            std::process::exit(1);
        }
    }
}

/// `--check`: the strategy table, on the console.
fn check(hosts: Vec<String>) {
    let hosts: Vec<String> = if hosts.is_empty() { engine::probe::TEST_HOSTS.iter().map(|h| h.to_string()).collect() } else { hosts };
    println!("Testing {} ...\n", hosts.join(", "));
    let report = engine::probe::run(&hosts);
    for row in &report.rows {
        let cells: Vec<String> = row
            .outcomes
            .iter()
            .map(|(h, o)| match o {
                engine::probe::Outcome::Answered(ms) => format!("{h}: ok {ms} ms"),
                engine::probe::Outcome::Blocked => format!("{h}: BLOCKED"),
                engine::probe::Outcome::NoConnection => format!("{h}: no connection"),
            })
            .collect();
        println!("  {:<24} {}", row.strategy.label(), cells.join("   "));
    }
    for h in &report.unresolved {
        println!("  (couldn't look up {h})");
    }
    println!();
    match (report.blocked, report.best) {
        (false, _) => println!("Not blocked here: no bypass is needed."),
        (true, Some(s)) => println!("Blocked here. Works: {}", s.label()),
        (true, None) => println!("Blocked here, and no strategy got through. Your ISP may block Discord's addresses, not only its name."),
    }
}

/// `--serve`: the proxy alone, until Ctrl+C.
fn serve(port: u16, strategy: Strategy) {
    let cfg = config::Config::load();
    engine::doh::ENABLED.store(cfg.doh, std::sync::atomic::Ordering::Relaxed);
    let live = Arc::new(RwLock::new(engine::Live { port, strategy, domains: cfg.domains, excluded: cfg.excluded, https_upgrade: cfg.https_upgrade, route_all: cfg.route_all, gaming_safe: cfg.gaming_safe }));
    match engine::Engine::start(port, live, Arc::new(engine::Stats::default())) {
        Ok(e) => {
            println!("TRustDPI {}: SOCKS5 and HTTP proxy on {} ({}). Ctrl+C stops it.", env!("CARGO_PKG_VERSION"), e.addr, strategy.label());
            loop {
                std::thread::park();
            }
        }
        Err(e) => {
            eprintln!("Couldn't listen on 127.0.0.1:{port}: {e}");
            std::process::exit(1);
        }
    }
}

/// A console program's output, from a windowed exe started in a console.
fn attach_console() {
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::System::Console::AttachConsole(windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS);
    }
}

/// The log: `%APPDATA%\Gecit\gecit.log`, or the console. Appended to (a
/// second start, which only hands over to the running TRustDPI, mustn't wipe
/// its log); over 1 MB it moves to `gecit.old.log`.
fn init_log(console: bool) {
    let mut b = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"));
    if !console {
        if let Some(d) = config::dir() {
            let _ = std::fs::create_dir_all(&d);
            let path = d.join("gecit.log");
            if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1 << 20) {
                let _ = std::fs::rename(&path, d.join("gecit.old.log"));
            }
            if let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
                b.target(env_logger::Target::Pipe(Box::new(f)));
            }
        }
    }
    let _ = b.try_init();
}
