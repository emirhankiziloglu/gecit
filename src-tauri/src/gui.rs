//! The window (Material UI, in WebView2) and the notification-area icon.

use crate::lang::t;
use crate::service::{Core, DiscordView, State};
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, Wry};

type CoreState<'a> = tauri::State<'a, Arc<Core>>;

/// The tray menu's Start/Stop item, relabelled as the state changes.
struct Tray {
    toggle: MenuItem<Wry>,
    warp: MenuItem<Wry>,
    icon: tauri::tray::TrayIcon<Wry>,
}

/// The tray menu brought up to date, on a thread of its own: warp-cli can be
/// slow, and commands run on the window's thread.
fn refresh_tray(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || refresh_tray_now(&app));
}

fn refresh_tray_now(app: &AppHandle) {
    let (Some(core), Some(tray)) = (app.try_state::<Arc<Core>>(), app.try_state::<Tray>()) else { return };
    let running = core.running();
    let _ = tray.toggle.set_text(if running { t("Durdur", "Stop") } else { t("Başlat", "Start") });
    let warp = crate::system::warp_status();
    let _ = tray.warp.set_enabled(warp.installed);
    let _ = tray.warp.set_text(if warp.connected { t("WARP'ı kes", "Disconnect WARP") } else { t("WARP'a bağlan", "Connect WARP") });
    let _ = tray.icon.set_tooltip(Some(if running { t("TRustDPI — çalışıyor", "TRustDPI — running") } else { t("TRustDPI — durduruldu", "TRustDPI — stopped") }));
}

/// The window brought forward, made first if there is none: in the tray
/// TRustDPI has no window at all, so WebView2's processes (most of its
/// memory) are gone too. On a thread of its own: on Windows, making a window
/// from an event handler would deadlock.
fn show_window(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        static MAKING: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _one = MAKING.lock().unwrap_or_else(|e| e.into_inner());
        let window = app.get_webview_window("main").map(Ok).unwrap_or_else(|| {
            let config = app.config().app.windows.first().cloned().unwrap_or_default();
            tauri::WebviewWindowBuilder::from_config(&app, &config)?.build()
        });
        match window {
            Ok(w) => {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
            Err(e) => log::error!("window: {e}"),
        }
    });
}

#[tauri::command]
fn get_state(core: CoreState) -> State {
    core.state()
}

#[tauri::command]
fn start(app: AppHandle, core: CoreState) -> Result<(), String> {
    let r = core.start();
    refresh_tray(&app);
    r
}

#[tauri::command]
fn stop(app: AppHandle, core: CoreState) -> Result<(), String> {
    let r = core.stop();
    refresh_tray(&app);
    r
}

#[tauri::command]
fn set_setting(core: CoreState, key: String, value: serde_json::Value) -> Result<(), String> {
    core.set(&key, value)
}

#[tauri::command]
fn run_probe(core: CoreState) {
    core.run_probe(false);
}

/// Off the window's thread: it may ask PowerShell (a few seconds).
#[tauri::command]
async fn get_discord(core: CoreState<'_>) -> Result<Vec<DiscordView>, String> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || core.discord()).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn restart_discord(core: CoreState, name: String) -> Result<(), String> {
    core.restart_discord(&name)
}

#[tauri::command]
async fn get_warp(core: CoreState<'_>) -> Result<crate::system::Warp, String> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || core.warp()).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_warp(app: AppHandle, core: CoreState<'_>, on: bool) -> Result<crate::system::Warp, String> {
    let core = core.inner().clone();
    let r = tauri::async_runtime::spawn_blocking(move || core.set_warp(on)).await.map_err(|e| e.to_string())?;
    refresh_tray(&app);
    r
}

#[tauri::command]
fn explain_route(core: CoreState<'_>, site: String) -> Result<crate::engine::policy::Route, String> {
    core.explain_route(&site)
}

#[tauri::command]
async fn doctor(core: CoreState<'_>) -> Result<crate::doctor::Doctor, String> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || core.doctor()).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn export_doctor(json: String) -> Result<String, String> {
    crate::doctor::export(&json)
}

#[tauri::command]
fn export_settings(core: CoreState<'_>) -> Result<String, String> {
    crate::doctor::save_json("trustdpi-settings", &core.export_settings())
}

#[tauri::command]
fn import_settings(app: AppHandle, core: CoreState<'_>, json: String) -> Result<crate::service::ImportReport, String> {
    let r = core.import_settings(&json);
    refresh_tray(&app);
    r
}

