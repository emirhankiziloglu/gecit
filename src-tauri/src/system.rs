//! The operating system's side, all per user:
//!
//! - the proxy setting: the system's "automatic proxy configuration" pointed
//!   at TRustDPI's PAC file, so browsers and Discord send only the listed sites
//!   through TRustDPI (Windows: WinINet; macOS: networksetup);
//! - starting Discord with TRustDPI as its proxy;
//! - Cloudflare WARP, through its own warp-cli;
//! - starting TRustDPI at sign-in (Windows: the Run key; macOS: a LaunchAgent).

/// A program's output, or an error if it hasn't finished in `limit` (it's
/// ended then): warp-cli can hang when its service doesn't answer.
#[allow(dead_code)]
fn output_within(cmd: &mut std::process::Command, limit: std::time::Duration) -> std::io::Result<std::process::Output> {
    use std::process::Stdio;
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let deadline = std::time::Instant::now() + limit;
    loop {
        if child.try_wait()?.is_some() {
            return child.wait_with_output();
        }
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "no answer in time"));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Which network this PC is on, roughly: the local addresses the system
/// would send from to reach the internet (IPv4, and the IPv6 /64 prefix, as
/// the rest of an IPv6 address changes by itself every few hours). No
/// packet is sent: connecting a UDP socket only picks the route. None:
/// offline.
pub fn network_fingerprint() -> Option<String> {
    use std::net::{IpAddr, UdpSocket};
    let via = |bind: &str, to: &str| UdpSocket::bind(bind).and_then(|s| s.connect(to).and_then(|_| s.local_addr())).ok().map(|a| a.ip());
    let v4 = via("0.0.0.0:0", "1.1.1.1:53").filter(|ip| !ip.is_unspecified());
    let v6 = via("[::]:0", "[2606:4700:4700::1111]:53").and_then(|ip| match ip {
        IpAddr::V6(v6) if !v6.is_unspecified() => {
            let s = v6.segments();
            Some(format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3]))
        }
        _ => None,
    });
    // IPv4 decides when there is any (the test and most traffic use it); an
    // IPv6 route coming and going on the same IPv4 network isn't a new network.
    match (v4, v6) {
        (Some(v4), _) => Some(v4.to_string()),
        (None, Some(v6)) => Some(v6),
        (None, None) => None,
    }
}

/// How long warp-cli gets.
#[allow(dead_code)]
const WARP_LIMIT: std::time::Duration = std::time::Duration::from_secs(15);

