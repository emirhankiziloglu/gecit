# Rebrand: Geçit → TRustDPI

Approved by the owner on 2026-12-13. This document separates what users see (renamed now) from persistent technical identifiers (kept until a tested migration exists), and lists what's still to do outside this repository.

## Done in this branch (user-facing)

| Surface | Before | After |
|---|---|---|
| Window title (Windows, macOS) | Geçit | TRustDPI (`tauri.conf.json`, `tauri.macos.conf.json`) |
| Sidebar wordmark, tagline | Geçit · DPI aşımı | T**Rust**DPI · Açık kaynak, uyarlanabilir DPI aşımı (`src/App.tsx`, `kit.tsx` `Wordmark`) |
| Logo, app and tray icon | gate mark, #D9432E | T-with-arrow mark, #DD6538 (`assets/trustdpi.svg`, `src-tauri/icons/icon.{png,ico}`, `kit.tsx` `Logo`) |
| Brand colour token | #D9432E / #FF7A66 | #DD6538 / #F0875E (`src/theme.ts`; logo and wordmark only, never status) |
| All UI text, tray menu, notifications, errors, status page, diagnostic report, CLI help, installer hook messages, install-macos.sh messages | "Geçit" with Turkish suffixes | "TRustDPI" — suffixes follow DPI's final "ay": TRustDPI'dan, 'ı, 'ın, 'a |
| Locales (RU/ES) | keys and values with Geçit | keys and values with TRustDPI (keys are the English text) |
| Installer descriptions | Geçit: DPI bypass… | TRustDPI: open-source adaptive DPI bypass… |
| README | Geçit | TRustDPI, with no mention of the old name; author, MIT license unchanged |

## Kept on purpose (technical identity)

| Identifier | Value | Why it stays |
|---|---|---|
| Tauri `productName` | `Gecit` | Sets the install folder (`%LOCALAPPDATA%\Gecit`), exe name (`gecit.exe`), Start-menu entry and macOS bundle (`Gecit.app`). Changing it makes the setup install a second copy next to the old one. |
| Bundle identifier | `dev.gecit.app` | Single-instance lock, WebView data, macOS bundle identity. |
| Config/log folder | `%APPDATA%\Gecit`, `~/Library/Application Support/Gecit` | User settings and the saved proxy setting to restore. |
| Registry | `HKCU\…\Run\Gecit`, `RunOnce\GecitProxy` | Autostart and crash recovery of existing installs. |
| Old release asset names | `Gecit-Setup-<v>.exe`, `gecit-<v>-portable.exe`, `Gecit-<v>-macOS.dmg` (+ `.sha256`) | Published next to the `TRustDPI-…` names: `update.rs` in versions up to 0.11.2 looks only for these, so dropping them ends auto-update for those copies. |
| Repository / release source | `github.com/emirhankiziloglu/trustdpi` (renamed 2026-12-21) | Installed copies up to 0.11.2 ask the old `emirhankiziloglu/gecit`; GitHub redirects them. Verified after the rename: a real 0.10.7 portable updated itself to 0.11.2. **Never create a new repository named `gecit` on this account**: it would end the redirect and those copies would stop finding updates. |
| CLI | `gecit --…` | The exe is still `gecit.exe`. |
| Temp/update paths | `%TEMP%\gecit-update`, `gecit.old.exe`, `Gecit.app.new/.old` | Internal; leftovers of older versions are cleaned by name. |

## Still to do (needs a tested migration or the owner)

1. **Exe/installer rename (`trustdpi.exe`, install folder `TRustDPI`)**: needs an NSIS hook that finds the old `Gecit` install, moves settings (they're in `%APPDATA%\Gecit`, which can stay), removes the old Start-menu entry and uninstall key, and rewrites the Run/RunOnce values to the new exe. Plus a `gecit.exe` shim or alias for the CLI. Test: upgrade from 0.10.x setup and portable, uninstall, autostart, guard.
2. **Dropping the old asset names**: releases after 0.11.2 carry both names and newer versions prefer `TRustDPI-…`. Remove the `Gecit-…` copies from `release.yml` once nobody is left on 0.11.2 or older.
3. ~~**Repository rename** to `emirhankiziloglu/trustdpi`~~: done on 2026-12-21, redirect verified from a 0.10.7 build.
4. **Name clearance**: GitHub, crates.io, npm, domains, app stores, TÜRKPATENT/EUIPO/WIPO not yet checked; see `docs/next-release-checklist.md`. Nothing has been registered or bought.
5. **Domain** `trustdpi.com`: not checked, not registered.

## Rollback

All of the above is display-only: reverting the rebrand commit restores the old name with no effect on settings, installs or updates.
