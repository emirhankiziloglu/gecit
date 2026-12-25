import { invoke } from '@tauri-apps/api/core';
import { useCallback, useEffect, useState } from 'react';

export type Strategy = 'none' | 'tlsrec-sni' | 'tlsrec-sni-one-segment' | 'tlsrec-multi' | 'tcp-sni';
export const BYPASSES: Strategy[] = ['tlsrec-sni', 'tlsrec-sni-one-segment', 'tlsrec-multi', 'tcp-sni'];

export interface ProbeResult {
  host: string;
  outcome: 'ok' | 'blocked' | 'offline';
  ms: number | null;
}

export interface ResolverInfo {
  name: string;
  url: string;
  preset: boolean;
  active: boolean;
  median_ms: number | null;
  p95_ms: number | null;
  samples: number;
  errors: number;
  timeouts: number;
  /** ms since the epoch; 0: not asked on this network. */
  last: number;
}

export interface DnsInfo {
  resolvers: ResolverInfo[];
  first: string | null;
  reason: string;
  system_fallback: boolean;
  system_fallbacks: number;
  measuring: boolean;
}

export interface UpdateInfo {
  status: 'idle' | 'checking' | 'downloading' | 'installing' | 'error';
  /** A newer version, when there is one. */
  latest: string | null;
  page: string | null;
  /** 0 to 1 while downloading. */
  progress: number | null;
  error: string | null;
  checked_at: number | null;
  /** This copy can replace itself (not one run from a build folder). */
  can_install: boolean;
  /** "signed": checked against the publisher's signed manifest; "checksum": SHA-256 only. */
  verification: 'signed' | 'checksum';
}

export interface GecitState {
  version: string;
  platform: 'windows' | 'macos' | 'linux';
  running: boolean;
  port: number;
  error: string | null;
  proxy_on: boolean;
  strategy: Strategy;
  auto_strategy: boolean;
  system_proxy: boolean;
  doh: boolean;
  https_upgrade: boolean;
  route_all: boolean;
  gaming_safe: boolean;
  /** The first-run guide was seen. */
  onboarded: boolean;
  autostart: boolean;
  close_to_tray: boolean;
  auto_update: boolean;
  /** At sign-in, restart a Discord that started before TRustDPI. */
  restart_discord_at_start: boolean;
  update: UpdateInfo;
  language: 'tr' | 'en' | 'ru' | 'es';
  theme: 'system' | 'light' | 'dark';
  domains: string[];
  /** Sites that never go through TRustDPI. */
  excluded: string[];
  default_domains: string[];
  pac_url: string;
  /** When Discord was last started through TRustDPI (ms), if it was. */
  discord_restarted_at: number | null;
  /** When the network last changed (the methods were tested again then). */
  network_changed_at: number | null;
  /** This session: connections, failed ones, when Discord's traffic last went through (ms). */
  stats: { total: number; failed: number; discord_seen: number | null };
  dns: DnsInfo;
  networks: { current: string | null; list: NetworkProfile[] };
  probe: {
    running: boolean;
    at: number | null;
    blocked: boolean | null;
    best: Strategy | null;
    rows: { strategy: Strategy; results: ProbeResult[] }[];
    unresolved: string[];
  };
}

export interface Warp {
  installed: boolean;
  connected: boolean;
  state: string;
  reason: string | null;
}

/** Where a site's traffic goes as things are set, and the rule that decides it. */
export interface Route {
  host: string;
  via: 'trustdpi' | 'direct' | 'blocked';
  rule: 'local' | 'hosts_blocked' | 'gaming_safe' | 'exception' | 'all_sites' | 'listed' | 'http_upgrade' | 'not_listed';
  /** The list entry that matched. */
  matched: string | null;
}

/** A program, and what TRustDPI can honestly do for it. */
export interface AppCoverage {
  id: string;
  name: string;
  running: boolean;
  follows: 'yes' | 'at_start' | 'partly';
  /** Uses UDP (voice, game traffic): never through TRustDPI. */
  udp: boolean;
  game: boolean;
  /** TRustDPI running and the system proxy pointing at it. */
  active: boolean;
  route: Route;
}

/** A network TRustDPI has been on (known by a salted ID, no address). */
export interface NetworkProfile {
  id: string;
  name: string;
  /** The last method that worked there. */
  good: Strategy | null;
  good_at: number;
  blocked: boolean | null;
  seen_at: number;
}

