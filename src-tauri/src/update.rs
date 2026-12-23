//! Updates from the project's GitHub releases, installed from inside TRustDPI.
//!
//! The latest release is read from GitHub's API. When it's newer, the file
//! for this copy is downloaded: the setup for an installed TRustDPI, the
//! portable exe for a portable one, the disk image on a Mac. It must match
//! the SHA-256 published next to it, or it isn't used. Then:
//!
//! - setup: TRustDPI closes (the proxy setting goes back), the setup runs
//!   silently and starts the new TRustDPI;
//! - portable: the exe is swapped (a running exe can be renamed, not
//!   overwritten) and the new one started;
//! - Mac: the app in the disk image replaces this one, and it's opened again.
//!
//! Downloads are made by TRustDPI itself, not a browser, so macOS doesn't mark
//! them as "from the internet" and opens the new version without asking.

use serde::Serialize;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

const REPO: &str = "emirhankiziloglu/trustdpi";

/// What the window shows.
#[derive(Clone, Serialize)]
pub struct UpdateView {
    /// "idle", "checking", "downloading", "installing" or "error".
    pub status: &'static str,
    /// A newer version, when there is one.
    pub latest: Option<String>,
    /// Its release page.
    pub page: Option<String>,
    /// Share downloaded (0 to 1), while downloading.
    pub progress: Option<f64>,
    pub error: Option<String>,
    /// When it was last checked (ms since the Unix epoch).
    pub checked_at: Option<u64>,
    /// Whether this copy can replace itself (not one run from a build folder).
    pub can_install: bool,
    /// How a download is checked: "signed" (the release's manifest, signed
    /// with the publisher's key) or "checksum" (SHA-256 alone: no key yet).
    pub verification: &'static str,
}

struct Found {
    version: String,
    page: String,
    /// This copy's file in the release: its name and address.
    file: Option<(String, String)>,
    /// The address of that file's `.sha256`.
    checksum: Option<String>,
    /// The addresses of the signed manifest and its signature.
    manifest: Option<(String, String)>,
}

struct Updater {
    view: UpdateView,
    found: Option<Found>,
}

fn updater() -> &'static Mutex<Updater> {
    static U: OnceLock<Mutex<Updater>> = OnceLock::new();
    U.get_or_init(|| {
        Mutex::new(Updater {
            view: UpdateView {
                status: "idle",
                latest: None,
                page: None,
                progress: None,
                error: None,
                checked_at: None,
                can_install: kind().is_some(),
                verification: if RELEASE_KEYS.is_empty() { "checksum" } else { "signed" },
            },
            found: None,
        })
    })
}

pub fn view() -> UpdateView {
    updater().lock().unwrap_or_else(|e| e.into_inner()).view.clone()
}

fn set(f: impl FnOnce(&mut UpdateView)) {
    f(&mut updater().lock().unwrap_or_else(|e| e.into_inner()).view);
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// A test's variable: makes this copy act as an older version.
const AS_VERSION: &str = "GECIT_UPDATE_AS_VERSION";

/// This copy's version. `GECIT_UPDATE_AS_VERSION` makes it act older, to
/// test updating.
pub fn current() -> String {
    std::env::var(AS_VERSION).unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string())
}

fn parse(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.trim().trim_start_matches('v');
    let v = v.split(['-', '+']).next()?;
    let mut parts = v.split('.').map(|p| p.parse::<u64>().ok());
    Some((parts.next()??, parts.next().flatten().unwrap_or(0), parts.next().flatten().unwrap_or(0)))
}

/// Whether `candidate` is a newer version than `than`.
pub fn newer(candidate: &str, than: &str) -> bool {
    matches!((parse(candidate), parse(than)), (Some(a), Some(b)) if a > b)
}

/// How this copy was installed.
#[derive(Clone, Debug, PartialEq)]
enum Kind {
    /// By the setup (an uninstaller next to the exe).
    Setup(PathBuf),
    /// A single exe.
    Portable(PathBuf),
    /// A Mac app bundle.
    MacApp(PathBuf),
}