#[tauri::command]
async fn bench(core: CoreState<'_>) -> Result<crate::bench::Bench, String> {
    let port = core.cfg.lock().unwrap().port;
    if !core.running() {
        return Err("TRustDPI isn't running".into());
    }
    tauri::async_runtime::spawn_blocking(move || crate::bench::run(port)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn cancel_bench() {
    crate::bench::CANCEL.store(true, std::sync::atomic::Ordering::SeqCst);
}

#[tauri::command]
fn cockpit(core: CoreState<'_>) -> crate::cockpit::Cockpit {
    crate::cockpit::view(&core.stats)
}

#[tauri::command]
fn app_coverage(core: CoreState<'_>) -> Vec<crate::engine::policy::AppCoverage> {
    core.app_coverage()
}

#[tauri::command]
async fn test_site(core: CoreState<'_>, site: String) -> Result<crate::service::SiteTest, String> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || core.test_site(&site)).await.map_err(|e| e.to_string())?
}

/// A few seconds (it tests the methods): off the window's thread.
#[tauri::command]
async fn diagnostics(core: CoreState<'_>) -> Result<String, String> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || core.diagnostics()).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn measure_dns(core: CoreState) {
    core.measure_dns();
}

#[tauri::command]
fn cancel_dns_measure(core: CoreState) {
    core.cancel_dns_measure();
}

/// Before a resolver is added: valid, and answers (a second or so).
#[tauri::command]
async fn check_resolver(url: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let url = crate::engine::resolvers::validate_url(&url)?;
        crate::engine::doh::try_resolver(&url)?;
        Ok(url)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn restore_proxy(core: CoreState) -> Result<(), String> {
    core.stop()?;
    let previous = core.cfg.lock().unwrap().previous_proxy.clone();
    crate::system::stop_using_script(previous.as_ref()).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_logs() {
    if let Some(d) = crate::config::dir() {
        #[cfg(windows)]
        let _ = std::process::Command::new("explorer").arg(d).spawn();
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("/usr/bin/open").arg(d).spawn();
    }
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("only https links".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", &url]).creation_flags(0x0800_0000).spawn().map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    std::process::Command::new("/usr/bin/open").arg(&url).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// The title bar and the window's background follow the page's theme.
#[tauri::command]
fn set_title_bar(window: tauri::WebviewWindow, dark: bool) {
    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        crate::system::tint_title_bar(hwnd.0 as _, dark);
    }
    let color = if dark { tauri::window::Color(12, 12, 14, 255) } else { tauri::window::Color(250, 250, 250, 255) };
    let _ = window.set_background_color(Some(color));
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

/// Look for a newer version now (the window reads the outcome from the state).
#[tauri::command]
fn check_update() {
    std::thread::spawn(|| {
        let _ = crate::update::check();
    });
}

/// Download, check and install the newer version, then close so the new
/// one can start (the proxy setting goes back on the way out).
#[tauri::command]
fn install_update(app: AppHandle) {
    std::thread::spawn(move || {
        let Ok(done) = crate::update::install() else { return };
        match crate::update::relaunch(done) {
            Ok(()) => {
                log::info!("update: closing for the new version");
                // Long enough to read "Installing; TRustDPI will reopen…".
                std::thread::sleep(std::time::Duration::from_millis(1200));
                app.exit(0);
            }
            Err(e) => crate::update::relaunch_failed(&e),
        }
    });
}

/// At sign-in Discord's own autostart and TRustDPI's race; a Discord that
/// started first never read the proxy setting and stays stuck ("checking for
/// updates"). For the first minute and a half after TRustDPI starts this way,
/// such a Discord is restarted through TRustDPI, in the tray as it was.
fn restart_early_discord(app: AppHandle, core: Arc<Core>) {
    std::thread::spawn(move || {
        // Per edition: restarted, or how many tries failed (two at most).
        let mut tries: std::collections::HashMap<&'static str, u32> = Default::default();
        for _ in 0..45 {
            std::thread::sleep(std::time::Duration::from_secs(2));
            if !core.cfg.lock().unwrap().restart_discord_at_start || !core.running() {
                return;
            }
            for d in crate::system::discord_installs() {
                let n = tries.entry(d.name).or_default();
                if *n >= 2 || !core.discord_lost_race(&d) {
                    continue;
                }
                match core.restart_discord_as(d.name, true) {
                    Ok(()) => {
                        *n = 2;
                        log::info!("{} started before TRustDPI at sign-in; restarted through TRustDPI", d.name);
                    }
                    Err(e) => {
                        *n += 1;
                        log::warn!("{}: couldn't restart through TRustDPI: {e}", d.name);
                    }
                }
            }
            refresh_tray(&app);
        }
    });
}

/// Notices the PC moving to another network: every 3 s the route to the
/// internet is looked at (a socket call, nothing sent); a change that holds
/// for two looks in a row (6 s, so a blip or a network still coming up
/// doesn't count) has TRustDPI test the methods again. Going offline isn't a
/// change by itself; coming back on a different network is.
fn watch_network(core: Arc<Core>) {
    std::thread::spawn(move || {
        let mut known = crate::system::network_fingerprint();
        let mut pending: Option<(String, u32)> = None;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(3));
            let Some(now) = crate::system::network_fingerprint() else {
                pending = None;
                continue;
            };
            if known.as_deref() == Some(now.as_str()) {
                pending = None;
                continue;
            }
            let seen = match &pending {
                Some((p, n)) if *p == now => n + 1,
                _ => 1,
            };
            if seen >= 2 {
                core.network_changed(known.as_deref().unwrap_or("offline"), &now);
                known = Some(now);
                pending = None;
            } else {
                pending = Some((now, seen));
            }
        }
    });
}

/// With the setting on: a look for a newer version shortly after start,
/// then every 12 hours.
fn check_for_updates_now_and_then(core: Arc<Core>) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(20));
        loop {
            if core.cfg.lock().unwrap().auto_update {
                let _ = crate::update::check();
            }
            std::thread::sleep(std::time::Duration::from_secs(12 * 60 * 60));
        }
    });
}

