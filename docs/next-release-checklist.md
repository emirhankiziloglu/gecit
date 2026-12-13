# Next release checklist (TRustDPI)

Nothing here has been pushed or released; the `trustdpi-next` branch is local until the owner says so.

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
4. **Remote rename** of the repository: see `docs/rebrand-migration.md`, "Still to do".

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
| Discord sign-in race | close Geçit and Discord, start Discord, then `gecit.exe --minimized` | Discord restarted in the tray through TRustDPI |
| Network change | WARP on, then off | "network changed" + re-test in the log both ways |
| macOS | CI `macos` + `macos-install` jobs | green; a real Mac still needed for the proxy restore |