/// Where a proxy address points, without the address: "on this computer
/// (port 1080)" or "on another computer".
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
fn place(address: &str) -> String {
    let rest = address.split("://").nth(1).unwrap_or(address);
    let host_port = rest.split('/').next().unwrap_or("");
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) && !p.is_empty() => (h, Some(p)),
        _ => (host_port, None),
    };
    let host = host.trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
    let local = host == "localhost" || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback());
    match (local, port) {
        (true, Some(p)) => format!("on this computer (port {p})"),
        (true, None) => "on this computer".into(),
        (false, _) => "on another computer".into(),
    }
}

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

    /// Windows' proxy setting for the LAN connection: its flags, setup
    /// script address, and manual proxy (address and the addresses that skip it).
    #[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    #[serde(default)]
    pub struct ProxySetting {
        pub flags: u32,
        pub script: Option<String>,
        pub server: Option<String>,
        pub bypass: Option<String>,
    }

    /// Local addresses never go through TRustDPI's manual proxy.
    const BYPASS: &str = "<local>;localhost;127.*;10.*;172.16.*;172.17.*;172.18.*;172.19.*;172.2*;172.30.*;172.31.*;192.168.*;169.254.*";

    unsafe fn read_str(p: windows_sys::core::PWSTR) -> Option<String> {
        if p.is_null() {
            return None;
        }
        let len = (0..).take_while(|&i| *p.add(i) != 0).count();
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
        windows_sys::Win32::Foundation::GlobalFree(p as _);
        Some(s).filter(|s| !s.is_empty())
    }

    pub fn proxy_setting() -> io::Result<ProxySetting> {
        unsafe {
            let mut options: [INTERNET_PER_CONN_OPTIONW; 4] = std::mem::zeroed();
            options[0].dwOption = INTERNET_PER_CONN_FLAGS;
            options[1].dwOption = INTERNET_PER_CONN_AUTOCONFIG_URL;
            options[2].dwOption = INTERNET_PER_CONN_PROXY_SERVER;
            options[3].dwOption = INTERNET_PER_CONN_PROXY_BYPASS;
            let mut list = INTERNET_PER_CONN_OPTION_LISTW {
                dwSize: std::mem::size_of::<INTERNET_PER_CONN_OPTION_LISTW>() as u32,
                pszConnection: std::ptr::null_mut(),
                dwOptionCount: 4,
                dwOptionError: 0,
                pOptions: options.as_mut_ptr(),
            };
            let mut size = list.dwSize;
            if InternetQueryOptionW(std::ptr::null(), INTERNET_OPTION_PER_CONNECTION_OPTION, &mut list as *mut _ as *mut _, &mut size) == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(ProxySetting { flags: options[0].Value.dwValue, script: read_str(options[1].Value.pszValue), server: read_str(options[2].Value.pszValue), bypass: read_str(options[3].Value.pszValue) })
        }
    }

    pub fn set_proxy_setting(setting: &ProxySetting) -> io::Result<()> {
        unsafe {
            let mut url = wide(setting.script.as_deref().unwrap_or(""));
            let mut server = wide(setting.server.as_deref().unwrap_or(""));
            let mut bypass = wide(setting.bypass.as_deref().unwrap_or(""));
            let mut options: [INTERNET_PER_CONN_OPTIONW; 4] = std::mem::zeroed();
            options[0].dwOption = INTERNET_PER_CONN_FLAGS;
            options[0].Value.dwValue = setting.flags;
            options[1].dwOption = INTERNET_PER_CONN_AUTOCONFIG_URL;
            options[1].Value.pszValue = url.as_mut_ptr();
            options[2].dwOption = INTERNET_PER_CONN_PROXY_SERVER;
            options[2].Value.pszValue = server.as_mut_ptr();
            options[3].dwOption = INTERNET_PER_CONN_PROXY_BYPASS;
            options[3].Value.pszValue = bypass.as_mut_ptr();
            let list = INTERNET_PER_CONN_OPTION_LISTW {
                dwSize: std::mem::size_of::<INTERNET_PER_CONN_OPTION_LISTW>() as u32,
                pszConnection: std::ptr::null_mut(),
                dwOptionCount: 4,
                dwOptionError: 0,
                pOptions: options.as_mut_ptr(),
            };
            if InternetSetOptionW(std::ptr::null(), INTERNET_OPTION_PER_CONNECTION_OPTION, &list as *const _ as *const _, list.dwSize) == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        // The same manual proxy in the registry values programs read
        // directly (reqwest, so Discord's updater), which the call above
        // doesn't always update.
        if let Ok((key, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings") {
            let _ = key.set_value("ProxyEnable", &u32::from(setting.flags & PROXY_TYPE_PROXY != 0 && setting.server.is_some()));
            for (name, value) in [("ProxyServer", &setting.server), ("ProxyOverride", &setting.bypass)] {
                let _ = match value {
                    Some(v) => key.set_value(name, v),
                    None => key.delete_value(name).or(Ok(())),
                };
            }
        }
        unsafe {
            InternetSetOptionW(std::ptr::null(), INTERNET_OPTION_SETTINGS_CHANGED, std::ptr::null(), 0);
            InternetSetOptionW(std::ptr::null(), INTERNET_OPTION_REFRESH, std::ptr::null(), 0);
        }
        Ok(())
    }

    /// Whether a setup script address is TRustDPI's.
    pub fn is_ours(script: &str) -> bool {
        script.starts_with("http://127.0.0.1:") && script.contains("/gecit.pac")
    }

    /// Point Windows at `script`, and its manual proxy at `server` (TRustDPI):
    /// browsers and most apps follow the script (only the listed sites go
    /// through TRustDPI), while programs that only read the manual proxy, such
    /// as Discord's updater, go through TRustDPI for everything but local
    /// addresses. Returns the setting it replaced, unless that was already
    /// TRustDPI's.
    pub fn use_script(script: &str, server: &str) -> io::Result<Option<ProxySetting>> {
        let before = proxy_setting()?;
        let ours = before.script.as_deref().is_some_and(is_ours) && before.flags & PROXY_TYPE_AUTO_PROXY_URL != 0;
        set_restore_at_sign_in(true);
        set_proxy_setting(&ProxySetting { flags: PROXY_TYPE_DIRECT | PROXY_TYPE_AUTO_PROXY_URL | PROXY_TYPE_PROXY, script: Some(script.to_string()), server: Some(server.to_string()), bypass: Some(BYPASS.to_string()) })?;
        Ok((!ours).then_some(before))
    }

    /// Undo [`use_script`]: back to `previous`, or to no setup script. Does
    /// nothing when the setting isn't TRustDPI's any more (changed meanwhile).
    pub fn stop_using_script(previous: Option<&ProxySetting>) -> io::Result<()> {
        let now = proxy_setting()?;
        if !now.script.as_deref().is_some_and(is_ours) {
            return Ok(());
        }
        let restore = match previous {
            Some(p) if !p.script.as_deref().is_some_and(is_ours) => p.clone(),
            _ => ProxySetting { flags: PROXY_TYPE_DIRECT, script: None, server: None, bypass: None },
        };
        set_proxy_setting(&restore)?;
        set_restore_at_sign_in(false);
        Ok(())
    }

    /// The setting as it is now, unless it's already TRustDPI's: what to put
    /// back later, saved before TRustDPI changes it.
    pub fn snapshot() -> io::Result<Option<ProxySetting>> {
        let now = proxy_setting()?;
        Ok((!now.script.as_deref().is_some_and(is_ours)).then_some(now))
    }

    /// Another proxy in Windows' setting (not TRustDPI's), described without
    /// its address; or the setting being managed by an organisation's policy.
    pub fn foreign_proxy(port: u16) -> Option<String> {
        use winreg::enums::HKEY_LOCAL_MACHINE;
        const MANUAL: u32 = 0x2;
        const SCRIPT: u32 = 0x4;
        let policy = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Policies\Microsoft\Internet Explorer\Control Panel")
            .is_ok_and(|k| k.get_value::<u32, _>("Proxy").is_ok_and(|v| v == 1) || k.get_value::<u32, _>("AutoConfig").is_ok_and(|v| v == 1))
            || RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\Policies\Microsoft\Windows\CurrentVersion\Internet Settings").is_ok_and(|k| k.get_value::<u32, _>("ProxySettingsPerUser").is_ok_and(|v| v == 0));
        let s = proxy_setting().ok()?;
        let ours_server = format!("127.0.0.1:{port}");
        let mut found = None;
        if s.flags & SCRIPT != 0 {
            if let Some(script) = s.script.as_deref().filter(|sc| !is_ours(sc)) {
                found = Some(format!("an auto-config script {}", super::place(script)));
            }
        }
        if found.is_none() && s.flags & MANUAL != 0 {
            if let Some(server) = s.server.as_deref() {
                let all_ours = server.split(';').filter(|p| !p.trim().is_empty()).all(|p| p.rsplit('=').next().unwrap_or("").trim() == ours_server);
                if !all_ours {
                    found = Some(format!("a manual proxy {}", super::place(server.split(';').next().unwrap_or(server).rsplit('=').next().unwrap_or(""))));
                }
            }
        }
        match (found, policy) {
            (Some(f), true) => Some(format!("{f}, set by your organisation's policy")),
            (Some(f), false) => Some(f),
            (None, true) => Some("the proxy setting is managed by your organisation's policy".into()),
            (None, false) => None,
        }
    }

    /// Whether the setting points at TRustDPI now.
    pub fn proxy_is_ours() -> bool {
        proxy_setting().is_ok_and(|s| s.script.as_deref().is_some_and(is_ours))
    }

    // ---- When TRustDPI doesn't close the usual way ----
    //
    // Windows' setting outlives TRustDPI. Should TRustDPI crash or be ended from
    // Task Manager, programs would be left asking a proxy that isn't there
    // (the manual one has no fallback): no internet. A small second TRustDPI
    // (`--guard`) waits for the first to end and puts the setting back if
    // that didn't happen; for a power cut, a RunOnce entry does it at the
    // next sign-in.

    const RUN_ONCE: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
    const RUN_ONCE_VALUE: &str = "GecitProxy";

    /// While the setting is TRustDPI's: put it back at the next sign-in, should
    /// Windows go down without TRustDPI closing.
    pub fn set_restore_at_sign_in(on: bool) {
        let Ok((key, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_ONCE) else { return };
        if on {
            if let Ok(exe) = std::env::current_exe() {
                let _ = key.set_value(RUN_ONCE_VALUE, &format!("\"{}\" --restore-proxy --at-sign-in", exe.display()));
            }
        } else {
            let _ = key.delete_value(RUN_ONCE_VALUE);
        }
    }

    /// Start the guard for this process.
    pub fn start_guard() {
        let Ok(exe) = std::env::current_exe() else { return };
        let _ = hidden(std::process::Command::new(exe).args(["--guard", &std::process::id().to_string()])).spawn();
    }

    /// Block until process `pid` has ended (at once if it isn't there).
    pub fn wait_for_exit(pid: u32) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE};
        unsafe {
            let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if !h.is_null() {
                WaitForSingleObject(h, INFINITE);
                CloseHandle(h);
            }
        }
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
        std::fs::read_dir(&d.dir).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("app-")).any(|e| e.path().join("drover.ini").is_file())
    }

    fn hidden(cmd: &mut std::process::Command) -> &mut std::process::Command {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW)
    }

    /// Close Discord (all its processes) and start it again with TRustDPI as its
    /// proxy: Chromium's `--proxy-server` for the app, and the proxy
    /// variables for its updater. `in_tray`: as Discord starts at sign-in,
    /// without its window.
    pub fn restart_discord(d: &Discord, port: u16, in_tray: bool) -> io::Result<()> {
        let _ = hidden(std::process::Command::new("taskkill").args(["/IM", d.exe, "/F", "/T"])).output();
        std::thread::sleep(std::time::Duration::from_millis(800));
        let proxy = format!("http://127.0.0.1:{port}");
        let args = if in_tray { format!("--proxy-server={proxy} --start-inactive") } else { format!("--proxy-server={proxy}") };
        // Closed now: it must come back, so a failed start is tried once more.
        let start = || {
            hidden(std::process::Command::new(d.dir.join("Update.exe")).args(["--processStart", d.exe, "--process-start-args", &args]))
                .env("HTTPS_PROXY", &proxy)
                .env("HTTP_PROXY", &proxy)
                .env("ALL_PROXY", &proxy)
                .env("NO_PROXY", "localhost,127.0.0.1")
                .spawn()
        };
        if start().is_ok() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
        start()?;
        Ok(())
    }

    /// When the oldest running process named `exe` started, if one runs.
    pub fn oldest_start(exe: &str) -> Option<std::time::SystemTime> {
        use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
        use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
        let mut oldest: Option<std::time::SystemTime> = None;
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE {
                return None;
            }
            let mut e: PROCESSENTRY32W = std::mem::zeroed();
            e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snap, &mut e) != 0;
            while ok {
                let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                if String::from_utf16_lossy(&e.szExeFile[..len]).eq_ignore_ascii_case(exe) {
                    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, e.th32ProcessID);
                    if !h.is_null() {
                        let (mut created, mut a, mut b, mut c): (FILETIME, FILETIME, FILETIME, FILETIME) = std::mem::zeroed();
                        if GetProcessTimes(h, &mut created, &mut a, &mut b, &mut c) != 0 {
                            // 100 ns ticks since 1601 → since 1970.
                            let ticks = (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
                            if let Some(since_epoch) = ticks.checked_sub(116_444_736_000_000_000) {
                                let at = std::time::UNIX_EPOCH + std::time::Duration::from_nanos(since_epoch * 100);
                                oldest = Some(oldest.map_or(at, |o: std::time::SystemTime| o.min(at)));
                            }
                        }
                        CloseHandle(h);
                    }
                }
                ok = Process32NextW(snap, &mut e) != 0;
            }
            CloseHandle(snap);
        }
        oldest
    }

    /// Whether a running `exe` was started with TRustDPI as its proxy (by
    /// "Restart with TRustDPI": `--proxy-server` on its command line). None:
    /// couldn't tell (then nothing is done about it).
    pub fn started_with_proxy(exe: &str) -> Option<bool> {
        // A failing query must fail (exit 1), not count nothing.
        let script = format!("try {{ $p = @(Get-CimInstance Win32_Process -Filter \"Name='{exe}'\" -ErrorAction Stop); if ($p.Count -eq 0) {{ exit 1 }}; @($p | Where-Object {{ $_.CommandLine -like '*--proxy-server=http://127.0.0.1:*' }}).Count }} catch {{ exit 1 }}");
        let out = super::output_within(hidden(std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script])), std::time::Duration::from_secs(10)).ok()?;
        if !out.status.success() {
            return None;
        }
        String::from_utf8_lossy(&out.stdout).trim().parse::<u32>().ok().map(|n| n > 0)
    }

    // ---- Cloudflare WARP ----

    /// What Cloudflare's WARP client (1.1.1.1) says about itself.
    #[derive(Clone, Debug, Default, serde::Serialize)]
    pub struct Warp {
        /// warp-cli is there.
        pub installed: bool,
        pub connected: bool,
        /// warp-cli's own words: "Connected", "Disconnected", "Connecting"…
        pub state: String,
        /// Why, when it says ("Manual Disconnection", a network problem…).
        pub reason: Option<String>,
    }

    fn warp_cli() -> Option<PathBuf> {
        let base = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
        Some(base.join("Cloudflare").join("Cloudflare WARP").join("warp-cli.exe")).filter(|p| p.is_file())
    }

    fn run_warp(args: &[&str]) -> io::Result<String> {
        let cli = warp_cli().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Cloudflare WARP isn't installed"))?;
        let out = super::output_within(hidden(std::process::Command::new(cli).args(args)), super::WARP_LIMIT)?;
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        if out.status.success() {
            Ok(text)
        } else {
            Err(io::Error::other(text.trim().to_string()))
        }
    }

    pub fn warp_status() -> Warp {
        if warp_cli().is_none() {
            return Warp::default();
        }
        match run_warp(&["status"]) {
            Ok(text) => {
                let field = |name: &str| text.lines().find_map(|l| l.trim().strip_prefix(name).map(|v| v.trim().to_string()));
                let state = field("Status update:").unwrap_or_else(|| text.trim().to_string());
                Warp { installed: true, connected: state.eq_ignore_ascii_case("connected"), reason: field("Reason:"), state }
            }
            Err(e) => Warp { installed: true, connected: false, state: e.to_string(), reason: None },
        }
    }

    /// Connect (true) or disconnect WARP: the whole PC's traffic through
    /// Cloudflare, encrypted, or not.
    pub fn set_warp(on: bool) -> io::Result<()> {
        run_warp(&[if on { "connect" } else { "disconnect" }]).map(|_| ())
    }

    // ---- The title bar ----

    /// Windows' own title bar (its minimize, maximize and close buttons and
    /// Snap layouts stay Windows'), coloured like TRustDPI's window: the frame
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

