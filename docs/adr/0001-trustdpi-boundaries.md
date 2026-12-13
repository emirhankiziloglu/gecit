# ADR 0001 — TRustDPI: boundaries, threat model, dependencies

- Status: accepted (2026-12-13)
- Context: the TRustDPI brief (rebrand of Geçit, P0 features). This records what the product is and isn't, so new features don't drift.

## What it is

A user-space, driverless local proxy (HTTP CONNECT + SOCKS5 on 127.0.0.1) that the OS proxy setting (PAC) points at. For TLS it changes only how the first ClientHello is cut into TLS records / TCP segments; it never decrypts, never terminates TLS, never alters certificates. Names are resolved over DoH with the hosts file first.

## What it isn't (and won't silently become)

- Not a VPN, not system-wide: programs that ignore the proxy setting and all UDP (voice media, most game traffic, QUIC) go directly. An external provider (Cloudflare WARP's own client) covers those; TRustDPI only switches it on and off.
- Not process-aware: the PAC file sees URLs and host names, never which program asks. Anything shown "per app" is a statement about how that app is known to behave (follows the system proxy, has a proxy setting, or neither), not a routing rule bound to a process.
- No drivers, no DLL injection, no binary patching, no administrator rights for normal use, no account, no telemetry. Network-wide features (LAN sharing) stay off unless the user turns them on.

## Threat model (short)

| Asset | Threat | Control |
|---|---|---|
| The user's internet | Geçit dies with the system proxy pointing at it | Guard process, RunOnce, installer restore, restore-before-stop |
| Local network devices | A website uses a name resolving to 192.168.x through the proxy (bypassing the browser's private-network checks) | Names resolving only to local addresses are refused unless pinned in hosts or excluded (`proxy::connect`) |
| Site lists / settings | DNS rebinding page reads the PAC file | PAC/status served only for Host 127.0.0.1/localhost/::1 |
| Updates | Swapped release asset | SHA-256 per asset today; signed manifest (ADR follows P0.5) once the owner's signing key exists |
| Privacy | Visited sites leaking via UI, logs or reports | No per-site list kept; report has no IP and no sites; the log (local only) keeps host names of failed connections, rate-limited |
| Other local programs | Using the proxy as an open relay | Listener bound to 127.0.0.1 only; SOCKS5/CONNECT to itself refused |

## Dependencies

New crates are added only with a reason recorded here. Planned for P0.5: `minisign-verify` (verify-only, small, no unsafe, MIT) to check release-manifest signatures; signing happens in CI with the owner's key. Everything else in this milestone uses existing dependencies (reqwest, tokio, serde, winreg, windows-sys).

## Platform differences

| Capability | Windows | macOS |
|---|---|---|
| System proxy (PAC) | WinINet per-user + manual proxy for programs that read it | networksetup per service, may ask for the admin password |
| Crash guard / RunOnce | yes | not needed for PAC-only (falls back to direct); not implemented |
| Discord sign-in race | detected and fixed | not implemented |
| Network change detection | yes (route-based) | yes (same code) |
