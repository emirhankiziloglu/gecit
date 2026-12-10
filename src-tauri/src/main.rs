#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Geçit: gets Discord (and other sites blocked by SNI filtering) past
//! Turkey's DPI, from one small program with no services, drivers or
//! administrator rights. See README.md.

mod config;
mod service;
mod engine;
mod gui;
mod lang;
mod system;
mod update;

use engine::desync::Strategy;
use std::sync::{Arc, RwLock};

const HELP: &str = "Geçit — DPI bypass for Discord and other blocked sites

USAGE:
  gecit                       open the window (the usual way)
  gecit --minimized           open it minimized (how it starts with Windows)
  gecit --check [HOST...]     test which strategy gets past this connection's filter
  gecit --serve [--port N] [--strategy NAME]
                              run only the proxy (SOCKS5 + HTTP on 127.0.0.1), no window
  gecit --restore-proxy       put Windows' proxy setting back (after a crash)
  gecit --warp on|off|status  connect or disconnect Cloudflare WARP (the installed client)
  gecit --update              download and install the latest version, if it's newer

STRATEGIES: tlsrec-sni (default), tlsrec-sni-one-segment, tlsrec-multi, tcp-sni, none

Made by Emirhan Kızıloğlu — https://emirhankiziloglu.com
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();

    if has("--help") || has("-h") || has("--check") || has("--serve") || has("--restore-proxy") || has("--warp") || has("--update") {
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
        } else if has("--update") {
            update_now();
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
    log::info!("Geçit {} starting", env!("CARGO_PKG_VERSION"));
    update::clean_up();
    gui::run(has("--minimized"));
}

/// `--update`: the latest version, from the console. A running Geçit isn't
/// restarted (the setup closes it; a portable or Mac one keeps running the
/// old version until it's opened again).
fn update_now() {
    println!("Geçit {}: checking GitHub ...", update::current());
    match update::check() {
        Ok(false) => println!("Up to date."),
        Ok(true) => {
            println!("Geçit {} is out; downloading ...", update::view().latest.unwrap_or_default());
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
    let live = Arc::new(RwLock::new(engine::Live { port, strategy, domains: cfg.domains, https_upgrade: cfg.https_upgrade, route_all: cfg.route_all }));
    match engine::Engine::start(port, live, Arc::new(engine::Stats::default())) {
        Ok(e) => {
            println!("Geçit {}: SOCKS5 and HTTP proxy on {} ({}). Ctrl+C stops it.", env!("CARGO_PKG_VERSION"), e.addr, strategy.label());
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
/// second start, which only hands over to the running Geçit, mustn't wipe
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