/// macOS: the same jobs with macOS's tools. The proxy setting is each network
/// service's "Automatic Proxy Configuration", and its HTTPS proxy for programs
/// that don't follow a script, such as Discord's updater (`networksetup`; see
/// `mac_proxy.rs`); changing it may need an administrator's password, which
/// macOS asks for itself.
#[cfg(target_os = "macos")]
mod imp {
    use crate::mac_proxy::{self, is_ours, ServiceProxy};
    use std::io;
    use std::path::PathBuf;
    use std::process::Command;

    /// The proxy setting before TRustDPI, per network service (Wi-Fi, Ethernet,
    /// a VPN…: each has its own). `flags`/`script` are the first service's,
    /// as older versions saved them.
    #[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    #[serde(default)]
    pub struct ProxySetting {
        pub flags: u32,
        pub script: Option<String>,
        pub server: Option<String>,
        pub bypass: Option<String>,
        pub services: Vec<ServiceProxy>,
    }

    fn output(cmd: &mut Command) -> io::Result<String> {
        let out = cmd.output()?;
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        if out.status.success() {
            Ok(text)
        } else {
            Err(io::Error::other(text.trim().to_string()))
        }
    }

    /// The enabled network services (Wi-Fi, Ethernet…).
    fn services() -> Vec<String> {
        output(Command::new("/usr/sbin/networksetup").arg("-listallnetworkservices"))
            .map(|t| t.lines().skip(1).filter(|l| !l.trim().is_empty() && !l.starts_with('*')).map(|l| l.trim().to_string()).collect())
            .unwrap_or_default()
    }

