//! Geçit's window.

use crate::config::Config;
use crate::engine::desync::Strategy;
use crate::engine::probe::{Outcome, Report};
use crate::engine::{doh, normalize_domain, Engine, Live, Stats};
use crate::lang::t;
use crate::system;
use eframe::egui::{self, Color32, RichText, Rounding, Stroke};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

const GREEN: Color32 = Color32::from_rgb(0x3b, 0xa5, 0x5c);
const RED: Color32 = Color32::from_rgb(0xed, 0x42, 0x45);
const AMBER: Color32 = Color32::from_rgb(0xf0, 0xb2, 0x32);
const ACCENT: Color32 = Color32::from_rgb(0xe0, 0x4e, 0x39);
const MUTED: Color32 = Color32::from_rgb(0x9a, 0x9c, 0xa3);
const CARD: Color32 = Color32::from_rgb(0x23, 0x25, 0x2b);
const BG: Color32 = Color32::from_rgb(0x18, 0x19, 0x1d);

#[derive(Clone)]
enum Probe {
    Idle,
    Running,
    Done(Report),
}

pub struct App {
    cfg: Config,
    live: Arc<RwLock<Live>>,
    stats: Arc<Stats>,
    engine: Option<Engine>,
    error: Option<String>,
    notice: Option<(String, bool)>,
    probe: Arc<Mutex<Probe>>,
    domains_text: String,
    discord: Vec<system::Discord>,
    autostart: bool,
    proxy_on: bool,
    minimize_once: bool,
}

/// The window and taskbar icon: a gate (two posts and an arch) on Geçit's red.
pub fn icon() -> egui::IconData {
    let n = 64usize;
    let mut rgba = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // Rounded square.
            let r = 14.0;
            let (cx, cy) = (fx.clamp(r, n as f32 - r), fy.clamp(r, n as f32 - r));
            let inside = (fx - cx).powi(2) + (fy - cy).powi(2) <= r * r;
            if !inside {
                continue;
            }
            // The gate: an arch of radius 16 around (32, 30), posts below it.
            let d = ((fx - 32.0).powi(2) + (fy - 30.0).powi(2)).sqrt();
            let arch = fy <= 30.0 && (11.0..=18.0).contains(&d);
            let posts = (30.0..=50.0).contains(&fy) && ((14.0..=21.0).contains(&fx) || (43.0..=50.0).contains(&fx));
            let ground = (48.0..=52.0).contains(&fy) && (10.0..=54.0).contains(&fx);
            let i = (y * n + x) * 4;
            let c = if arch || posts || ground { [0xff, 0xff, 0xff] } else { [0xe0, 0x4e, 0x39] };
            rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 0xff]);
        }
    }
    egui::IconData { rgba, width: n as u32, height: n as u32 }
}

fn bytes(n: u64) -> String {
    match n {
        n if n >= 1 << 30 => format!("{:.1} GB", n as f64 / (1u64 << 30) as f64),
        n if n >= 1 << 20 => format!("{:.1} MB", n as f64 / (1u64 << 20) as f64),
        n if n >= 1 << 10 => format!("{:.0} KB", n as f64 / 1024.0),
        n => format!("{n} B"),
    }
}

fn strategy_name(s: Strategy) -> &'static str {
    match s {
        Strategy::None => t("Hiçbiri (doğrudan)", "None (direct)"),
        Strategy::TlsrecSni => t("TLS kaydını böl, ayrı paketler (önerilen)", "Split TLS record, separate packets (recommended)"),
        Strategy::TlsrecSniOneSegment => t("TLS kaydını böl, tek paket", "Split TLS record, one packet"),
        Strategy::TlsrecMulti => t("TLS kaydını 4 parçaya böl", "Split TLS record in 4"),
        Strategy::TcpSni => t("TCP paketini böl", "Split TCP packet"),
    }
}

