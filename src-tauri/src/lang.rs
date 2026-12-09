//! Turkish or English: the setting when there is one, otherwise Turkish when
//! Windows' display language, format or region is Turkish.

use std::sync::atomic::{AtomicU8, Ordering};

/// 0: not decided yet, 1: Turkish, 2: English.
static LANG: AtomicU8 = AtomicU8::new(0);

fn detect() -> bool {
    if let Ok(v) = std::env::var("GECIT_LANG") {
        return v.to_ascii_lowercase().starts_with("tr");
    }
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Globalization::*;
        // Primary language 0x1f is Turkish; GeoID 235 is Turkey.
        GetUserDefaultUILanguage() & 0x3ff == 0x1f || GetUserDefaultLCID() & 0x3ff == 0x1f || GetUserGeoID(GEOCLASS_NATION) == 235
    }
    #[cfg(not(windows))]
    {
        std::env::var("LANG").is_ok_and(|l| l.starts_with("tr"))
    }
}

pub fn turkish() -> bool {
    match LANG.load(Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => {
            let tr = detect();
            LANG.store(if tr { 1 } else { 2 }, Ordering::Relaxed);
            tr
        }
    }
}

/// Use Turkish (true) or English from now on.
pub fn set_turkish(tr: bool) {
    LANG.store(if tr { 1 } else { 2 }, Ordering::Relaxed);
}

/// The text in the interface's language.
pub fn t(tr: &'static str, en: &'static str) -> &'static str {
    if turkish() { tr } else { en }
}