    fn service_proxy(service: &str) -> io::Result<ServiceProxy> {
        let get = |what: &str| output(Command::new("/usr/sbin/networksetup").args([what, service]));
        let (on, url) = mac_proxy::parse_script(&get("-getautoproxyurl")?);
        let secure = get("-getsecurewebproxy").ok().and_then(|t| mac_proxy::parse_secure(&t));
        Ok(ServiceProxy { name: service.to_string(), on, url, secure })
    }

    /// Every enabled service's proxy setting.
    fn proxy_setting() -> io::Result<ProxySetting> {
        let services = services().iter().map(|s| service_proxy(s)).collect::<io::Result<Vec<_>>>()?;
        let first = services.first().cloned().unwrap_or_default();
        Ok(ProxySetting { flags: first.on as u32, script: first.url, services, ..Default::default() })
    }

    fn our_port() -> u16 {
        crate::config::Config::load().port
    }

    /// Run `networksetup` lines; when macOS wants an administrator, through
    /// its own password prompt.
    fn networksetup(lines: &[String]) -> io::Result<()> {
        if lines.is_empty() {
            return Ok(());
        }
        let script = lines.join(" && ");
        match output(Command::new("/bin/sh").args(["-c", &script])) {
            Ok(_) => Ok(()),
            Err(_) => {
                let apple = format!("do shell script \"{}\" with administrator privileges", script.replace('\\', "\\\\").replace('"', "\\\""));
                output(Command::new("/usr/bin/osascript").args(["-e", &apple])).map(|_| ())
            }
        }
    }

