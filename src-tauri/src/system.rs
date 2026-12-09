//! Windows integration, all per user (no administrator rights):
//!
//! - the proxy setting: Windows' "use setup script" pointed at Geçit's PAC
//!   file, so browsers and Discord send only the listed sites through Geçit;
//! - starting Discord with Geçit as its proxy;
//! - starting Geçit with Windows (the Run key).

#[cfg(windows)]
mod imp {
    use std::io;
    use std::path::PathBuf;
    use windows_sys::Win32::Networking::WinInet::*;
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Windows' proxy setting for the LAN connection: its flags and setup
    /// script address.
    #[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    pub struct ProxySetting {
        pub flags: u32,
        pub script: Option<String>,
    }

    pub fn proxy_setting() -> io::Result<ProxySetting> {
        unsafe {
            let mut options: [INTERNET_PER_CONN_OPTIONW; 2] = std::mem::zeroed();
            options[0].dwOption = INTERNET_PER_CONN_FLAGS;
            options[1].dwOption = INTERNET_PER_CONN_AUTOCONFIG_URL;
            let mut list = INTERNET_PER_CONN_OPTION_LISTW {
                dwSize: std::mem::size_of::<INTERNET_PER_CONN_OPTION_LISTW>() as u32,
                pszConnection: std::ptr::null_mut(),
                dwOptionCount: 2,
                dwOptionError: 0,
                pOptions: options.as_mut_ptr(),
            };
            let mut size = list.dwSize;
            if InternetQueryOptionW(std::ptr::null(), INTERNET_OPTION_PER_CONNECTION_OPTION, &mut list as *mut _ as *mut _, &mut size) == 0 {
                return Err(io::Error::last_os_error());
            }
            let flags = options[0].Value.dwValue;
            let p = options[1].Value.pszValue;
            let script = if p.is_null() {
                None
            } else {
                let len = (0..).take_while(|&i| *p.add(i) != 0).count();
                let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
                windows_sys::Win32::Foundation::GlobalFree(p as _);
                Some(s).filter(|s| !s.is_empty())
            };
            Ok(ProxySetting { flags, script })
        }
    }

    pub fn set_proxy_setting(setting: &ProxySetting) -> io::Result<()> {
        unsafe {
            let mut url = wide(setting.script.as_deref().unwrap_or(""));
            let mut options: [INTERNET_PER_CONN_OPTIONW; 2] = std::mem::zeroed();
            options[0].dwOption = INTERNET_PER_CONN_FLAGS;
            options[0].Value.dwValue = setting.flags;
            options[1].dwOption = INTERNET_PER_CONN_AUTOCONFIG_URL;
            options[1].Value.pszValue = url.as_mut_ptr();
            let list = INTERNET_PER_CONN_OPTION_LISTW {
                dwSize: std::mem::size_of::<INTERNET_PER_CONN_OPTION_LISTW>() as u32,
                pszConnection: std::ptr::null_mut(),
                dwOptionCount: 2,
                dwOptionError: 0,
                pOptions: options.as_mut_ptr(),
            };
            if InternetSetOptionW(std::ptr::null(), INTERNET_OPTION_PER_CONNECTION_OPTION, &list as *const _ as *const _, list.dwSize) == 0 {
                return Err(io::Error::last_os_error());
            }
            InternetSetOptionW(std::ptr::null(), INTERNET_OPTION_SETTINGS_CHANGED, std::ptr::null(), 0);
            InternetSetOptionW(std::ptr::null(), INTERNET_OPTION_REFRESH, std::ptr::null(), 0);
        }
        Ok(())
    }

    /// Whether a setup script address is Geçit's.
    pub fn is_ours(script: &str) -> bool {
        script.starts_with("http://127.0.0.1:") && script.contains("/gecit.pac")
    }

    /// Point Windows at `script` (keeping a manual proxy, if one is set, for
    /// what the script doesn't cover). Returns the setting it replaced, unless
    /// that was already Geçit's.
    pub fn use_script(script: &str) -> io::Result<Option<ProxySetting>> {
        let before = proxy_setting()?;
        let ours = before.script.as_deref().is_some_and(is_ours) && before.flags & PROXY_TYPE_AUTO_PROXY_URL != 0;
        let flags = (before.flags & PROXY_TYPE_PROXY) | PROXY_TYPE_DIRECT | PROXY_TYPE_AUTO_PROXY_URL;
        set_proxy_setting(&ProxySetting { flags, script: Some(script.to_string()) })?;
        Ok((!ours).then_some(before))
    }

    /// Undo [`use_script`]: back to `previous`, or to no setup script. Does
    /// nothing when the setting isn't Geçit's any more (changed meanwhile).
    pub fn stop_using_script(previous: Option<&ProxySetting>) -> io::Result<()> {
        let now = proxy_setting()?;
        if !now.script.as_deref().is_some_and(is_ours) {
            return Ok(());
        }
        let restore = match previous {
            Some(p) if !p.script.as_deref().is_some_and(is_ours) => p.clone(),
            _ => ProxySetting { flags: (now.flags & PROXY_TYPE_PROXY) | PROXY_TYPE_DIRECT, script: None },
        };
        set_proxy_setting(&restore)
    }

    // ---- Discord ----

    #[derive(Clone, Debug)]
    pub struct Discord {
        pub name: &'static str,
        /// `%LOCALAPPDATA%\Discord` (holds Update.exe and the app-* folders).
        pub dir: PathBuf,
        pub exe: &'static str,
    }

    pub fn discord_installs() -> Vec<Discord> {
        let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else { return Vec::new() };
        [("Discord", "Discord", "Discord.exe"), ("Discord PTB", "DiscordPTB", "DiscordPTB.exe"), ("Discord Canary", "DiscordCanary", "DiscordCanary.exe")]
            .into_iter()
            .map(|(name, folder, exe)| Discord { name, dir: local.join(folder), exe })
            .filter(|d| d.dir.join("Update.exe").is_file())
            .collect()
    }

    /// SplitWire-Turkey's drover (version.dll + drover.ini in Discord's app
    /// folders), which forces Discord through ByeDPI on 127.0.0.1:1080.
    pub fn drover_installed(d: &Discord) -> bool {
        std::fs::read_dir(&d.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("app-"))
            .any(|e| e.path().join("drover.ini").is_file())
    }

    fn hidden(cmd: &mut std::process::Command) -> &mut std::process::Command {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW)
    }

    /// Close Discord (all its processes) and start it again with Geçit as its
    /// proxy: Chromium's `--proxy-server` for the app, and the proxy
    /// variables for its updater.
    pub fn restart_discord(d: &Discord, port: u16) -> io::Result<()> {
        let _ = hidden(std::process::Command::new("taskkill").args(["/IM", d.exe, "/F", "/T"])).output();
        std::thread::sleep(std::time::Duration::from_millis(800));
        let proxy = format!("http://127.0.0.1:{port}");
        hidden(std::process::Command::new(d.dir.join("Update.exe")).args([
            "--processStart",
            d.exe,
            "--process-start-args",
            &format!("--proxy-server={proxy}"),
        ]))
        .env("HTTPS_PROXY", &proxy)
        .env("HTTP_PROXY", &proxy)
        .env("ALL_PROXY", &proxy)
        .env("NO_PROXY", "localhost,127.0.0.1")
        .spawn()?;
        Ok(())
    }

    // ---- The title bar ----

    /// Windows' own title bar (its minimize, maximize and close buttons and
    /// Snap layouts stay Windows'), coloured like Geçit's window: the frame
    /// colour behind the sidebar, and its text. Windows 11 draws the colours;
    /// Windows 10 keeps its own and only takes the dark mode.
    pub fn tint_title_bar(hwnd: *mut core::ffi::c_void, dark: bool) {
        use windows_sys::Win32::Graphics::Dwm::*;
        // COLORREF is 0x00BBGGRR.
        let (caption, text): (u32, u32) = if dark { (0x000E_0C0C, 0x00FA_FAFA) } else { (0x00FA_FAFA, 0x001B_1818) };
        let dark_mode: i32 = dark.into();
        let set = |attribute: DWMWINDOWATTRIBUTE, value: *const core::ffi::c_void| unsafe {
            DwmSetWindowAttribute(hwnd, attribute as u32, value, 4);
        };
        set(DWMWA_USE_IMMERSIVE_DARK_MODE, &dark_mode as *const i32 as _);
        set(DWMWA_CAPTION_COLOR, &caption as *const u32 as _);
        set(DWMWA_TEXT_COLOR, &text as *const u32 as _);
        set(DWMWA_BORDER_COLOR, &caption as *const u32 as _);
    }

    // ---- Start with Windows ----

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE: &str = "Gecit";

    pub fn autostart() -> bool {
        RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN).and_then(|k| k.get_value::<String, _>(VALUE)).is_ok()
    }

    pub fn set_autostart(on: bool) -> io::Result<()> {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN)?;
        if on {
            let exe = std::env::current_exe()?;
            key.set_value(VALUE, &format!("\"{}\" --minimized", exe.display()))
        } else {
            match key.delete_value(VALUE) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        }
    }
}