fn kind() -> Option<Kind> {
    let exe = std::env::current_exe().ok()?;
    if cfg!(windows) {
        let dir = exe.parent()?;
        // One run from a build folder isn't replaced.
        if exe.components().any(|c| c.as_os_str() == "target") {
            return None;
        }
        return Some(if dir.join("uninstall.exe").exists() { Kind::Setup(exe) } else { Kind::Portable(exe) });
    }
    if cfg!(target_os = "macos") {
        return exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(|p| Kind::MacApp(p.to_path_buf()));
    }
    None
}

/// The release file a `kind` copy updates from.
fn file_name(kind: &Kind, version: &str) -> String {
    match kind {
        Kind::Setup(_) => format!("TRustDPI-Setup-{version}.exe"),
        Kind::Portable(_) => format!("TRustDPI-{version}-portable.exe"),
        Kind::MacApp(_) => format!("TRustDPI-{version}-macOS.dmg"),
    }
}

/// The same file's name in releases up to 0.11.2. Copies that old look for
/// nothing else, so release.yml still publishes these names too.
fn old_file_name(kind: &Kind, version: &str) -> String {
    match kind {
        Kind::Setup(_) => format!("Gecit-Setup-{version}.exe"),
        Kind::Portable(_) => format!("gecit-{version}-portable.exe"),
        Kind::MacApp(_) => format!("Gecit-{version}-macOS.dmg"),
    }
}

/// This copy's file among a release's: its name and address. The old name
/// is used when the release has only that.
fn pick_file(kind: &Kind, version: &str, url_of: impl Fn(&str) -> Option<String>) -> Option<(String, String)> {
    [file_name(kind, version), old_file_name(kind, version)].into_iter().find_map(|name| url_of(&name).map(|url| (name, url)))
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(concat!("Gecit/", env!("CARGO_PKG_VERSION"), " (+https://github.com/emirhankiziloglu/trustdpi)"))
        .connect_timeout(Duration::from_secs(15))
        // Any read (headers, checksum, a chunk) stalled this long fails.
        .read_timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())
}

fn block_on<T>(f: impl std::future::Future<Output = T>) -> Result<T, String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    Ok(rt.block_on(f))
}

/// Ask GitHub for the latest release; `Ok(true)` when it's newer.
pub fn check() -> Result<bool, String> {
    set(|v| {
        v.status = "checking";
        v.error = None;
    });
    let result = block_on(latest()).and_then(|r| r);
    let mut u = updater().lock().unwrap_or_else(|e| e.into_inner());
    u.view.checked_at = Some(now_ms());
    match result {
        Ok(found) => {
            u.view.status = "idle";
            u.view.latest = found.as_ref().map(|f| f.version.clone());
            u.view.page = found.as_ref().map(|f| f.page.clone());
            let newer = found.is_some();
            if let Some(f) = &found {
                log::info!("update: TRustDPI {} is out (this is {})", f.version, current());
            }
            u.found = found;
            Ok(newer)
        }
        Err(e) => {
            log::warn!("update check: {e}");
            u.view.status = "error";
            u.view.error = Some(e.clone());
            Err(e)
        }
    }
}