pub fn run(minimized: bool) {
    let core = Core::new();
    let exit_core = core.clone();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_window(app)))
        .manage(core.clone())
        .invoke_handler(tauri::generate_handler![
            get_state,
            start,
            stop,
            set_setting,
            run_probe,
            get_discord,
            restart_discord,
            restore_proxy,
            open_logs,
            open_url,
            set_title_bar,
            get_warp,
            set_warp,
            quit,
            check_update,
            install_update,
            test_site,
            explain_route,
            app_coverage,
            doctor,
            export_doctor,
            export_settings,
            bench,
            cockpit,
            cancel_bench,
            import_settings,
            diagnostics,
            measure_dns,
            cancel_dns_measure,
            check_resolver
        ])
        .setup(move |app| {
            let show = MenuItem::with_id(app, "show", t("TRustDPI'ı aç", "Open TRustDPI"), true, None::<&str>)?;
            let toggle = MenuItem::with_id(app, "toggle", t("Durdur", "Stop"), true, None::<&str>)?;
            let warp = MenuItem::with_id(app, "warp", t("WARP'a bağlan", "Connect WARP"), true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", t("Çıkış", "Quit"), true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&show, &toggle, &warp, &sep, &quit])?;
            let mut builder = TrayIconBuilder::with_id("gecit").menu(&menu).show_menu_on_left_click(false).tooltip("TRustDPI");
            if let Some(icon) = app.default_window_icon() {
                builder = builder.icon(icon.clone());
            }
            let icon = builder
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => show_window(app),
                    "toggle" => {
                        if let Some(core) = app.try_state::<Arc<Core>>() {
                            if core.running() {
                                let _ = core.stop();
                            } else {
                                let _ = core.start();
                            }
                        }
                        let app = app.clone();
                        refresh_tray(&app);
                    }
                    "warp" => {
                        let app = app.clone();
                        std::thread::spawn(move || {
                            if let Some(core) = app.try_state::<Arc<Core>>() {
                                let on = !crate::system::warp_status().connected;
                                if let Err(e) = core.set_warp(on) {
                                    log::warn!("WARP: {e}");
                                }
                            }
                            refresh_tray(&app);
                        });
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        show_window(tray.app_handle());
                    }
                })
                .build(app)?;
            app.manage(Tray { toggle, warp, icon });

            // Only now, as the one running TRustDPI: a second start (which just
            // brings this window forward) mustn't delete an update under way.
            crate::update::clean_up();
            crate::system::start_guard();
            let core = app.state::<Arc<Core>>();
            if let Err(e) = core.start() {
                log::error!("start: {e}");
            }
            if minimized {
                restart_early_discord(app.handle().clone(), core.inner().clone());
            }
            let auto = core.cfg.lock().unwrap().auto_strategy;
            core.use_known_network(auto);
            if auto {
                core.run_probe(true);
            }
            check_for_updates_now_and_then(core.inner().clone());
            watch_network(core.inner().clone());
            // warp-cli can be slow: the window doesn't wait for it.
            let handle = app.handle().clone();
            refresh_tray(&handle);
            if !minimized {
                show_window(app.handle());
            }
            Ok(())
        })
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(move |_, event| match event {
            // The last window closed (no code; Quit has one): on in the tray,
            // unless closing is set to quit.
            RunEvent::ExitRequested { code: None, api, .. } if exit_core.cfg.lock().unwrap().close_to_tray => api.prevent_exit(),
            // Windows' proxy setting back as it was, connections closed.
            RunEvent::Exit => {
                let _ = exit_core.stop();
            }
            _ => {}
        }),
        Err(e) => log::error!("window: {e}"),
    }
}
