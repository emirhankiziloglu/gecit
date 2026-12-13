# Feature gap audit — TRustDPI brief vs. the Geçit repository

- Audited: 2026-12-13, branch `trustdpi-next` from `main` at `e11a7d1` (Geçit 0.10.7); baseline commit `0da83a4`.
- Baseline checks (Windows 11 25H2, release build): `cargo fmt --check` ✓ (with the new `rustfmt.toml` matching the code's existing wide-line style), `cargo clippy --all-targets` ✓ 0 warnings, `cargo test` ✓ 31/31, `npm run build` (tsc + vite) ✓. No frontend unit tests exist.
- Status keys: **implemented** (works, with tests or a recorded manual check), **partial**, **missing**, **blocked** (needs something outside this repo: credentials, hardware, an owner decision).

## Baseline the brief asks to protect (section 3)

| Feature | Status | Where | Tests |
|---|---|---|---|
| HTTP CONNECT + SOCKS5 loopback proxy | implemented | `src-tauri/src/engine/proxy.rs` `handle`, `http`, `socks5` | `a_dropped_client_hello_is_sent_again`, `bodies_and_loops` |
| System proxy / PAC, include + exclude lists | implemented | `engine/mod.rs` `pac`, `Live::listed/excluded`; `system.rs` `use_script` | `pac_lists_the_sites`, `listed_sites` |
| Four ClientHello strategies, per-connection retry, per-host memory | implemented | `engine/desync.rs`, `proxy.rs` `relay`, `attempts`, `learn` | `fallbacks_are_the_other_tls_record_ways`, `a_server_refusing_split_records_gets_one_record`, `another_site_silent_to_split_records_gets_one_record`, `a_client_hello_in_two_records_isnt_held_up` |
| DoH, stale fallback, hosts file, local-network guard | implemented | `engine/doh.rs` `resolve`, `hosts_entry`; `proxy.rs` `connect`, `local_address` | `hosts_file_lines`, `local_addresses_and_hosts`, `block_pages_are_poisoned` |
| Discord health, site test, Discord restart + sign-in race | implemented | `engine/probe.rs`; `service.rs` `test_site`, `discord_lost_race`; `gui.rs` `restart_early_discord` | manual (recorded in commit `b048e44`) |
| WARP control (external client) | implemented | `system.rs` `warp_status`, `set_warp` | manual |
| HTTP→HTTPS download upgrade | implemented | `engine/upgrade.rs` | `absolute_to_origin_form`, `status_codes` |
| Tray, portable + setup builds, macOS build, TR/EN/RU/ES | implemented | `gui.rs`, `.github/workflows/release.yml`, `src/locales` | CI |
| Guard, RunOnce recovery, installer cleanup | implemented | `main.rs` `--guard`, `system.rs` `set_restore_at_sign_in`, `windows/hooks.nsh` | manual crash test (commit `efbf0e4`) |
| Network change re-test | implemented | `gui.rs` `watch_network`, `service.rs` `network_changed` | manual WARP on/off test |
| Diagnostic report, CLI, GitHub update + SHA-256 | implemented | `diag.rs`, `main.rs`, `update.rs` | `versions`, `file_names_match_the_release` |

## P0

| Requirement | Status before this work | Notes |
|---|---|---|
| P0.1 unified policy model (direct / Geçit / external provider / unsupported) | **partial** | Precedence exists implicitly (local → hosts → excluded → listed/all → retry plan) across `pac`, `Live`, `connect`; not one typed model, no "why this route" explanation, no tests of precedence as a table. |
| P0.1 app coverage view | **partial** | `Apps` page knows Discord installs and the proxy state; no list of other apps and their route (browser, Steam, Epic, Riot, games). |
| P0.1 Gaming Safe Mode | **missing** | Only README text on UDP/game limits. |
| P0.1 hot reload, undo | **partial** | Settings apply live (`Core::set` → `Live`); no undo, no statement about existing connections. |
| P0.2 multiple DoH providers, custom URL | **missing** | `doh.rs` has three fixed resolver URLs (Cloudflare 1.1.1.1/1.0.0.1, Google 8.8.8.8). |
| P0.2 measured latency, health, failover choice | **missing** | Stagger + first-answer-wins; no stats kept. |
| P0.3 diagnosis timeline, failure categories | **partial** | `diag.rs` report (OS, ISP, DNS, probe, counts) and site test; no ordered timeline, no listener/port/captive-portal/enterprise-proxy checks. |
| P0.3 conflict detection + confirmed repair with rollback | **partial** | "Restore proxy setting" exists; no detection of stale or third-party proxies, no preview. |
| P0.3 app compatibility matrix incl. voice/UDP | **missing** | |
| P0.3 support bundle JSON export, redacted | **partial** | Text report, redacted (no IP/sites); no JSON, no preview of fields. |
| P0.4 user-visible network profiles | **missing** | Only automatic re-test on change. |
| P0.5 signed release manifests | **missing** | SHA-256 of each asset only (no publisher authentication). Needs a signing key: **blocked** on the owner creating it (secrets are entered by the owner). |
| P0.5 downgrade protection | **implemented** | `update.rs` `newer()` only offers a higher version. |
| P0.5 atomic update, guard/restore review | **implemented** | Staged swaps, PID wait, POSTINSTALL restore (0.9.0); macOS per-service restore (0.10.3). |
| P0.5 Authenticode / notarization | **blocked** | No certificates; ad-hoc signing on macOS. |
| Rebrand to TRustDPI (section 8) | **missing** | Old name in 38 files (inventory in `docs/rebrand-migration.md`). |

## P1 / P2

| Requirement | Status | Notes |
|---|---|---|
| P1.1 LAN sharing | missing | Listener is loopback-only by design; needs the threat-model review first. |
| P1.2 live cockpit (aggregate counters, 15-min chart) | missing (removed) | The per-site list and byte totals were removed on 2026-12-12 at the owner's request; aggregate, destination-free metrics are compatible with that but need the owner's confirmation. |
| P1.3 onboarding wizard, settings export/import | missing | |
| P1.4 bounded self-test | partial | Strategy probe and site test measure handshake time; no throughput test. |
| P2 packet-level / UDP / Linux | not started (research only) | See `docs/adr/0002-platform-capabilities.md`. |