fn card(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none().fill(CARD).rounding(Rounding::same(10.0)).inner_margin(egui::Margin::same(14.0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).strong().size(15.0));
        ui.add_space(6.0);
        add(ui);
    });
    ui.add_space(10.0);
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, minimized: bool) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BG;
        visuals.window_fill = BG;
        visuals.selection.bg_fill = ACCENT;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT);
        cc.egui_ctx.set_visuals(visuals);
        cc.egui_ctx.style_mut(|s| {
            s.spacing.item_spacing = egui::vec2(8.0, 7.0);
            s.spacing.button_padding = egui::vec2(10.0, 5.0);
        });

        let cfg = Config::load();
        if let Some(l) = &cfg.language {
            crate::lang::set_turkish(l == "tr");
        }
        doh::ENABLED.store(cfg.doh, Ordering::Relaxed);
        let live = Arc::new(RwLock::new(Live { port: cfg.port, strategy: cfg.strategy, domains: cfg.domains.clone() }));
        let domains_text = cfg.domains.join("\n");
        let mut app = App {
            live,
            stats: Arc::new(Stats::default()),
            engine: None,
            error: None,
            notice: None,
            probe: Arc::new(Mutex::new(Probe::Idle)),
            domains_text,
            discord: system::discord_installs(),
            autostart: system::autostart(),
            proxy_on: false,
            minimize_once: minimized,
            cfg,
        };
        app.start();
        if app.cfg.auto_strategy {
            app.run_probe(&cc.egui_ctx, true);
        }
        app
    }

    fn start(&mut self) {
        if self.engine.is_some() {
            return;
        }
        match Engine::start(self.cfg.port, self.live.clone(), self.stats.clone()) {
            Ok(e) => {
                self.engine = Some(e);
                self.error = None;
                if self.cfg.system_proxy {
                    self.apply_system_proxy(true);
                }
            }
            Err(e) => {
                log::error!("couldn't listen on port {}: {e}", self.cfg.port);
                self.error = Some(format!(
                    "{} 127.0.0.1:{} ({e}). {}",
                    t("Proxy başlatılamadı:", "Couldn't start the proxy:"),
                    self.cfg.port,
                    t("Geçit zaten açık olabilir ya da port başka bir programda.", "Geçit may already be running, or another program uses the port.")
                ));
            }
        }
    }

    fn stop(&mut self) {
        self.apply_system_proxy(false);
        if let Some(e) = self.engine.take() {
            e.stop();
        }
    }

    fn apply_system_proxy(&mut self, on: bool) {
        if on {
            match system::use_script(&self.cfg.pac_url()) {
                Ok(previous) => {
                    if previous.is_some() {
                        self.cfg.previous_proxy = previous;
                        self.cfg.save();
                    }
                    self.proxy_on = true;
                    log::info!("Windows proxy setting: {}", self.cfg.pac_url());
                }
                Err(e) => {
                    log::error!("couldn't set Windows' proxy setting: {e}");
                    self.notice = Some((format!("{} {e}", t("Windows proxy ayarı değiştirilemedi:", "Couldn't change Windows' proxy setting:")), false));
                }
            }
        } else if self.proxy_on {
            if let Err(e) = system::stop_using_script(self.cfg.previous_proxy.as_ref()) {
                log::error!("couldn't put Windows' proxy setting back: {e}");
            }
            self.proxy_on = false;
        }
    }

    fn run_probe(&mut self, ctx: &egui::Context, apply_best: bool) {
        *self.probe.lock().unwrap() = Probe::Running;
        let (probe, ctx, live) = (self.probe.clone(), ctx.clone(), self.live.clone());
        std::thread::spawn(move || {
            let hosts: Vec<String> = crate::engine::probe::TEST_HOSTS.iter().map(|h| h.to_string()).collect();
            let report = crate::engine::probe::run(&hosts);
            log::info!("strategy test: blocked={} best={:?}", report.blocked, report.best.map(Strategy::label));
            if apply_best {
                if let Some(best) = report.best {
                    live.write().unwrap().strategy = best;
                }
            }
            *probe.lock().unwrap() = Probe::Done(report);
            ctx.request_repaint();
        });
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Geçit").size(26.0).strong().color(Color32::WHITE));
            ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).color(MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let running = self.engine.is_some();
                let label = if running { t("Durdur", "Stop") } else { t("Başlat", "Start") };
                let button = egui::Button::new(RichText::new(label).strong()).fill(if running { Color32::from_gray(60) } else { ACCENT });
                if ui.add_sized([96.0, 32.0], button).clicked() {
                    if running { self.stop() } else { self.start() }
                }
                let other = if crate::lang::turkish() { "EN" } else { "TR" };
                if ui.add_sized([40.0, 32.0], egui::Button::new(other)).on_hover_text(t("Dil", "Language")).clicked() {
                    let tr = !crate::lang::turkish();
                    crate::lang::set_turkish(tr);
                    self.cfg.language = Some(if tr { "tr" } else { "en" }.into());
                    self.cfg.save();
                }
            });
        });
        ui.label(RichText::new(t("Discord ve engelli siteler için DPI aşımı. Servis, sürücü ya da yönetici izni yok.", "DPI bypass for Discord and blocked sites. No services, drivers or administrator rights.")).color(MUTED));
        ui.add_space(10.0);
    }

    fn status(&mut self, ui: &mut egui::Ui) {
        card(ui, t("Durum", "Status"), |ui| {
            let (dot, text) = match (&self.engine, &self.error) {
                (Some(e), _) => (GREEN, format!("{} 127.0.0.1:{}", t("Çalışıyor —", "Running —"), e.addr.port())),
                (None, Some(_)) => (RED, t("Başlatılamadı", "Couldn't start").to_string()),
                (None, None) => (MUTED, t("Durduruldu", "Stopped").to_string()),
            };
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 5.0, dot);
                ui.label(RichText::new(text).strong());
            });
            if let Some(e) = &self.error {
                ui.label(RichText::new(e).color(RED));
            }
            if self.engine.is_some() {
                let s = &self.stats;
                ui.label(
                    RichText::new(format!(
                        "{}: {}   {}: {}   {}: {}   {}: {}",
                        t("Bağlantı", "Connections"),
                        s.total.load(Ordering::Relaxed),
                        t("açık", "open"),
                        s.active.load(Ordering::Relaxed),
                        t("giden", "sent"),
                        bytes(s.up.load(Ordering::Relaxed)),
                        t("gelen", "received"),
                        bytes(s.down.load(Ordering::Relaxed)),
                    ))
                    .color(MUTED),
                );
                let recent: Vec<String> = s.recent.lock().unwrap().iter().take(6).cloned().collect();
                if !recent.is_empty() {
                    ui.label(RichText::new(format!("{} {}", t("Son:", "Recent:"), recent.join(", "))).small().color(MUTED));
                }
                let proxy_line = if self.proxy_on {
                    t("Windows proxy ayarı açık: tarayıcılar ve Discord listedeki siteler için Geçit'i kullanıyor.", "Windows proxy setting on: browsers and Discord use Geçit for the listed sites.")
                } else {
                    t("Windows proxy ayarı kapalı: yalnızca Geçit'i proxy olarak kullanan uygulamalar geçiyor.", "Windows proxy setting off: only apps set to use Geçit as their proxy go through it.")
                };
                ui.label(RichText::new(proxy_line).small());
            }
            if let Some((n, ok)) = &self.notice {
                ui.label(RichText::new(n).color(if *ok { GREEN } else { AMBER }));
            }
        });
    }

    fn method(&mut self, ui: &mut egui::Ui) {
        let probe = self.probe.lock().unwrap().clone();
        card(ui, t("Yöntem", "Method"), |ui| {
            let mut current = self.live.read().unwrap().strategy;
            egui::ComboBox::from_id_salt("strategy").width(ui.available_width() - 4.0).selected_text(strategy_name(current)).show_ui(ui, |ui| {
                for s in Strategy::BYPASSES.into_iter().chain([Strategy::None]) {
                    ui.selectable_value(&mut current, s, strategy_name(s));
                }
            });
            if current != self.live.read().unwrap().strategy {
                self.live.write().unwrap().strategy = current;
                self.cfg.strategy = current;
                self.cfg.auto_strategy = false;
                self.cfg.save();
            }
            ui.horizontal(|ui| {
                if ui.checkbox(&mut self.cfg.auto_strategy, t("Her açılışta en iyisini otomatik seç", "Pick the best one automatically at every start")).changed() {
                    self.cfg.save();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let running = matches!(probe, Probe::Running);
                    if ui.add_enabled(!running, egui::Button::new(t("Şimdi test et", "Test now"))).clicked() {
                        self.run_probe(ui.ctx(), false);
                    }
                    if running {
                        ui.spinner();
                    }
                });
            });
            if let Probe::Done(report) = &probe {
                ui.add_space(4.0);
                egui::Grid::new("probe").striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                    ui.label("");
                    for (h, _) in report.rows.first().map(|r| r.outcomes.as_slice()).unwrap_or_default() {
                        ui.label(RichText::new(h.as_str()).small().color(MUTED));
                    }
                    ui.end_row();
                    for row in &report.rows {
                        let name = if row.strategy == Strategy::None { t("doğrudan", "direct") } else { row.strategy.label() };
                        ui.label(RichText::new(name).small());
                        for (_, o) in &row.outcomes {
                            match o {
                                Outcome::Answered(ms) => ui.label(RichText::new(format!("✔ {ms} ms")).small().color(GREEN)),
                                Outcome::Blocked => ui.label(RichText::new(t("✖ engellendi", "✖ blocked")).small().color(RED)),
                                Outcome::NoConnection => ui.label(RichText::new(t("bağlantı yok", "no connection")).small().color(AMBER)),
                            };
                        }
                        ui.end_row();
                    }
                });
                let verdict = match (report.blocked, report.best) {
                    (false, _) => (t("Bu bağlantıda Discord engelli değil.", "Discord isn't blocked on this connection."), GREEN),
                    (true, Some(_)) => (t("Engel var; işaretli yöntemlerden biri aşıyor.", "Blocked; a checked method gets past it."), GREEN),
                    (true, None) => (t("Hiçbir yöntem aşamadı: servis sağlayıcın adresleri de engelliyor olabilir.", "No method got through: your ISP may block the addresses too."), RED),
                };
                ui.label(RichText::new(verdict.0).color(verdict.1));
                if let Some(best) = report.best {
                    if best != self.live.read().unwrap().strategy && !self.cfg.auto_strategy {
                        if ui.button(format!("{} {}", t("Bunu kullan:", "Use this:"), best.label())).clicked() {
                            self.live.write().unwrap().strategy = best;
                            self.cfg.strategy = best;
                            self.cfg.save();
                        }
                    }
                }
            }
        });
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        card(ui, t("Ayarlar", "Settings"), |ui| {
            let mut on = self.cfg.system_proxy;
            if ui.checkbox(&mut on, t("Windows proxy ayarını kullan (yalnızca listedeki siteler)", "Use Windows' proxy setting (listed sites only)")).changed() {
                self.cfg.system_proxy = on;
                self.cfg.save();
                if self.engine.is_some() {
                    self.apply_system_proxy(on);
                }
            }
            ui.label(RichText::new(t("Chrome, Edge, Firefox, Opera, Brave ve Discord bunu kullanır. Geçit kapanınca ayar eski haline döner.", "Chrome, Edge, Firefox, Opera, Brave and Discord follow it. It goes back when Geçit closes.")).small().color(MUTED));
            ui.add_space(4.0);
            if ui.checkbox(&mut self.cfg.doh, t("Şifreli DNS (DNS over HTTPS) kullan", "Use encrypted DNS (DNS over HTTPS)")).changed() {
                doh::ENABLED.store(self.cfg.doh, Ordering::Relaxed);
                self.cfg.save();
            }
            let mut auto = self.autostart;
            if ui.checkbox(&mut auto, t("Windows açılınca başlat (küçültülmüş)", "Start with Windows (minimized)")).changed() {
                match system::set_autostart(auto) {
                    Ok(()) => self.autostart = auto,
                    Err(e) => self.notice = Some((format!("{e}"), false)),
                }
            }
        });
    }

    fn discord(&mut self, ui: &mut egui::Ui) {
        let port = self.engine.as_ref().map(|e| e.addr.port());
        card(ui, "Discord", |ui| {
            if self.discord.is_empty() {
                ui.label(RichText::new(t("Discord masaüstü uygulaması bulunamadı. Tarayıcıda discord.com/app de çalışır.", "Discord's desktop app wasn't found. discord.com/app works in the browser too.")).color(MUTED));
                return;
            }
            ui.label(RichText::new(t("Discord'u Geçit'i kullanarak yeniden başlatır (açıksa kapatılır).", "Restarts Discord using Geçit (closes it if it's open).")).small().color(MUTED));
            for d in self.discord.clone() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(d.name).strong());
                    if system::drover_installed(&d) {
                        ui.label(RichText::new(t("(SplitWire drover kurulu)", "(SplitWire's drover installed)")).small().color(AMBER))
                            .on_hover_text(t("SplitWire-Turkey'in version.dll'i Discord'u ByeDPI'a (127.0.0.1:1080) yönlendirir. Geçit'i kullanmak için SplitWire'da ByeDPI'ı kaldır.", "SplitWire-Turkey's version.dll sends Discord to ByeDPI (127.0.0.1:1080). Remove ByeDPI in SplitWire to use Geçit."));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_enabled(port.is_some(), egui::Button::new(t("Geçit ile yeniden başlat", "Restart with Geçit"))).clicked() {
                            self.notice = Some(match system::restart_discord(&d, port.unwrap_or_default()) {
                                Ok(()) => (format!("{} {}", d.name, t("Geçit ile başlatıldı.", "started with Geçit.")), true),
                                Err(e) => (format!("{}: {e}", d.name), false),
                            });
                        }
                    });
                });
            }
        });
    }

    fn sites(&mut self, ui: &mut egui::Ui) {
        card(ui, t("Siteler", "Sites"), |ui| {
            ui.label(RichText::new(t("Windows proxy ayarıyla Geçit'ten geçen siteler (alt alan adları dahil), satır başına bir tane.", "Sites sent through Geçit by the Windows proxy setting (subdomains included), one per line.")).small().color(MUTED));
            ui.add(egui::TextEdit::multiline(&mut self.domains_text).desired_rows(6).desired_width(f32::INFINITY).code_editor());
            let parsed: Vec<String> = {
                let mut v: Vec<String> = self.domains_text.lines().filter_map(normalize_domain).collect();
                v.dedup();
                v
            };
            ui.horizontal(|ui| {
                let changed = parsed != self.cfg.domains;
                if ui.add_enabled(changed, egui::Button::new(t("Kaydet", "Save"))).clicked() {
                    self.cfg.domains = parsed.clone();
                    self.cfg.save();
                    self.live.write().unwrap().domains = parsed.clone();
                    self.domains_text = parsed.join("\n");
                    if self.proxy_on {
                        self.apply_system_proxy(true);
                    }
                }
                if ui.button(t("Varsayılana dön", "Reset to default")).clicked() {
                    self.domains_text = crate::config::DEFAULT_DOMAINS.join("\n");
                }
            });
        });
    }

    fn footer(&mut self, ui: &mut egui::Ui) {
        let port = self.engine.as_ref().map_or(self.cfg.port, |e| e.addr.port());
        ui.label(
            RichText::new(format!(
                "{} 127.0.0.1:{port}",
                t("Başka uygulamalar için SOCKS5 / HTTP proxy:", "SOCKS5 / HTTP proxy for other apps:")
            ))
            .small()
            .color(MUTED),
        );
        ui.horizontal(|ui| {
            ui.hyperlink_to(RichText::new("github.com/emirhankiziloglu/gecit").small(), "https://github.com/emirhankiziloglu/gecit");
            if let Some(d) = crate::config::dir() {
                if ui.small_button(t("Kayıtları aç", "Open logs")).clicked() {
                    let _ = std::process::Command::new("explorer").arg(d).spawn();
                }
            }
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if std::mem::take(&mut self.minimize_once) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        egui::CentralPanel::default().frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin::same(16.0))).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                self.header(ui);
                self.status(ui);
                self.method(ui);
                self.discord(ui);
                self.settings(ui);
                self.sites(ui);
                self.footer(ui);
            });
        });
        ctx.request_repaint_after(Duration::from_secs(1));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.stop();
    }
}