/** One route's numbers in the speed test. */
export interface BenchRoute {
  ok: number;
  failed: number;
  setup_median_ms: number | null;
  setup_p95_ms: number | null;
  throughput_median_kbps: number | null;
  bytes: number;
  errors: string[];
}

/** The optional speed test: the same download directly and through TRustDPI. */
export interface Bench {
  server: string;
  bytes_per_download: number;
  samples: number;
  direct: BenchRoute;
  trustdpi: BenchRoute;
  bytes_used: number;
  cancelled: boolean;
  limitations: string[];
}

/** One 5-second interval of the cockpit: totals only. */
export interface CockpitSample {
  at: number;
  down: number;
  up: number;
  active: number;
  started: number;
  failed: number;
}

/** The live cockpit: the last 15 minutes and the session's totals. */
export interface CockpitData {
  interval_s: number;
  samples: CockpitSample[];
  active: number;
  down_total: number;
  up_total: number;
  started_total: number;
  failed_total: number;
}

/** What a settings import did. */
export interface ImportReport {
  applied: string[];
  refused: [string, string][];
  networks: number;
}

/** One doctor step or conflict check. */
export interface DoctorStep {
  id: string;
  status: 'ok' | 'warn' | 'fail' | 'skip';
  ms: number | null;
  detail: string;
}

/** Doctor: the timeline, conflicts, programs and the report. */
export interface Doctor {
  version: string;
  platform: string;
  at: number;
  steps: DoctorStep[];
  conflicts: DoctorStep[];
  apps: AppCoverage[];
  /** WARP connected: UDP goes through it. */
  warp: boolean;
  report: string;
}

/** One site tried every way ("Site açılmıyor mu?"). */
export interface SiteTest {
  host: string;
  resolved: boolean;
  direct: 'ok' | 'blocked' | 'offline';
  /** Ways that got an answer, fastest first: [strategy, ms]. */
  works: [Strategy, number][];
  current_works: boolean;
  /** Goes through TRustDPI as things are set. */
  routed: boolean;
  excluded: boolean;
  route: Route;
}

export interface DiscordInstall {
  name: string;
  path: string;
  running: boolean;
  drover: boolean;
  /** Running since before TRustDPI, not through it: can't get past the block. */
  before_gecit: boolean;
}

/** Inside Tauri (not a plain browser showing the dev server). */
export const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!inTauri) return mock<T>(cmd, args);
  return invoke<T>(cmd, args);
}

/** The maker's site, shown in the sidebar and in Settings. */
export const AUTHOR_URL = 'https://emirhankiziloglu.com';

export const api = {
  state: () => call<GecitState>('get_state'),
  start: () => call<void>('start'),
  stop: () => call<void>('stop'),
  set: (key: string, value: unknown) => call<void>('set_setting', { key, value }),
  runProbe: () => call<void>('run_probe'),
  discord: () => call<DiscordInstall[]>('get_discord'),
  restartDiscord: (name: string) => call<void>('restart_discord', { name }),
  restoreProxy: () => call<void>('restore_proxy'),
  openLogs: () => call<void>('open_logs'),
  openUrl: (url: string) => call<void>('open_url', { url }),
  setTitleBar: (dark: boolean) => call<void>('set_title_bar', { dark }),
  warp: () => call<Warp>('get_warp'),
  setWarp: (on: boolean) => call<Warp>('set_warp', { on }),
  quit: () => call<void>('quit'),
  checkUpdate: () => call<void>('check_update'),
  installUpdate: () => call<void>('install_update'),
  testSite: (site: string) => call<SiteTest>('test_site', { site }),
  explainRoute: (site: string) => call<Route>('explain_route', { site }),
  appCoverage: () => call<AppCoverage[]>('app_coverage'),
  doctor: () => call<Doctor>('doctor'),
  exportDoctor: (json: string) => call<string>('export_doctor', { json }),
  exportSettings: () => call<string>('export_settings'),
  bench: () => call<Bench>('bench'),
  cockpit: () => call<CockpitData>('cockpit'),
  cancelBench: () => call<void>('cancel_bench'),
  importSettings: (json: string) => call<ImportReport>('import_settings', { json }),
  diagnostics: () => call<string>('diagnostics'),
  measureDns: () => call<void>('measure_dns'),
  cancelDnsMeasure: () => call<void>('cancel_dns_measure'),
  checkResolver: (url: string) => call<string>('check_resolver', { url }),
};

