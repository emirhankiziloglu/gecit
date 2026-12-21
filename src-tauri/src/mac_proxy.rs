//! macOS's proxy setting, the part that only works on text: reading what
//! `networksetup` prints, and which `networksetup` lines take a network
//! service over and give it back. Apart from `system.rs` so it's tested on
//! every platform.
//!
//! Two settings per service. Browsers follow the setup script (PAC). Discord's
//! updater on macOS doesn't: it reads the HTTPS proxy (or `HTTPS_PROXY`), and
//! without it goes out directly, is blocked, and Discord never gets past
//! "Checking for updates".

const TOOL: &str = "/usr/sbin/networksetup";
const LOCAL: &str = "127.0.0.1";

/// One network service's (Wi-Fi, Ethernet, a VPN…) proxy setting.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ServiceProxy {
    pub name: String,
    /// The setup script: on, and its address.
    pub on: bool,
    pub url: Option<String>,
    /// The HTTPS proxy. None: not known (saved by an older version, or the
    /// service has none); it's left alone then.
    pub secure: Option<SecureProxy>,
}

/// A service's "Secure Web Proxy (HTTPS)".
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SecureProxy {
    pub on: bool,
    pub server: Option<String>,
    pub port: u16,
    /// It has a user name and password, which can't be read to put back.
    pub password: bool,
}

pub fn is_ours(script: &str) -> bool {
    script.starts_with("http://127.0.0.1:") && script.contains("/gecit.pac")
}

fn field(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|l| l.trim().strip_prefix(name).map(|v| v.trim().to_string()))
}

/// `-getautoproxyurl`'s answer: on, and the address.
pub fn parse_script(text: &str) -> (bool, Option<String>) {
    let url = field(text, "URL:").filter(|u| !u.is_empty() && u != "(null)");
    (field(text, "Enabled:").is_some_and(|v| v.eq_ignore_ascii_case("yes")), url)
}