async fn latest() -> Result<Option<Found>, String> {
    let mut request = client()?.get(format!("https://api.github.com/repos/{REPO}/releases/latest")).header("accept", "application/vnd.github+json");
    // CI's shared machines run out of GitHub's anonymous allowance; there
    // a token is set. (Never set for people using TRustDPI.)
    if let Some(token) = std::env::var("GITHUB_TOKEN").ok().filter(|t| !t.is_empty()) {
        request = request.bearer_auth(token);
    }
    let release: serde_json::Value = request.send().await.map_err(|e| format!("GitHub: {e}"))?.error_for_status().map_err(|e| format!("GitHub: {e}"))?.json().await.map_err(|e| format!("GitHub: {e}"))?;
    let version = release["tag_name"].as_str().ok_or("GitHub: no version in the release")?.trim_start_matches('v').to_string();
    if !newer(&version, &current()) {
        return Ok(None);
    }
    let assets = release["assets"].as_array().cloned().unwrap_or_default();
    let url_of = |name: &str| assets.iter().find(|a| a["name"].as_str() == Some(name)).and_then(|a| a["browser_download_url"].as_str()).map(str::to_string);
    let file = kind().and_then(|k| pick_file(&k, &version, url_of));
    let checksum = file.as_ref().and_then(|(name, _)| url_of(&format!("{name}.sha256")));
    let manifest = url_of(MANIFEST).zip(url_of(&format!("{MANIFEST}.minisig")));
    let page = release["html_url"].as_str().map_or_else(|| format!("https://github.com/{REPO}/releases/latest"), str::to_string);
    Ok(Some(Found { version, page, file, checksum, manifest }))
}

/// An update being installed (until TRustDPI closes for it, or it fails).
static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The new version couldn't be started: shown, and Update can be tried again.
pub fn relaunch_failed(e: &str) {
    log::warn!("update: couldn't start the new version: {e}");
    set(|v| {
        v.status = "error";
        v.progress = None;
        v.error = Some(format!("couldn't start the new version: {e}"));
    });
    BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
}

/// Download the newer version, check it, and put it in place. On success
/// TRustDPI must close (`relaunch` runs the new one once it has).
pub fn install() -> Result<Installed, String> {
    // One at a time: a second click mustn't write the same files.
    if BUSY.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return Err("an update is already being installed".into());
    }
    let r = install_inner();
    if r.is_err() {
        BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
    }
    if let Err(e) = &r {
        log::warn!("update: {e}");
        set(|v| {
            v.status = "error";
            v.progress = None;
            v.error = Some(e.clone());
        });
    }
    r
}

/// What `install` left to do once TRustDPI has closed.
pub struct Installed(Kind, Option<PathBuf>);

fn install_inner() -> Result<Installed, String> {
    if updater().lock().unwrap_or_else(|e| e.into_inner()).found.is_none() {
        check()?;
    }
    let (version, file, checksum, manifest) = {
        let u = updater().lock().unwrap_or_else(|e| e.into_inner());
        let f = u.found.as_ref().ok_or("TRustDPI is up to date")?;
        (f.version.clone(), f.file.clone(), f.checksum.clone(), f.manifest.clone())
    };
    let kind = kind().ok_or("this copy of TRustDPI can't update itself; download the new version from GitHub")?;
    let (name, url) = file.ok_or_else(|| format!("the {version} release has no {}", file_name(&kind, &version)))?;
    // What the file must be: from the signed manifest once a key is set
    // (and then nothing else will do), else from its .sha256.
    let expected = if RELEASE_KEYS.is_empty() {
        let url = checksum.ok_or_else(|| format!("the {version} release has no checksum for {name}"))?;
        let text = block_on(fetch_text(&url)).and_then(|r| r)?;
        let sha = text.split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
        if !is_sha256(&sha) {
            return Err("the release's checksum file is unreadable".into());
        }
        Expected { sha256: sha, size: None }
    } else {
        let (manifest_url, signature_url) = manifest.ok_or_else(|| format!("the {version} release isn't signed; not installing it"))?;
        let text = block_on(fetch_text(&manifest_url)).and_then(|r| r)?;
        let signature = block_on(fetch_text(&signature_url)).and_then(|r| r)?;
        let (sha256, size) = verify_manifest(&text, &signature, RELEASE_KEYS, &version, &name)?;
        log::info!("update: the {version} manifest's signature is good");
        Expected { sha256, size: Some(size) }
    };

    set(|v| {
        v.status = "downloading";
        v.progress = Some(0.0);
        v.error = None;
    });
    let dir = download_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(&name);
    block_on(download(&url, &expected, &path)).and_then(|r| r)?;
    log::info!("update: {name} downloaded and checked");

    set(|v| {
        v.status = "installing";
        v.progress = None;
    });
    match &kind {
        Kind::Setup(_) => Ok(Installed(kind, Some(path))),
        Kind::Portable(exe) => {
            swap_exe(exe, &path)?;
            Ok(Installed(kind, None))
        }
        Kind::MacApp(app) => {
            replace_app(app, &path)?;
            Ok(Installed(kind, None))
        }
    }
}

