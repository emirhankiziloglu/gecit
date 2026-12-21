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
| Updates | Swapped release asset | SHA-256 per asset; a minisign-signed manifest (names, sizes, hashes) checked against keys built into the app once the owner's key exists; CI signs the files as built in the run, and fails if the app expects a signature and the key is missing |
| DNS | A custom DoH resolver redirects questions to plain HTTP or a local service | DoH client follows no redirects; custom resolvers can't be this computer; NXDOMAIN from DoH isn't overridden by the system DNS |
| Network identity | Profiles reveal where the user has been | networks known by a salted hash of the subnet (salt random per computer, never exported); no IP, SSID or name stored |
| Support bundles | The doctor's JSON leaks addresses | steps say "on this computer (port N)" / "on another computer" instead of proxy addresses; no visited sites, no IP |
| Privacy | Visited sites leaking via UI, logs or reports | No per-site list kept; report has no IP and no sites; the log (local only) keeps host names of failed connections, rate-limited |
| Other local programs | Using the proxy as an open relay | Listener bound to 127.0.0.1 only; SOCKS5/CONNECT to itself refused |

## Dependencies

New crates are added only with a reason recorded here.

- `minisign-verify` 0.2 (runtime): verify-only, small, MIT; checks the release manifest's signature. Legacy (non-prehashed) signatures are rejected.
- `socket2` 0.6 (runtime, already in the build through tokio): TCP keepalive on connections to sites, so the network doesn't silently drop idle ones (Discord's images waited ~20 s on such a connection).
- `minisign` 0.7 (dev-dependency only): makes test keys and signatures for the update tests; not in the shipped binary.

Everything else in this milestone (route policy, DNS Health Lab, doctor, network profiles, settings export/import, speed test) uses existing dependencies (reqwest, tokio, serde, serde_json, sha2, winreg, windows-sys).

## Platform differences

| Capability | Windows | macOS |
|---|---|---|
| System proxy (PAC) | WinINet per-user + manual proxy for programs that read it | networksetup per service (PAC + HTTPS proxy, for Discord's updater), may ask for the admin password |
| Crash guard / RunOnce | yes | yes: a guard process, and a LaunchAgent (`dev.gecit.restore`) at login |
| Discord sign-in race | detected and fixed | not implemented |
| Network change detection | yes (route-based) | yes (same code) |
| Network profiles (salted subnet hash) | yes | yes (same code) |
| Doctor: another proxy / organisation policy | manual proxy, auto-config script, IE/Windows proxy policies | auto-config URL per network service only |
| Doctor: captive portal | Microsoft's connectivity test | same test (works on any OS, not Apple's own) |
| App matrix: running programs | `tasklist` | `ps` |
| Speed test, self-test, DNS lab | yes | yes (same code) |