/// `-getsecurewebproxy`'s answer.
pub fn parse_secure(text: &str) -> Option<SecureProxy> {
    Some(SecureProxy {
        on: field(text, "Enabled:")?.eq_ignore_ascii_case("yes"),
        server: field(text, "Server:").filter(|s| !s.is_empty() && s != "(null)"),
        port: field(text, "Port:").and_then(|p| p.parse().ok()).unwrap_or(0),
        password: field(text, "Authenticated Proxy Enabled:").is_some_and(|v| v != "0" && !v.eq_ignore_ascii_case("no")),
    })
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

impl ServiceProxy {
    /// The setup script is on and TRustDPI's.
    pub fn script_ours(&self) -> bool {
        self.on && self.url.as_deref().is_some_and(is_ours)
    }

    /// The HTTPS proxy is on and TRustDPI's: this computer, at `port` or at
    /// the port of TRustDPI's script on the same service.
    pub fn secure_ours(&self, port: u16) -> bool {
        self.secure.as_ref().is_some_and(|s| s.on && self.points_here(s, port))
    }

    fn points_here(&self, s: &SecureProxy, port: u16) -> bool {
        let script_port = self.url.as_deref().filter(|u| is_ours(u)).and_then(|u| u.strip_prefix("http://127.0.0.1:")?.split('/').next()?.parse::<u16>().ok());
        s.server.as_deref() == Some(LOCAL) && (s.port == port || Some(s.port) == script_port)
    }

    pub fn any_ours(&self, port: u16) -> bool {
        self.script_ours() || self.secure_ours(port)
    }

    /// The lines that point this service at TRustDPI; none when it already is.
    /// An HTTPS proxy of the user's own (on, or with a password) stays.
    pub fn take(&self, script: &str, port: u16) -> Vec<String> {
        let name = quote(&self.name);
        let mut lines = Vec::new();
        if !(self.on && self.url.as_deref() == Some(script)) {
            lines.push(format!("{TOOL} -setautoproxyurl {name} {}", quote(script)));
            lines.push(format!("{TOOL} -setautoproxystate {name} on"));
        }
        if let Some(s) = &self.secure {
            let set = s.on && s.server.as_deref() == Some(LOCAL) && s.port == port;
            let users = s.password || (s.on && !self.points_here(s, port));
            if !set && !users {
                lines.push(format!("{TOOL} -setsecurewebproxy {name} {LOCAL} {port}"));
                lines.push(format!("{TOOL} -setsecurewebproxystate {name} on"));
            }
        }
        lines
    }

    /// The lines that put this service back to `saved`; what isn't
    /// TRustDPI's (changed or turned off meanwhile) is left alone.
    pub fn give_back(&self, saved: Option<&ServiceProxy>, port: u16) -> Vec<String> {
        let name = quote(&self.name);
        let mut lines = Vec::new();
        if self.script_ours() {
            match saved.and_then(|p| Some((p.url.as_deref().filter(|u| !is_ours(u))?, p.on))) {
                Some((url, on)) => {
                    lines.push(format!("{TOOL} -setautoproxyurl {name} {}", quote(url)));
                    lines.push(format!("{TOOL} -setautoproxystate {name} {}", if on { "on" } else { "off" }));
                }
                None => lines.push(format!("{TOOL} -setautoproxystate {name} off")),
            }
        }
        if self.secure_ours(port) {
            // It was off (one that was on is never taken over): the address
            // it had goes back, still off.
            if let Some((s, server)) = saved.and_then(|p| p.secure.as_ref()).and_then(|s| Some((s, s.server.as_deref()?))) {
                if !self.points_here(s, port) {
                    lines.push(format!("{TOOL} -setsecurewebproxy {name} {} {}", quote(server), s.port));
                }
            }
            lines.push(format!("{TOOL} -setsecurewebproxystate {name} off"));
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAC: &str = "http://127.0.0.1:10801/gecit.pac";

    fn wifi(on: bool, url: Option<&str>, secure: Option<(bool, &str, u16)>) -> ServiceProxy {
        ServiceProxy { name: "Wi-Fi".into(), on, url: url.map(Into::into), secure: secure.map(|(on, s, port)| SecureProxy { on, server: Some(s.to_string()).filter(|s| !s.is_empty()), port, password: false }) }
    }

    #[test]
    fn reads_networksetup() {
        assert_eq!(parse_script("URL: (null)\nEnabled: No\n"), (false, None));
        assert_eq!(parse_script(&format!("URL: {PAC}\nEnabled: Yes\n")), (true, Some(PAC.into())));
        assert_eq!(parse_secure("Enabled: No\nServer: \nPort: 0\nAuthenticated Proxy Enabled: 0\n"), Some(SecureProxy::default()));
        assert_eq!(parse_secure("Enabled: Yes\nServer: proxy.example\nPort: 8080\nAuthenticated Proxy Enabled: 1\n"), Some(SecureProxy { on: true, server: Some("proxy.example".into()), port: 8080, password: true }));
        assert_eq!(parse_secure("** Error: The parameters were not valid.\n"), None);
    }

    #[test]
    fn takes_both_and_gives_both_back() {
        let before = wifi(false, None, Some((false, "", 0)));
        assert_eq!(
            before.take(PAC, 10801),
            [
                format!("{TOOL} -setautoproxyurl 'Wi-Fi' '{PAC}'"),
                format!("{TOOL} -setautoproxystate 'Wi-Fi' on"),
                format!("{TOOL} -setsecurewebproxy 'Wi-Fi' 127.0.0.1 10801"),
                format!("{TOOL} -setsecurewebproxystate 'Wi-Fi' on"),
            ]
        );
        let ours = wifi(true, Some(PAC), Some((true, LOCAL, 10801)));
        assert!(ours.take(PAC, 10801).is_empty());
        assert_eq!(ours.give_back(Some(&before), 10801), [format!("{TOOL} -setautoproxystate 'Wi-Fi' off"), format!("{TOOL} -setsecurewebproxystate 'Wi-Fi' off")]);
    }

    #[test]
    fn a_script_set_by_an_older_version_gets_the_https_proxy_too() {
        let lines = wifi(true, Some(PAC), Some((false, "", 0))).take(PAC, 10801);
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("-setsecurewebproxy "));
    }

    #[test]
    fn a_new_port_moves_both() {
        let lines = wifi(true, Some(PAC), Some((true, LOCAL, 10801))).take("http://127.0.0.1:10900/gecit.pac", 10900);
        assert!(lines.iter().any(|l| l.ends_with("127.0.0.1 10900")), "{lines:?}");
    }

    #[test]
    fn the_users_own_https_proxy_stays() {
        let on = wifi(false, None, Some((true, "proxy.example", 8080)));
        assert!(!on.take(PAC, 10801).iter().any(|l| l.contains("secure")));
        // Another program on this computer, too.
        let other = wifi(false, None, Some((true, LOCAL, 1080)));
        assert!(!other.take(PAC, 10801).iter().any(|l| l.contains("secure")));
        assert!(other.give_back(None, 10801).is_empty());
        let mut password = wifi(false, None, Some((false, "proxy.example", 8080)));
        password.secure.as_mut().unwrap().password = true;
        assert!(!password.take(PAC, 10801).iter().any(|l| l.contains("secure")));
        // Not known: not touched.
        assert_eq!(wifi(false, None, None).take(PAC, 10801).len(), 2);
    }

    #[test]
    fn addresses_that_were_there_go_back() {
        let before = wifi(true, Some("http://corp/p.pac"), Some((false, "proxy.example", 8080)));
        let lines = wifi(true, Some(PAC), Some((true, LOCAL, 10801))).give_back(Some(&before), 10801);
        assert_eq!(
            lines,
            [
                format!("{TOOL} -setautoproxyurl 'Wi-Fi' 'http://corp/p.pac'"),
                format!("{TOOL} -setautoproxystate 'Wi-Fi' on"),
                format!("{TOOL} -setsecurewebproxy 'Wi-Fi' 'proxy.example' 8080"),
                format!("{TOOL} -setsecurewebproxystate 'Wi-Fi' off"),
            ]
        );
    }

    #[test]
    fn an_https_proxy_left_behind_is_ours_even_without_the_script() {
        // The user pointed the script elsewhere meanwhile: only the HTTPS proxy goes back.
        let now = wifi(true, Some("http://corp/p.pac"), Some((true, LOCAL, 10801)));
        assert!(now.any_ours(10801));
        assert_eq!(now.give_back(None, 10801), [format!("{TOOL} -setsecurewebproxystate 'Wi-Fi' off")]);
    }

    #[test]
    fn names_are_quoted() {
        let mut s = wifi(false, None, None);
        s.name = "Ali's iPhone".into();
        assert!(s.take(PAC, 10801)[0].contains(r"'Ali'\''s iPhone'"));
    }

    #[test]
    fn reads_settings_saved_by_an_older_version() {
        let s: ServiceProxy = serde_json::from_str(r#"{"name":"Wi-Fi","on":false,"url":null}"#).unwrap();
        assert_eq!(s.secure, None);
    }
}
