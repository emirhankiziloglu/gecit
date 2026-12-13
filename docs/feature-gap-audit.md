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

Status before this work, then **now** (2026-12-13, branch `trustdpi-next`; see the last section for commits).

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

## Now (after this work)

| Requirement | Now | Where | Tests / evidence |
|---|---|---|---|
| Rebrand (user-facing) | **implemented** | UI, locales, README, logo, icons, installer text; technical IDs kept (`docs/rebrand-migration.md`) | build; visual check |
| P0.1 one route policy + precedence | **implemented** | `engine/policy.rs` `route`; PAC direct list from `Live::direct_list` | `policy::precedence` (21 cases), `pac_agrees_on_direct_lists` |
| P0.1 "Why this route?" | **implemented** | site test, `explain_route` command, `gecit --why SITE` | CLI run on the real config |
| P0.1 Gaming Safe Mode | **implemented** (domain-based, off by default) | `policy::GAMING_DOMAINS`, Sites page, wizard | `precedence`, `app_coverage` |
| P0.1 app coverage view | **implemented** | Apps page, Doctor; UDP shown as direct / external provider (WARP) / unknown | `app_coverage`; mock UI check |
| P0.1 undo | **implemented** | route changes (lists, all/list, Gaming Safe Mode) | mock UI check (toggle → Undo → restored) |
| P0.1 existing connections on change | **partial** | new connections use the new rules; open ones keep theirs (not shown in the UI yet) | none |
| P0.2 several DoH providers, custom URL, health, failover order | **implemented** | `engine/resolvers.rs`, `doh.rs`, Settings → DNS, `gecit --dns` | `addresses`, `ordering_by_health`; live run (Cloudflare 26 ms, Google 35 ms) |
| P0.2 system-DNS fallback switch + count | **implemented** | `doh::plain_dns` | manual |
| P0.3 diagnosis timeline | **implemented** | `doctor.rs` (port, system setting, DNS, TCP+TLS, network, end-to-end through the proxy) | live `gecit --report --json`: all OK on TTNET |
| P0.3 conflict detection | **implemented** | leftover proxy, another proxy / policy, port taken, captive portal; fixes: put the proxy back, open the sign-in page | `proxy_places_hide_addresses`; live run |
| P0.3 repair preview with rollback | **partial** | only "put the proxy setting back" (it was already reversible); no other automatic repair | |
| P0.3 JSON export, redacted | **implemented** | Doctor → Save as JSON (Downloads), `--report --json` | `export_takes_only_json` |
| P0.4 network profiles, last known good | **implemented** (limit: two networks on the same IPv4 /24 look like one; the test right after corrects the method) | `profiles.rs`, Settings → Networks | `ids_say_nothing_and_follow_the_subnet`, `last_known_good_and_the_cap` |
| P0.4 profile import/export | **implemented** (inside the settings export) | Settings → Backup | manual (mock) |
| P0.5 signed manifests | **implemented, inactive** until the owner's key exists | `update.rs` `verify_manifest`, `release.yml` | `signed_manifests` |
| P0.5 Authenticode / notarization | **blocked** | needs certificates | |
| P1.1 LAN sharing | **deferred** (threat model done) | `docs/adr/0002-platform-capabilities.md` | |
| P1.2 live cockpit | **implemented** (owner approved 2026-12-13) | `cockpit.rs` (5 s samples, 15-min ring), `proxy.rs` `pipe`/`Counted`, Status page `Cockpit.tsx`; totals only, read every 5 s while visible | `pipe_counts_bytes_and_open_connections`, `deltas_and_the_ring`; mock UI check; UI CPU/memory not measured yet |
| P1.3 onboarding wizard (Standard / Custom), settings export/import | **implemented** | `Onboarding.tsx` (new installs only), Settings → Backup | `existing_settings_skip_the_guide`; mock UI walk-through |
| P1.3 guided app repair beyond Discord | **deferred** | Discord restart (with confirmation) exists | |
| P1.4 bounded self-test / benchmark | **implemented** | `bench.rs`, Settings → Troubleshooting, `gecit --bench`; one end-to-end request in the Doctor | `percentiles`; live run (5/5 each route, 5 MB) |
| P2 platform ADR | **done** | `docs/adr/0002-platform-capabilities.md` | |