    /// Point every service at `script`, and its HTTPS proxy at `server`
    /// (TRustDPI). Returns the setting it replaced, unless that was already
    /// TRustDPI's.
    pub fn use_script(script: &str, server: &str) -> io::Result<Option<ProxySetting>> {
        let port = server.rsplit(':').next().and_then(|p| p.parse().ok()).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no port"))?;
        let before = proxy_setting()?;
        set_restore_at_sign_in(true);
        networksetup(&before.services.iter().flat_map(|s| s.take(script, port)).collect::<Vec<_>>())?;
        Ok((!before.services.iter().any(|s| s.any_ours(port))).then_some(before))
    }

    /// Each service that still points at TRustDPI goes back to how it was (from
    /// `previous`, per service); one changed meanwhile is left alone.
    pub fn stop_using_script(previous: Option<&ProxySetting>) -> io::Result<()> {
        let port = our_port();
        let saved = |name: &str| {
            previous.and_then(|p| {
                p.services.iter().find(|x| x.name == name).cloned().or_else(|| {
                    // Saved by an older version: one setting for all.
                    p.services.is_empty().then(|| ServiceProxy { name: name.to_string(), on: p.flags == 1, url: p.script.clone(), secure: None })
                })
            })
        };
        let lines: Vec<String> = proxy_setting()?.services.iter().flat_map(|s| s.give_back(saved(&s.name).as_ref(), port)).collect();
        networksetup(&lines)
    }

