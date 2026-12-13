# ADR 0002: Platform capabilities beyond the proxy (P2, research only)

- Status: proposed (2026-12-13). Research only: nothing in this ADR is implemented, and nothing privileged is added in this milestone.
- Context: competitors cover traffic that TRustDPI doesn't: programs that ignore the proxy setting, UDP (voice, games, QUIC), and per-app choices. They use OS-level interception for this. This is a real architectural gap, not a missing switch. This ADR weighs the options against TRustDPI's boundaries (ADR 0001): driverless, no admin rights for normal use, no silent changes, and proxy mode always fully working on its own.

## What TRustDPI covers today (honest baseline)

| Traffic | Covered | How |
|---|---|---|
| TCP/TLS of programs that follow the system proxy (browsers, Discord's client, Electron/Chromium apps, most launchers' web views) | yes | PAC → local HTTP CONNECT/SOCKS5 proxy |
| Programs with their own proxy setting | yes, if set by hand | Apps → "Connect by hand" |
| Programs that ignore the proxy | no | an external provider (Cloudflare WARP's own client) if the user turns it on |
| UDP: voice media, game traffic, QUIC/HTTP3 | no | browsers fall back from QUIC to TCP when UDP 443 fails; the rest goes directly, or through WARP |
| Per-app routing | no | the PAC file sees host names, never processes; the Apps matrix states this |

## Options assessed

| Option | Coverage | Privileges and signing | Anti-cheat / AV | Overhead | License | Rollback | Verdict |
|---|---|---|---|---|---|---|---|
| **A. Stay proxy-only** (today) | proxy-following TCP | none | none | ~0 (idle) | ours (MIT) | n/a | **keep as the default and baseline** |
| **B. External provider (WARP client)** | everything incl. UDP, while connected | installed by the user from Cloudflare; TRustDPI only runs `warp-cli connect/disconnect` | none of ours | WARP's | Cloudflare's terms | disconnect | **keep**: already optional. The consumer client has no per-app exclusions we can rely on, so game traffic and voice go through WARP too while it's on. The UI says so (Apps matrix: UDP = "External provider (WARP)"). Host/IP split-tunnel options in `warp-cli` need checking before we use them. |
| **C. Windows packet interception (WinDivert, used by GoodbyeDPI/zapret)** | all TCP/UDP, per-packet | admin rights at every start; loads a kernel driver (WinDivert's own signed driver) | anti-cheat (Vanguard, EasyAntiCheat, BattlEye) and AV products may flag or refuse it; game sessions can be dropped | low, but in the packet path | LGPL-3.0 / GPL-2.0 | stop service, unload driver | **rejected for this milestone**: breaks "no admin, no driver", and creates anti-cheat risk for exactly the users Gaming Safe Mode serves. Revisit only as a separate, opt-in, clearly labelled component. |
| **D. Own WFP callout driver** | all, with process identity (per-app) | kernel driver: EV certificate + Microsoft attestation signing; admin install | same as C, plus our own kernel code | low | ours | uninstall driver | **rejected**: cost, kernel risk, and no signing setup (see release checklist). |
| **E. TUN adapter (Wintun) + userspace TCP/IP stack** | all IP traffic, UDP included | admin to create the adapter; Wintun's signed driver | VPN-like; most anti-cheats accept VPNs, some games don't | high: every packet through userspace, a TCP stack to maintain | Wintun: prebuilt, redistributable; stack: e.g. smoltcp (0BSD/MIT) | remove adapter, routes | **research further**. Conventional (it's how VPNs work), but a large new engine. Per-app would still need WFP filters (D). |
| **F. macOS Network Extension (`NETransparentProxyProvider`, macOS 11+)** | TCP and UDP flows, with the source app's signing identity (real per-app) | system extension, Developer ID, network-extension entitlement, notarization, user approval in System Settings | not applicable (no kernel code) | moderate | ours | user removes the extension | **most conventional path to per-app and UDP on macOS**. Blocked on an Apple Developer account and notarization (release checklist). |
| **G. Linux: TPROXY/REDIRECT (nftables) or NFQUEUE** | all TCP/UDP | root / `CAP_NET_ADMIN` | n/a | low | ours | flush rules | out of scope until Linux itself is studied (below) |

## Decision

1. Proxy mode stays the product and must keep working with no optional component installed.
2. No driver, packet manipulation engine or transparent tunnel in this milestone. Nothing is installed or loaded without an explicit, separate user action.
3. Any later component (E or F first, C last) ships as an **optional add-on** with its own consent screen covering what it intercepts, the permissions it needs, the anti-cheat risk and how to remove it. It must remove itself cleanly. Gaming Safe Mode must keep game traffic outside it, and where that isn't possible the UI says so.
4. The Apps matrix keeps reporting UDP as `direct`, `external provider` or `unknown`. A working Discord API never stands for working voice.

## QUIC and ECH

- QUIC (HTTP/3 over UDP 443) isn't touched. Chromium and Firefox fall back to TCP when QUIC fails, so TRustDPI still sees those sites. If a filter ever reads QUIC's Initial packet (it carries the SNI too), only options C, E or F could help.
- Encrypted ClientHello (ECH), where a site and browser support it, hides the name without TRustDPI. Nothing needs to change; the doctor could report ECH later.

## LAN sharing (P1.1): threat model before any code

Not implemented. Default stays loopback-only, and in disabled mode no non-loopback listener exists.

| Threat | Required control |
|---|---|
| Anyone on the Wi-Fi uses the PC as an open proxy | a separate listener only on the chosen private interface (RFC 1918 / ULA); never 0.0.0.0, never a public address; per-session random token (HTTP `Proxy-Authorization`, SOCKS5 user/password); session lifetime (default 60 min) and a Stop button that closes the socket |
| A device reaches the PC's own or other LAN services through it | refuse CONNECT/SOCKS to loopback, link-local, the PC's own addresses and private ranges (the existing local-network guard, applied to LAN clients without the hosts-file exception) |
| DNS rebinding against the PAC/pairing page | Host header must be the interface address; the pairing page serves only with the token |
| Token leaks through logs or QR screenshots | short-lived pairing link in the QR (minutes), long-lived secret never logged; revocable sessions |
| Resource exhaustion | connection cap per device and in total; idle timeouts |
| Interface change (Wi-Fi switch, VPN on) | the LAN listener stops on any interface change and must be started again |

Device support is honest. iOS and macOS Wi-Fi proxy settings accept an authenticated HTTP proxy. Android's Wi-Fi proxy setting has no credentials, so Android would be **unsupported** rather than served by an open proxy. Consoles and games use UDP and aren't covered. Acceptance tests: as listed in the brief (disabled = no listener; unauthorised rejected; expiry, revoke, interface change, IPv6/local filtering, rebinding, concurrency).

## Linux (separate feasibility study)

Not supported, and not labelled supported before real testing.

- **Proxy setting:** GNOME `gsettings set org.gnome.system.proxy mode auto` + `autoconfig-url`; KDE `kioslaverc` (`ProxyType=2`, `Proxy Config Script`). Firefox follows the system or its own setting. CLI tools need `http_proxy`/`https_proxy`.
- **Recovery:** no RunOnce. An XDG autostart entry or a systemd user unit would need to put the setting back after a crash.
- **Packaging:** AppImage (simplest), deb/rpm. Flatpak's sandbox can't change the desktop proxy setting without portals.
- **CI:** `ubuntu-latest` build + unit tests. The proxy itself is already portable; `system.rs` has a stub `imp` for other OSes.

## Consequences

The product stays small and safe to install, and stays limited where it is today. Every limitation is shown in the UI (Apps matrix, Doctor, first-run guide) instead of hidden. Options E and F are the realistic next steps, and each needs owner decisions on signing accounts and maintenance cost.