fn download_dir() -> PathBuf {
    std::env::temp_dir().join("gecit-update")
}

/// Leftovers of the last update: the downloads, and a portable exe's old copy.
pub fn clean_up() {
    let _ = std::fs::remove_dir_all(download_dir());
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(old_exe(&exe));
        let _ = std::fs::remove_file(exe.with_extension("new.exe"));
    }
}

fn old_exe(exe: &Path) -> PathBuf {
    exe.with_extension("old.exe")
}

/// What a download must hash to (and weigh, when the manifest says).
struct Expected {
    sha256: String,
    size: Option<u64>,
}

async fn fetch_text(url: &str) -> Result<String, String> {
    client()?.get(url).send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?.text().await.map_err(|e| e.to_string())
}

fn is_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

async fn download(url: &str, expected: &Expected, path: &Path) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let client = client()?;
    let mut response = client.get(url).send().await.and_then(|r| r.error_for_status()).map_err(|e| format!("download: {e}"))?;
    let total = response.content_length();
    let mut file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut got = 0u64;
    loop {
        let chunk = tokio::time::timeout(Duration::from_secs(30), response.chunk()).await.map_err(|_| "download stalled".to_string())?.map_err(|e| format!("download: {e}"))?;
        let Some(chunk) = chunk else { break };
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        hasher.update(&chunk);
        got += chunk.len() as u64;
        // Bigger than the manifest says: stop now.
        if expected.size.is_some_and(|s| got > s) {
            drop(file);
            let _ = std::fs::remove_file(path);
            return Err("the download is bigger than the signed manifest says; nothing was changed".into());
        }
        if let Some(total) = total.filter(|t| *t > 0) {
            set(|v| v.progress = Some((got as f64 / total as f64).min(1.0)));
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    let actual = format!("{:x}", hasher.finalize());
    if actual != expected.sha256 || expected.size.is_some_and(|s| s != got) {
        let _ = std::fs::remove_file(path);
        return Err(format!("the download doesn't match {} ({actual} ≠ {}); nothing was changed", if expected.size.is_some() { "the signed manifest" } else { "its checksum" }, expected.sha256));
    }
    Ok(())
}

// ---- Signed releases ----
//
// A .sha256 next to the file only proves the download wasn't damaged: whoever
// can change the release can change both. Each release also carries
// `manifest.json` (version, and each file's name, size and SHA-256), signed in
// CI with the publisher's minisign (Ed25519) key; the public key is built in
// here. Once a key is set, an update is installed only if the signature is
// good, the manifest is for the version offered (newer than this one, so no
// downgrade) and the file matches it. Two keys may be listed while one
// replaces the other.

/// The manifest's file name in a release.
const MANIFEST: &str = "manifest.json";

/// The publisher's public keys (minisign, base64 as in its .pub file's second
/// line). Empty until the owner makes the key: see docs/next-release-checklist.md.
const RELEASE_KEYS: &[&str] = &[];

#[derive(serde::Deserialize)]
struct Manifest {
    version: String,
    assets: Vec<ManifestAsset>,
}

#[derive(serde::Deserialize)]
struct ManifestAsset {
    name: String,
    size: u64,
    sha256: String,
}

/// The manifest's word on `name` in release `version`: its SHA-256 and
/// size, if the signature is one of `keys`' and everything fits.
fn verify_manifest(text: &str, signature: &str, keys: &[&str], version: &str, name: &str) -> Result<(String, u64), String> {
    let signature = minisign_verify::Signature::decode(signature).map_err(|_| "the release's signature is unreadable; not installing it".to_string())?;
    let signed = keys.iter().filter_map(|k| minisign_verify::PublicKey::from_base64(k).ok()).any(|k| k.verify(text.as_bytes(), &signature, false).is_ok());
    if !signed {
        return Err("the release's signature doesn't match TRustDPI's key; not installing it".into());
    }
    let manifest: Manifest = serde_json::from_str(text).map_err(|e| format!("the signed manifest is unreadable ({e})"))?;
    if manifest.version.trim_start_matches('v') != version.trim_start_matches('v') {
        return Err(format!("the signed manifest is for {}, not {version}; not installing it", manifest.version));
    }
    let asset = manifest.assets.iter().find(|a| a.name == name).ok_or_else(|| format!("the signed manifest doesn't list {name}"))?;
    let sha256 = asset.sha256.to_ascii_lowercase();
    if !is_sha256(&sha256) || asset.size == 0 {
        return Err(format!("the signed manifest's entry for {name} is malformed"));
    }
    Ok((sha256, asset.size))
}

/// A portable exe: the new one is written whole next to it first, then the
/// running one moves aside and the new one takes its name (two renames, so a
/// power cut never leaves a half-written exe under that name).
fn swap_exe(exe: &Path, new: &Path) -> Result<(), String> {
    let old = old_exe(exe);
    let staged = exe.with_extension("new.exe");
    // (Flushing needs the file opened for writing on Windows.)
    std::fs::copy(new, &staged).and_then(|_| std::fs::OpenOptions::new().write(true).open(&staged)?.sync_all()).map_err(|e| {
        let _ = std::fs::remove_file(&staged);
        format!("couldn't write next to {}: {e}", exe.display())
    })?;
    let _ = std::fs::remove_file(&old);
    if let Err(e) = std::fs::rename(exe, &old) {
        let _ = std::fs::remove_file(&staged);
        return Err(format!("couldn't move {}: {e}", exe.display()));
    }
    if let Err(e) = std::fs::rename(&staged, exe) {
        let _ = std::fs::rename(&old, exe);
        let _ = std::fs::remove_file(&staged);
        return Err(format!("couldn't put the new version in place: {e}"));
    }
    Ok(())
}

/// A Mac app: the disk image's app is copied next to this one, then takes
/// its place. (A running app's files can be replaced; it keeps the old ones
/// open until it quits.)
fn replace_app(app: &Path, dmg: &Path) -> Result<(), String> {
    use std::process::Command;
    let mount = download_dir().join("mnt");
    let _ = std::fs::create_dir_all(&mount);
    let attached = Command::new("/usr/bin/hdiutil").args(["attach", "-quiet", "-nobrowse", "-readonly", "-mountpoint"]).arg(&mount).arg(dmg).status().map_err(|e| e.to_string())?;
    if !attached.success() {
        return Err("couldn't open the disk image".into());
    }
    let detach = || {
        let _ = Command::new("/usr/bin/hdiutil").args(["detach", "-quiet"]).arg(&mount).status();
    };
    let source = mount.join("Gecit.app");
    if !source.is_dir() {
        detach();
        return Err("the disk image has no Gecit.app".into());
    }
    let staged = app.with_extension("app.new");
    let _ = std::fs::remove_dir_all(&staged);
    let copied = Command::new("/usr/bin/ditto").arg(&source).arg(&staged).status();
    detach();
    match copied {
        Ok(s) if s.success() => {}
        _ => {
            let _ = std::fs::remove_dir_all(&staged);
            return Err(format!("couldn't write next to {} (no permission?)", app.display()));
        }
    }
    let _ = Command::new("/usr/bin/xattr").args(["-dr", "com.apple.quarantine"]).arg(&staged).status();
    // Old aside, new in, then the old one goes: never a moment with no app.
    let old = app.with_extension("app.old");
    let _ = std::fs::remove_dir_all(&old);
    std::fs::rename(app, &old).map_err(|e| {
        let _ = std::fs::remove_dir_all(&staged);
        format!("couldn't move the old app aside: {e}")
    })?;
    if let Err(e) = std::fs::rename(&staged, app) {
        let _ = std::fs::rename(&old, app);
        return Err(format!("couldn't put the new app in place: {e}"));
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

/// Start the new version once this process has ended (`gui`: TRustDPI closes
/// right after). The setup is run here too, silently.
pub fn relaunch(done: Installed) -> Result<(), String> {
    use std::process::Command;
    match done {
        Installed(Kind::Setup(_), Some(setup)) => {
            // The setup closes any TRustDPI still running; wait for this one to
            // put the proxy setting back first. /S: silent; /R: the setup
            // starts the new TRustDPI when it's done (as the user, not elevated).
            let script = format!("{}; Start-Process -FilePath {} -ArgumentList '/S','/R'", wait_for_this(), ps_quote(&setup));
            hidden(Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script]))
        }
        Installed(Kind::Portable(exe), _) => {
            let script = format!("{}; Start-Process -FilePath {}", wait_for_this(), ps_quote(&exe));
            hidden(Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script]))
        }
        Installed(Kind::MacApp(app), _) => Command::new("/bin/sh")
            .env_remove(AS_VERSION)
            .args(["-c", "n=0; while kill -0 \"$1\" 2>/dev/null && [ $n -lt 3000 ]; do sleep 0.1; n=$((n+1)); done; sleep 0.5; /usr/bin/open \"$0\""])
            .arg(app)
            .arg(std::process::id().to_string())
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string()),
        Installed(Kind::Setup(_), None) => Err("no setup to run".into()),
    }
}