/** The backend's state, read every `ms`; `refresh` reads it now. */
export function useGecit(ms = 1000) {
  const [state, setState] = useState<GecitState | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const refresh = useCallback(async () => {
    try {
      setState(await api.state());
      setFailed(null);
    } catch (e) {
      setFailed(String(e));
    }
  }, []);
  useEffect(() => {
    void refresh();
    const id = window.setInterval(refresh, ms);
    return () => window.clearInterval(id);
  }, [refresh, ms]);
  return { state, failed, refresh };
}

// ---- A stand-in backend for the dev server in a plain browser ----

const now = Date.now();
const mockState: GecitState = {
  version: '0.10.7',
  platform: 'windows',
  running: true,
  port: 10801,
  error: null,
  proxy_on: true,
  strategy: 'tlsrec-sni',
  auto_strategy: true,
  system_proxy: true,
  doh: true,
  https_upgrade: true,
  route_all: true,
  gaming_safe: false,
  onboarded: true,
  autostart: false,
  close_to_tray: true,
  auto_update: true,
  restart_discord_at_start: true,
  update: { status: 'idle', latest: '0.10.8', page: 'https://github.com/emirhankiziloglu/trustdpi/releases/latest', progress: null, error: null, checked_at: now - 60_000, can_install: true, verification: 'checksum' },
  language: 'tr',
  theme: 'system',
  domains: ['discord.com', 'discordapp.com', 'discordapp.net', 'discord.gg', 'discord.media', 'discordcdn.com', 'roblox.com', 'rbxcdn.com', 'wattpad.com'],
  excluded: ['isbank.com.tr'],
  discord_restarted_at: now - 300_000,
  network_changed_at: now - 90_000,
  default_domains: ['discord.com', 'discordapp.com', 'discordapp.net', 'discord.gg', 'discord.media', 'discordcdn.com', 'discord.dev', 'discord.new', 'discord.gift', 'discordstatus.com', 'dis.gd', 'roblox.com', 'rbxcdn.com', 'rbx.com', 'wattpad.com'],
  pac_url: 'http://127.0.0.1:10801/gecit.pac?v=f5c1be20',
  stats: { total: 128, failed: 0, discord_seen: now - 4_000 },
  networks: {
    current: '3f9a1c07b2e4',
    list: [
      { id: '3f9a1c07b2e4', name: 'Ev', good: 'tlsrec-sni', good_at: now - 120_000, blocked: true, seen_at: now - 5_000 },
      { id: 'a81d55e0c93b', name: '', good: 'tcp-sni', good_at: now - 86_400_000 * 3, blocked: true, seen_at: now - 86_400_000 * 3 },
      { id: '0c4be2917fd6', name: 'Ofis', good: null, good_at: 0, blocked: false, seen_at: now - 86_400_000 * 9 },
    ],
  },
  dns: {
    resolvers: [
      { name: 'Cloudflare', url: 'https://1.1.1.1/dns-query', preset: true, active: true, median_ms: 31, p95_ms: 58, samples: 24, errors: 0, timeouts: 0, last: now - 3_000 },
      { name: 'Cloudflare (2)', url: 'https://1.0.0.1/dns-query', preset: true, active: true, median_ms: 34, p95_ms: 61, samples: 6, errors: 0, timeouts: 0, last: now - 60_000 },
      { name: 'Google', url: 'https://8.8.8.8/resolve', preset: true, active: true, median_ms: 88, p95_ms: 140, samples: 6, errors: 1, timeouts: 1, last: now - 60_000 },
      { name: 'AdGuard', url: 'https://94.140.14.14/resolve', preset: true, active: false, median_ms: null, p95_ms: null, samples: 0, errors: 0, timeouts: 0, last: 0 },
      { name: 'NextDNS', url: 'https://dns.nextdns.io/dns-query', preset: true, active: false, median_ms: null, p95_ms: null, samples: 0, errors: 0, timeouts: 0, last: 0 },
    ],
    first: 'Cloudflare',
    reason: 'fastest without errors (median 31 ms)',
    system_fallback: true,
    system_fallbacks: 0,
    measuring: false,
  },
  probe: {
    running: false,
    at: now - 120_000,
    blocked: true,
    best: 'tlsrec-sni',
    unresolved: [],
    rows: (['none', ...BYPASSES] as Strategy[]).map((strategy) => ({
      strategy,
      results: ['discord.com', 'gateway.discord.gg', 'cdn.discordapp.com'].map((host, i) =>
        strategy === 'none' || strategy === 'tcp-sni'
          ? { host, outcome: 'blocked' as const, ms: null }
          : { host, outcome: 'ok' as const, ms: 56 + i * 3 + (strategy === 'tlsrec-multi' ? 9 : 0) },
      ),
    })),
  },
};

