# Next release checklist (TRustDPI)

Nothing here has been pushed or released; the `trustdpi-next` branch is local until the owner says so.

## Owner decisions still open

- **LAN sharing (P1.1):** threat model in ADR 0002; implement only after review.

## Blockers the owner has to clear

1. **Release signing key (P0.5).** Until it exists, updates are checked by SHA-256 only (the app says so in Settings → Updates and about).
   1. Install minisign: `winget install jedisct1.minisign` (or `brew install minisign`).
   2. Make a key without a password (it will live in a GitHub secret, encrypted there): `minisign -G -W -p trustdpi.pub -s trustdpi.key`
   3. GitHub → repo → Settings → Secrets → Actions → **New secret** `MINISIGN_SECRET_KEY` = the whole content of `trustdpi.key`. Keep an offline backup of the file; never commit it.
   4. Put the second line of `trustdpi.pub` (the base64 key) into `RELEASE_KEYS` in `src-tauri/src/update.rs`.
   5. Release once **with the key in CI but the old app** (no key built in yet), then the version that has the key: an app with a key refuses unsigned releases.
   - Key rotation: add the new public key next to the old one in `RELEASE_KEYS`, release, then switch the secret, then drop the old key a release later.
2. **Authenticode (Windows) and notarization (macOS):** no certificates; SmartScreen and Gatekeeper warnings stay. Don't suppress them.
3. **Name clearance:** check `TRustDPI` on GitHub, crates.io, npm, the Microsoft Store/App Store, `trustdpi.com`, and TÜRKPATENT / EUIPO / WIPO; record results and date here. Nothing registered or bought.
4. ~~**Remote rename** of the repository~~: done on 2026-12-21 (`docs/rebrand-migration.md`).

## Verification matrix (run before tagging)

| Check | Command / how | Expected |
|---|---|---|
| Format, lint | `cargo fmt --check`; `cargo clippy --release --all-targets` (in `src-tauri`) | clean |
| Unit + local integration tests | `cargo test --release` | all pass |
| Frontend | `npm run build` (tsc + vite) | builds |
| Locales | every new English string has RU and ES | 0 missing |
| Signed manifest (once a key exists) | tag a test release, check `manifest.json` + `.minisig` are attached; update an older build to it | installs; a hand-edited manifest is refused |
| Upgrade from 0.10.x setup | in-app Update from 0.10.7 | installs over `%LOCALAPPDATA%\Gecit`, reopens, settings kept, one Start-menu entry |
| Upgrade from portable | `gecit --update` on a portable copy | exe replaced, old copy cleaned next start |
| Crash recovery | end the window process in Task Manager | proxy setting back within ~3 s |
| Discord sign-in race | close TRustDPI and Discord, start Discord, then `gecit.exe --minimized` | Discord restarted in the tray through TRustDPI |
| Network change | WARP on, then off | "network changed" + re-test in the log both ways |
| macOS | CI `macos` + `macos-install` jobs | green; a real Mac still needed for the proxy restore |
| Route policy | `gecit --why discord.com`, `--why intranet`, `--why store.steampowered.com` with Gaming Safe Mode on | through TRustDPI (all sites) / local / Gaming Safe Mode |
| Doctor | `gecit --report --json`; the Doctor dialog in the window | six steps OK on a working network; "Save as JSON" writes to Downloads |
| Leftover proxy | quit TRustDPI from Task Manager *and* kill the guard, open the Doctor from a fresh start before Start | "A leftover proxy setting" fails, "Put it back" fixes it |
| Port conflict | run `python -m http.server 10801` before starting | Doctor: port used by another program |
| Captive portal | a hotel/café Wi-Fi, or a hotspot with a login page | Doctor warns, "Open the sign-in page" opens it |
| Names only this network knows | through the proxy, a name public DNS denies and the router answers (`curl -x http://127.0.0.1:10801 http://hgw.hgw.local/` on a Türk Telekom modem); a dormitory's `wifi.gsb.gov.tr` | the page opens; `http://192.168.1.1.nip.io/` is still refused |
| Memory in the tray | close the window, look at Task Manager; open it again from the tray | no WebView2 processes while closed; the window comes back |
| DNS Health Lab | Settings → DNS → Measure now; add a custom resolver (`https://dns.quad9.net/dns-query` is refused: no JSON) | medians fill in; bad resolver refused with the reason |
| Network profiles | connect to a phone hotspot and back | a second network appears; the first one's method is used at once on return (log: "a known network") |
| Settings export/import | export, change a few settings, import the file | settings restored; a hand-broken value is reported, not applied |
| First-run guide | rename `%APPDATA%\Gecit\config.json` away, start | the guide shows once; Skip and Done both close it for good |
| Speed test | Settings → Troubleshooting → Speed test; press Stop midway once | numbers for both routes; Stop ends it within a download |
| Live cockpit | Status page with a video playing; Task Manager while visible and with the window in the tray | numbers move every 5 s; no CPU use worth noting when hidden |
| Upgrade keeps settings | install over 0.10.7 | no first-run guide (existing settings count as seen), Gaming Safe Mode off |