/// From the console: only the setup is run (it closes a running TRustDPI and
/// starts the new one); a portable exe or Mac app is already replaced.
pub fn relaunch_setup_only(done: Installed) -> Result<(), String> {
    match done {
        Installed(Kind::Setup(_), Some(setup)) => std::process::Command::new(setup).env_remove(AS_VERSION).args(["/S", "/R"]).spawn().map(|_| ()).map_err(|e| e.to_string()),
        _ => Ok(()),
    }
}

/// PowerShell: until this TRustDPI has ended (it puts the proxy setting back
/// first), at most five minutes; then a moment more.
fn wait_for_this() -> String {
    format!("Wait-Process -Id {} -Timeout 300 -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 500", std::process::id())
}

fn ps_quote(p: &Path) -> String {
    format!("'{}'", p.display().to_string().replace('\'', "''"))
}

fn hidden(cmd: &mut std::process::Command) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window. (Not DETACHED_PROCESS as well: PowerShell
        // started that way never runs. A child outlives TRustDPI anyway.)
        cmd.creation_flags(0x0800_0000);
    }
    // A test's "act older" mustn't reach the new version.
    cmd.env_remove(AS_VERSION).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hidden PowerShell that runs the setup (or the new portable exe)
    /// after TRustDPI closes really runs.
    #[cfg(windows)]
    #[test]
    fn hidden_powershell_runs() {
        let mark = std::env::temp_dir().join(format!("gecit-hidden-test-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&mark);
        let script = format!("Set-Content -Path {} -Value ok", ps_quote(&mark));
        hidden(std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !mark.exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        assert!(mark.exists(), "the hidden PowerShell didn't run");
        let _ = std::fs::remove_file(&mark);
    }

    /// A manifest signed with a test key: accepted with that key; refused if
    /// changed, signed by another key, for another version, or missing the file.
    #[test]
    fn signed_manifests() {
        let keys = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        let other = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        let public = keys.pk.to_base64();
        let sha = "a".repeat(64);
        let text = format!(r#"{{"version":"0.11.0","assets":[{{"name":"Gecit-Setup-0.11.0.exe","size":123,"sha256":"{sha}"}}]}}"#);
        let sign = |sk: &minisign::SecretKey, t: &str| minisign::sign(None, sk, std::io::Cursor::new(t.as_bytes()), None, None).unwrap().into_string();
        let sig = sign(&keys.sk, &text);

        assert_eq!(verify_manifest(&text, &sig, &[&public], "0.11.0", "Gecit-Setup-0.11.0.exe"), Ok((sha.clone(), 123)));
        // A second (rotated-in) key listed first doesn't stop the right one.
        let other_public = other.pk.to_base64();
        assert!(verify_manifest(&text, &sig, &[&other_public, &public], "0.11.0", "Gecit-Setup-0.11.0.exe").is_ok());
        // Changed after signing.
        let tampered = text.replace("123", "124");
        assert!(verify_manifest(&tampered, &sig, &[&public], "0.11.0", "Gecit-Setup-0.11.0.exe").is_err());
        // Signed by someone else.
        let foreign = sign(&other.sk, &text);
        assert!(verify_manifest(&text, &foreign, &[&public], "0.11.0", "Gecit-Setup-0.11.0.exe").is_err());
        // An older release's manifest offered as this version (downgrade).
        assert!(verify_manifest(&text, &sig, &[&public], "0.12.0", "Gecit-Setup-0.12.0.exe").is_err());
        // Not listed, or no key at all.
        assert!(verify_manifest(&text, &sig, &[&public], "0.11.0", "gecit-0.11.0-portable.exe").is_err());
        assert!(verify_manifest(&text, &sig, &[], "0.11.0", "Gecit-Setup-0.11.0.exe").is_err());
        assert!(verify_manifest(&text, "garbage", &[&public], "0.11.0", "Gecit-Setup-0.11.0.exe").is_err());
    }

    #[test]
    fn versions() {
        assert!(newer("0.8.0", "0.7.1"));
        assert!(newer("v0.7.10", "0.7.9"));
        assert!(newer("1.0.0", "0.99.99"));
        assert!(!newer("0.7.1", "0.7.1"));
        assert!(!newer("0.7.0", "0.7.1"));
        assert!(!newer("garbage", "0.7.1"));
        assert_eq!(parse("0.8.0-beta.1"), Some((0, 8, 0)));
    }

    #[test]
    fn file_names_match_the_release() {
        for (kind, new, old) in [
            (Kind::Setup(PathBuf::new()), "TRustDPI-Setup-0.8.0.exe", "Gecit-Setup-0.8.0.exe"),
            (Kind::Portable(PathBuf::new()), "TRustDPI-0.8.0-portable.exe", "gecit-0.8.0-portable.exe"),
            (Kind::MacApp(PathBuf::new()), "TRustDPI-0.8.0-macOS.dmg", "Gecit-0.8.0-macOS.dmg"),
        ] {
            let release = |names: &'static [&'static str]| move |n: &str| names.contains(&n).then(|| format!("https://x/{n}"));
            let both: &'static [&'static str] = Box::leak(Box::new([old, new]));
            let only_old: &'static [&'static str] = Box::leak(Box::new([old]));
            let found = |n: &str| Some((n.to_string(), format!("https://x/{n}")));
            assert_eq!(pick_file(&kind, "0.8.0", release(both)), found(new));
            assert_eq!(pick_file(&kind, "0.8.0", release(only_old)), found(old));
            assert_eq!(pick_file(&kind, "0.8.0", release(&[])), None);
        }
    }

    #[test]
    fn old_copy_name() {
        assert_eq!(old_exe(Path::new(r"C:\x\gecit.exe")), PathBuf::from(r"C:\x\gecit.old.exe"));
    }
}
