//! The interface's language: Turkish, English, Russian or Spanish. The
//! setting when there is one; otherwise the system's language (and Turkish
//! for a Turkish region).

use std::sync::atomic::{AtomicU8, Ordering};

/// 0: not decided yet; then 1 + the index in [`CODES`].
static LANG: AtomicU8 = AtomicU8::new(0);
pub const CODES: [&str; 4] = ["tr", "en", "ru", "es"];

fn detect() -> &'static str {
    if let Ok(v) = std::env::var("GECIT_LANG") {
        if let Some(c) = CODES.iter().find(|c| v.to_ascii_lowercase().starts_with(*c)) {
            return c;
        }
    }
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Globalization::*;
        // Primary language ids: 0x1f Turkish, 0x19 Russian, 0x0a Spanish. GeoID 235 is Turkey.
        let ui = GetUserDefaultUILanguage() & 0x3ff;
        if ui == 0x1f || GetUserDefaultLCID() & 0x3ff == 0x1f || GetUserGeoID(GEOCLASS_NATION) == 235 {
            return "tr";
        }
        match ui {
            0x19 => "ru",
            0x0a => "es",
            _ => "en",
        }
    }
    #[cfg(target_os = "macos")]
    {
        let read = |key: &str| {
            std::process::Command::new("/usr/bin/defaults")
                .args(["read", "-g", key])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).to_ascii_lowercase())
                .unwrap_or_default()
        };
        let languages = read("AppleLanguages");
        let first = languages.split(['"', ',', '(', ')', '\n']).map(str::trim).find(|s| !s.is_empty()).unwrap_or_default().to_string();
        if read("AppleLocale").trim().ends_with("_tr") {
            return "tr";
        }
        CODES.iter().find(|c| first.starts_with(*c)).copied().unwrap_or("en")
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let l = std::env::var("LANG").unwrap_or_default().to_ascii_lowercase();
        CODES.iter().find(|c| l.starts_with(*c)).copied().unwrap_or("en")
    }
}

/// The language in use: "tr", "en", "ru" or "es".
pub fn code() -> &'static str {
    match LANG.load(Ordering::Relaxed) {
        0 => {
            let c = detect();
            set(c);
            c
        }
        i => CODES[(i - 1) as usize],
    }
}

/// Use `code` from now on (unknown codes: English).
pub fn set(code: &str) {
    let i = CODES.iter().position(|c| *c == code).unwrap_or(1);
    LANG.store(i as u8 + 1, Ordering::Relaxed);
}

/// The text in the interface's language: Turkish and English given, Russian
/// and Spanish looked up by the English (the tray menu's few words).
pub fn t(tr: &'static str, en: &'static str) -> &'static str {
    match code() {
        "tr" => tr,
        "ru" => match en {
            "Open Geçit" => "Открыть Geçit",
            "Stop" => "Остановить",
            "Start" => "Запустить",
            "Connect WARP" => "Подключить WARP",
            "Disconnect WARP" => "Отключить WARP",
            "Quit" => "Выйти",
            "Geçit — running" => "Geçit — работает",
            "Geçit — stopped" => "Geçit — остановлен",
            other => other,
        },
        "es" => match en {
            "Open Geçit" => "Abrir Geçit",
            "Stop" => "Detener",
            "Start" => "Iniciar",
            "Connect WARP" => "Conectar WARP",
            "Disconnect WARP" => "Desconectar WARP",
            "Quit" => "Salir",
            "Geçit — running" => "Geçit — en marcha",
            "Geçit — stopped" => "Geçit — detenido",
            other => other,
        },
        _ => en,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn languages() {
        super::set("ru");
        assert_eq!(super::code(), "ru");
        assert_eq!(super::t("Durdur", "Stop"), "Остановить");
        super::set("es");
        assert_eq!(super::t("Çıkış", "Quit"), "Salir");
        super::set("xx");
        assert_eq!(super::code(), "en");
        super::set("tr");
        assert_eq!(super::t("Durdur", "Stop"), "Durdur");
    }
}