function mockRoute(site: string): Route {
  const host = site.toLowerCase().replace(/^https?:\/\//, '').split('/')[0];
  const under = (d: string) => host === d || host.endsWith(`.${d}`);
  const exc = mockState.excluded.find(under);
  if (!host.includes('.')) return { host, via: 'direct', rule: 'local', matched: null };
  if (mockState.gaming_safe && under('steampowered.com')) return { host, via: 'direct', rule: 'gaming_safe', matched: 'steampowered.com' };
  if (exc) return { host, via: 'direct', rule: 'exception', matched: exc };
  if (mockState.route_all) return { host, via: 'trustdpi', rule: 'all_sites', matched: null };
  const listed = mockState.domains.find(under);
  if (listed) return { host, via: 'trustdpi', rule: 'listed', matched: listed };
  return { host, via: 'direct', rule: 'not_listed', matched: null };
}

async function mock<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  switch (cmd) {
    case 'get_state':
      return structuredClone(mockState) as T;
    case 'start':
      mockState.running = true;
      break;
    case 'stop':
      mockState.running = false;
      break;
    case 'set_setting': {
      const { key, value } = args as { key: keyof GecitState; value: never };
      (mockState as unknown as Record<string, unknown>)[key] = value;
      break;
    }
    case 'check_update':
      mockState.update = { ...mockState.update, status: 'idle', checked_at: Date.now() };
      break;
    case 'install_update': {
      let p = 0;
      mockState.update = { ...mockState.update, status: 'downloading', progress: 0 };
      const id = window.setInterval(() => {
        p += 0.1;
        mockState.update = p >= 1 ? { ...mockState.update, status: 'installing', progress: null } : { ...mockState.update, progress: p };
        if (p >= 1) window.clearInterval(id);
      }, 300);
      break;
    }
    case 'get_warp':
      return { installed: true, connected: false, state: 'Disconnected', reason: 'Manual Disconnection' } as T;
    case 'test_site': {
      const site = String((args as { site: string }).site).toLowerCase();
      await new Promise((r) => window.setTimeout(r, 900));
      const blocked = /discord|roblox|wattpad|temizmama/.test(site);
      return {
        host: site.replace(/^https?:\/\//, '').split('/')[0],
        resolved: !site.includes('yok'),
        direct: blocked ? 'blocked' : 'ok',
        works: site.includes('ip') ? [] : [['tlsrec-sni', 58], ['tlsrec-sni-one-segment', 61]],
        current_works: !site.includes('ip'),
        routed: !mockState.excluded.some((d) => site.endsWith(d)),
        excluded: mockState.excluded.some((d) => site.endsWith(d)),
        route: mockRoute(site),
      } as T;
    }
    case 'explain_route':
      return mockRoute(String((args as { site: string }).site)) as T;
    case 'doctor': {
      await new Promise((r) => window.setTimeout(r, 1200));
      const apps = await mock<AppCoverage[]>('app_coverage');
      return {
        version: '0.11.0',
        platform: 'windows',
        at: Date.now(),
        steps: [
          { id: 'listener', status: 'ok', ms: 1, detail: '127.0.0.1:10801' },
          { id: 'system_proxy', status: 'ok', ms: null, detail: 'the PAC file is in use' },
          { id: 'resolver', status: 'ok', ms: 120, detail: 'DoH answered (114 ms) · Cloudflare first · system DNS: a block page (Türk Telekom)' },
          { id: 'tcp_tls', status: 'ok', ms: 230, detail: 'blocked directly; tlsrec-sni (in use) gets through' },
          { id: 'provider', status: 'ok', ms: 700, detail: 'TTNET - TTNet A.S., TR (AS47331) · WARP off' },
        ],
        conflicts: [
          { id: 'stale_proxy', status: 'ok', ms: null, detail: '' },
          { id: 'foreign_proxy', status: 'warn', ms: null, detail: 'a manual proxy on this computer (port 1080)' },
          { id: 'port', status: 'ok', ms: null, detail: '127.0.0.1:10801 is TRustDPI’s' },
          { id: 'packet_tool', status: 'ok', ms: null, detail: '' },
          { id: 'captive_portal', status: 'ok', ms: 48, detail: '' },
        ],
        apps,
        warp: false,
        report: (await mock<string>('diagnostics')) as string,
      } as T;
    }
    case 'cockpit': {
      const samples = Array.from({ length: 120 }, (_, i) => ({
        at: now - (120 - i) * 5000,
        down: Math.round(60_000 + 50_000 * Math.sin(i / 9) ** 2 + (i % 17 === 0 ? 900_000 : 0)),
        up: Math.round(8_000 + 4_000 * Math.cos(i / 7) ** 2),
        active: 14,
        started: 3,
        failed: i === 80 ? 1 : 0,
      }));
      return { interval_s: 5, samples, active: 14, down_total: 48_300_000, up_total: 3_100_000, started_total: 412, failed_total: 2 } as T;
    }
    case 'bench': {
      await new Promise((r) => window.setTimeout(r, 2500));
      const route = (setup: number, kbps: number) => ({ ok: 5, failed: 0, setup_median_ms: setup, setup_p95_ms: setup + 40, throughput_median_kbps: kbps, bytes: 2_500_000, errors: [] });
      return {
        server: 'https://speed.cloudflare.com/__down',
        bytes_per_download: 500_000,
        samples: 5,
        direct: route(92, 6100),
        trustdpi: route(104, 5900),
        bytes_used: 5_000_000,
        cancelled: false,
        limitations: ['one test server (Cloudflare), which isn’t blocked'],
      } as T;
    }
    case 'export_settings':
      return 'C:\\Users\\you\\Downloads\\trustdpi-settings-1765640000.json' as T;
    case 'import_settings':
      return { applied: ['route_all', 'gaming_safe'], refused: [], networks: 2 } as T;
    case 'export_doctor':
      return 'C:\\Users\\you\\Downloads\\trustdpi-doctor-1765640000.json' as T;
    case 'app_coverage':
      return [
        { id: 'chrome', name: 'Chrome', running: true, follows: 'yes', udp: false, game: false, active: true, route: mockRoute('www.google.com') },
        { id: 'discord', name: 'Discord', running: true, follows: 'at_start', udp: true, game: false, active: true, route: mockRoute('discord.com') },
        { id: 'steam', name: 'Steam', running: false, follows: 'partly', udp: true, game: true, active: true, route: mockRoute('store.steampowered.com') },
        { id: 'roblox', name: 'Roblox', running: false, follows: 'partly', udp: true, game: true, active: true, route: mockRoute('www.roblox.com') },
      ] as T;
    case 'diagnostics':
      await new Promise((r) => window.setTimeout(r, 1200));
      return `TRustDPI 0.10.5 diagnostics · 2026-12-12 15:48 UTC+03:00
System: Windows 11 25H2 (build 26200) · x86_64
Network: TTNET - TTNet A.S., TR (AS47331) · IPv4 · WARP off
TRustDPI: running · system proxy on · all sites · port 10801 · DoH on · HTTPS upgrade on
Method: tlsrec-sni (automatic) · exceptions: 0

DNS for discord.com:
  DoH: 162.159.136.232, 162.159.137.232 (30 ms)
  system DNS: 195.175.254.2: a block page (Türk Telekom)

Test (each way, Discord's three services):
  none                     discord.com blocked · gateway.discord.gg blocked · cdn.discordapp.com blocked
  tlsrec-sni               discord.com ok 56 ms · gateway.discord.gg ok 52 ms · cdn.discordapp.com ok 53 ms
  → blocked; works: tlsrec-sni
` as T;
    case 'get_discord':
      return [{ name: 'Discord', path: 'C:\\Users\\you\\AppData\\Local\\Discord', running: true, drover: false, before_gecit: true }] as T;
  }
  return undefined as T;
}