#[cfg(windows)]
pub use imp::*;

#[cfg(not(windows))]
mod imp {
    use std::io;
    #[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    pub struct ProxySetting {
        pub flags: u32,
        pub script: Option<String>,
    }
    #[derive(Clone, Debug)]
    pub struct Discord {
        pub name: &'static str,
        pub dir: std::path::PathBuf,
        pub exe: &'static str,
    }
    fn unsupported() -> io::Error {
        io::Error::new(io::ErrorKind::Unsupported, "Windows only")
    }
    pub fn use_script(_: &str) -> io::Result<Option<ProxySetting>> {
        Err(unsupported())
    }
    pub fn stop_using_script(_: Option<&ProxySetting>) -> io::Result<()> {
        Ok(())
    }
    pub fn discord_installs() -> Vec<Discord> {
        Vec::new()
    }
    pub fn drover_installed(_: &Discord) -> bool {
        false
    }
    pub fn restart_discord(_: &Discord, _: u16) -> io::Result<()> {
        Err(unsupported())
    }
    pub fn autostart() -> bool {
        false
    }
    pub fn tint_title_bar(_: *mut core::ffi::c_void, _: bool) {}
    pub fn set_autostart(_: bool) -> io::Result<()> {
        Err(unsupported())
    }
}

#[cfg(not(windows))]
pub use imp::*;