    // ---- Discord ----

    #[derive(Clone, Debug)]
    pub struct Discord {
        pub name: &'static str,
        /// The app bundle (`/Applications/Discord.app`).
        pub dir: PathBuf,
        /// Its process name.
        pub exe: &'static str,
    }

    pub fn discord_installs() -> Vec<Discord> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        [("Discord", "Discord.app", "Discord"), ("Discord PTB", "Discord PTB.app", "Discord PTB"), ("Discord Canary", "Discord Canary.app", "Discord Canary")]
            .into_iter()
            .filter_map(|(name, bundle, exe)| {
                [Some(PathBuf::from("/Applications")), home.as_ref().map(|h| h.join("Applications"))].into_iter().flatten().map(|dir| dir.join(bundle)).find(|p| p.is_dir()).map(|dir| Discord { name, dir, exe })
            })
            .collect()
    }

    pub fn drover_installed(_: &Discord) -> bool {
        false
    }

    /// Quit Discord and open it again with TRustDPI as its proxy (`in_tray`:
    /// in the background, as at login): `--proxy-server` for the app, and the
    /// proxy variables for its updater, which reads neither that nor the PAC
    /// file.
    pub fn restart_discord(d: &Discord, port: u16, in_tray: bool) -> io::Result<()> {
        let running = || Command::new("/usr/bin/pgrep").args(["-x", d.exe]).output().is_ok_and(|o| o.status.success());
        let quit = |signal: &str| {
            let _ = Command::new("/usr/bin/pkill").args([signal, "-x", d.exe]).output();
            for _ in 0..25 {
                if !running() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        };
        // Still there, `open` would only bring it forward, as it is.
        if running() {
            quit("-TERM");
            if running() {
                quit("-KILL");
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        let proxy = format!("http://127.0.0.1:{port}");
        let open = |env: bool| {
            let mut open = Command::new("/usr/bin/open");
            if in_tray {
                open.arg("-g");
            }
            if env {
                for var in ["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY"] {
                    open.args(["--env", &format!("{var}={proxy}")]);
                }
                open.args(["--env", "NO_PROXY=localhost,127.0.0.1"]);
            }
            output(open.arg("-a").arg(&d.dir).args(["--args", &format!("--proxy-server={proxy}")]))
        };
        // An older macOS's `open` may not know --env; Discord must come back.
        open(true).or_else(|e| {
            log::warn!("{}: couldn't open with the proxy variables ({e}); without them", d.name);
            open(false)
        })?;
        Ok(())
    }

    // Not looked into on macOS yet: a Discord opened before TRustDPI is left
    // to "Restart with TRustDPI" by hand there.
    pub fn oldest_start(_: &str) -> Option<std::time::SystemTime> {
        None
    }
    pub fn started_with_proxy(_: &str) -> Option<bool> {
        None
    }

    // ---- Cloudflare WARP ----

    #[derive(Clone, Debug, Default, serde::Serialize)]
    pub struct Warp {
        pub installed: bool,
        pub connected: bool,
        pub state: String,
        pub reason: Option<String>,
    }

    fn warp_cli() -> Option<PathBuf> {
        ["/usr/local/bin/warp-cli", "/opt/homebrew/bin/warp-cli", "/Applications/Cloudflare WARP.app/Contents/Resources/warp-cli"].into_iter().map(PathBuf::from).find(|p| p.is_file())
    }

    fn warp_output(cmd: &mut Command) -> io::Result<String> {
        let out = super::output_within(cmd, super::WARP_LIMIT)?;
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        if out.status.success() {
            Ok(text)
        } else {
            Err(io::Error::other(text.trim().to_string()))
        }
    }

    pub fn warp_status() -> Warp {
        let Some(cli) = warp_cli() else { return Warp::default() };
        match warp_output(Command::new(cli).arg("status")) {
            Ok(text) => {
                let field = |name: &str| text.lines().find_map(|l| l.trim().strip_prefix(name).map(|v| v.trim().to_string()));
                let state = field("Status update:").unwrap_or_else(|| text.trim().to_string());
                Warp { installed: true, connected: state.eq_ignore_ascii_case("connected"), reason: field("Reason:"), state }
            }
            Err(e) => Warp { installed: true, connected: false, state: e.to_string(), reason: None },
        }
    }

    pub fn set_warp(on: bool) -> io::Result<()> {
        let cli = warp_cli().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Cloudflare WARP isn't installed"))?;
        warp_output(Command::new(cli).arg(if on { "connect" } else { "disconnect" })).map(|_| ())
    }

    pub fn snapshot() -> io::Result<Option<ProxySetting>> {
        let now = proxy_setting()?;
        let port = our_port();
        Ok((!now.services.iter().any(|s| s.any_ours(port))).then_some(now))
    }

    /// Another automatic proxy configuration (not TRustDPI's) on an enabled
    /// network service, described without its address.
    pub fn foreign_proxy(_port: u16) -> Option<String> {
        let s = proxy_setting().ok()?;
        s.services.iter().find(|sv| sv.on && sv.url.as_deref().is_some_and(|u| !is_ours(u))).map(|sv| format!("an auto-config script {} on {}", super::place(sv.url.as_deref().unwrap_or("")), sv.name))
    }

    pub fn proxy_is_ours() -> bool {
        let port = our_port();
        proxy_setting().is_ok_and(|s| s.services.iter().any(|s| s.any_ours(port)))
    }

    // ---- When TRustDPI doesn't close the usual way ----
    //
    // As on Windows: the HTTPS proxy has no fallback, so left pointing at a
    // TRustDPI that's gone it means no internet. The guard puts it back after
    // a crash; for a power cut, a LaunchAgent does at the next login.

    /// The LaunchAgent stays once written (it does nothing while the setting
    /// isn't TRustDPI's): macOS announces every one that's added.
    pub fn set_restore_at_sign_in(on: bool) {
        if on {
            if let Err(e) = write_agent("dev.gecit.restore", &["--restore-proxy", "--at-sign-in"]) {
                log::warn!("couldn't set the proxy setting to be put back at login: {e}");
            }
        }
    }

    /// Start the guard: it holds the other end of a pipe that closes when
    /// this process ends, however it does. In a process group of its own,
    /// as launchd ends the rest of a login item's group with it.
    pub fn start_guard() {
        use std::os::unix::process::CommandExt;
        use std::process::Stdio;
        let Ok(exe) = std::env::current_exe() else { return };
        match Command::new(exe).args(["--guard", &std::process::id().to_string()]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn() {
            // Never closed by hand: open for as long as this process lives.
            Ok(mut child) => std::mem::forget(child.stdin.take()),
            Err(e) => log::warn!("couldn't start the guard: {e}"),
        }
    }

    /// Block until the process that started this guard has ended.
    pub fn wait_for_exit(_: u32) {
        let _ = io::copy(&mut io::stdin(), &mut io::sink());
    }

    pub fn tint_title_bar(_: *mut core::ffi::c_void, _: bool) {}

    // ---- Start at login (a LaunchAgent) ----

    fn agent(label: &str) -> Option<PathBuf> {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(format!("Library/LaunchAgents/{label}.plist")))
    }

    /// Run this program with `args` at login; not written again when it's
    /// there already.
    fn write_agent(label: &str, args: &[&str]) -> io::Result<()> {
        let path = agent(label).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home folder"))?;
        let exe = std::env::current_exe()?.display().to_string();
        let escape = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let program: String = [exe.as_str()].iter().chain(args).map(|a| format!("<string>{}</string>", escape(a))).collect();
        let plist = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
             <plist version=\"1.0\"><dict>\n\
             <key>Label</key><string>{label}</string>\n\
             <key>ProgramArguments</key><array>{program}</array>\n\
             <key>RunAtLoad</key><true/>\n\
             </dict></plist>\n"
        );
        if std::fs::read_to_string(&path).is_ok_and(|now| now == plist) {
            return Ok(());
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, plist)
    }

    const AUTOSTART: &str = "dev.gecit.app";

    pub fn autostart() -> bool {
        agent(AUTOSTART).is_some_and(|p| p.is_file())
    }

    pub fn set_autostart(on: bool) -> io::Result<()> {
        if on {
            return write_agent(AUTOSTART, &["--minimized"]);
        }
        let path = agent(AUTOSTART).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home folder"))?;
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// These change the Mac they run on; CI runs them (`--ignored`).
    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        #[ignore]
        fn mac_proxy_setting_there_and_back() {
            let port = our_port();
            let before = proxy_setting().unwrap();
            assert!(!before.services.is_empty());
            let saved = use_script(&format!("http://127.0.0.1:{port}/gecit.pac"), &format!("127.0.0.1:{port}")).unwrap();
            let during = proxy_setting().unwrap();
            let undone = stop_using_script(saved.as_ref());
            assert!(during.services.iter().all(|s| s.script_ours() && s.secure_ours(port)), "{during:?}");
            undone.unwrap();
            assert!(!proxy_is_ours());
            for (a, b) in before.services.iter().zip(proxy_setting().unwrap().services) {
                assert_eq!((a.on, a.secure.as_ref().map(|s| s.on)), (b.on, b.secure.as_ref().map(|s| s.on)), "{}", a.name);
            }
        }

        /// A stand-in Discord.app that writes down what it was opened with.
        #[test]
        #[ignore]
        fn mac_discord_gets_the_proxy() {
            use std::os::unix::fs::PermissionsExt;
            let root = std::env::temp_dir().join(format!("gecit-test-{}", std::process::id()));
            let dir = root.join("GecitFakeDiscord.app");
            let (exe, out) = (dir.join("Contents/MacOS/GecitFakeDiscord"), root.join("out"));
            std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
            std::fs::write(dir.join("Contents/Info.plist"), "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict><key>CFBundleExecutable</key><string>GecitFakeDiscord</string><key>CFBundleIdentifier</key><string>dev.gecit.fakediscord</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>").unwrap();
            std::fs::write(&exe, format!("#!/bin/sh\necho \"$HTTPS_PROXY $1\" > '{}'\n", out.display())).unwrap();
            std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
            let opened = restart_discord(&Discord { name: "Discord", dir, exe: "GecitFakeDiscord" }, 10801, false);
            let mut got = String::new();
            for _ in 0..50 {
                got = std::fs::read_to_string(&out).unwrap_or_default();
                if got.ends_with('\n') {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            let _ = std::fs::remove_dir_all(&root);
            opened.unwrap();
            assert_eq!(got.trim(), "http://127.0.0.1:10801 --proxy-server=http://127.0.0.1:10801");
        }
    }
}

#[cfg(target_os = "macos")]
pub use imp::*;

#[cfg(not(any(windows, target_os = "macos")))]
mod imp {
    use std::io;
    #[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    #[serde(default)]
    pub struct ProxySetting {
        pub flags: u32,
        pub script: Option<String>,
        pub server: Option<String>,
        pub bypass: Option<String>,
    }
    #[derive(Clone, Debug)]
    pub struct Discord {
        pub name: &'static str,
        pub dir: std::path::PathBuf,
        pub exe: &'static str,
    }
    fn unsupported() -> io::Error {
        io::Error::new(io::ErrorKind::Unsupported, "not supported on this system")
    }
    pub fn use_script(_: &str, _: &str) -> io::Result<Option<ProxySetting>> {
        Err(unsupported())
    }
    pub fn stop_using_script(_: Option<&ProxySetting>) -> io::Result<()> {
        Ok(())
    }
    pub fn snapshot() -> io::Result<Option<ProxySetting>> {
        Ok(None)
    }
    pub fn foreign_proxy(_: u16) -> Option<String> {
        None
    }

    pub fn proxy_is_ours() -> bool {
        false
    }
    pub fn set_restore_at_sign_in(_: bool) {}
    pub fn start_guard() {}
    pub fn wait_for_exit(_: u32) {}
    pub fn discord_installs() -> Vec<Discord> {
        Vec::new()
    }
    pub fn drover_installed(_: &Discord) -> bool {
        false
    }
    pub fn restart_discord(_: &Discord, _: u16, _: bool) -> io::Result<()> {
        Err(unsupported())
    }
    pub fn oldest_start(_: &str) -> Option<std::time::SystemTime> {
        None
    }
    pub fn started_with_proxy(_: &str) -> Option<bool> {
        None
    }
    pub fn autostart() -> bool {
        false
    }
    pub fn tint_title_bar(_: *mut core::ffi::c_void, _: bool) {}
    #[derive(Clone, Debug, Default, serde::Serialize)]
    pub struct Warp {
        pub installed: bool,
        pub connected: bool,
        pub state: String,
        pub reason: Option<String>,
    }
    pub fn warp_status() -> Warp {
        Warp::default()
    }
    pub fn set_warp(_: bool) -> io::Result<()> {
        Err(unsupported())
    }
    pub fn set_autostart(_: bool) -> io::Result<()> {
        Err(unsupported())
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub use imp::*;

#[cfg(test)]
mod tests {
    #[test]
    fn proxy_places_hide_addresses() {
        assert_eq!(super::place("127.0.0.1:1080"), "on this computer (port 1080)");
        assert_eq!(super::place("http://localhost:8080/proxy.pac"), "on this computer (port 8080)");
        assert_eq!(super::place("http://[::1]:3128/"), "on this computer (port 3128)");
        assert_eq!(super::place("http://proxy.corp.example:8080/wpad.dat"), "on another computer");
        assert_eq!(super::place("10.1.2.3:3128"), "on another computer");
    }
}
