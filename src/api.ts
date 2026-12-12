import { invoke } from '@tauri-apps/api/core';
import { useCallback, useEffect, useState } from 'react';

export type Strategy = 'none' | 'tlsrec-sni' | 'tlsrec-sni-one-segment' | 'tlsrec-multi' | 'tcp-sni';
export const BYPASSES: Strategy[] = ['tlsrec-sni', 'tlsrec-sni-one-segment', 'tlsrec-multi', 'tcp-sni'];

export interface HostStat {
  host: string;
  connections: number;
  up: number;
  down: number;
  /** Connections asked for over HTTP and fetched over HTTPS. */
  upgraded: number;
  last: number;
}

export interface ProbeResult {
  host: string;
  outcome: 'ok' | 'blocked' | 'offline';
  ms: number | null;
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
  autostart: boolean;
  close_to_tray: boolean;
  auto_update: boolean;
  /** At sign-in, restart a Discord that started before Geçit. */
  restart_discord_at_start: boolean;
  update: UpdateInfo;
  language: 'tr' | 'en' | 'ru' | 'es';
  theme: 'system' | 'light' | 'dark';
  domains: string[];
  /** Sites that never go through Geçit. */
  excluded: string[];
  default_domains: string[];
  pac_url: string;
  /** When Discord was last started through Geçit (ms), if it was. */
  discord_restarted_at: number | null;
  /** When the network last changed (the methods were tested again then). */
  network_changed_at: number | null;
  stats: { total: number; active: number; failed: number; up: number; down: number; hosts: HostStat[] };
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

/** One site tried every way ("Site açılmıyor mu?"). */
export interface SiteTest {
  host: string;
  resolved: boolean;
  direct: 'ok' | 'blocked' | 'offline';
  /** Ways that got an answer, fastest first: [strategy, ms]. */
  works: [Strategy, number][];
  current_works: boolean;
  /** Goes through Geçit as things are set. */
  routed: boolean;
  excluded: boolean;
}

export interface DiscordInstall {
  name: string;
  path: string;
  running: boolean;
  drover: boolean;
  /** Running since before Geçit, not through it: can't get past the block. */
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
  diagnostics: () => call<string>('diagnostics'),
};

/** Discord's domains (as in the preset): traffic to them is Discord's. */
export const DISCORD_DOMAINS = ['discord.com', 'discordapp.com', 'discordapp.net', 'discord.gg', 'discord.media', 'discordcdn.com', 'discord.dev', 'discord.new', 'discord.gift', 'discordstatus.com', 'dis.gd'];

/** The last time Discord traffic went through Geçit (ms), if it did. */
export function lastDiscordTraffic(hosts: HostStat[]): number | null {
  const times = hosts
    .filter((h) => {
      const name = h.host.replace(/:\d+$/, '');
      return DISCORD_DOMAINS.some((d) => name === d || name.endsWith(`.${d}`));
    })
    .map((h) => h.last);
  return times.length ? Math.max(...times) : null;
}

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
  version: '0.10.5',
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
  autostart: false,
  close_to_tray: true,
  auto_update: true,
  restart_discord_at_start: true,
  update: { status: 'idle', latest: '0.10.6', page: 'https://github.com/emirhankiziloglu/gecit/releases/latest', progress: null, error: null, checked_at: now - 60_000, can_install: true },
  language: 'tr',
  theme: 'system',
  domains: ['discord.com', 'discordapp.com', 'discordapp.net', 'discord.gg', 'discord.media', 'discordcdn.com', 'roblox.com', 'rbxcdn.com', 'wattpad.com'],
  excluded: ['isbank.com.tr'],
  discord_restarted_at: now - 300_000,
  network_changed_at: now - 90_000,
  default_domains: ['discord.com', 'discordapp.com', 'discordapp.net', 'discord.gg', 'discord.media', 'discordcdn.com', 'discord.dev', 'discord.new', 'discord.gift', 'discordstatus.com', 'dis.gd', 'roblox.com', 'rbxcdn.com', 'rbx.com', 'wattpad.com'],
  pac_url: 'http://127.0.0.1:10801/gecit.pac?v=f5c1be20',
  stats: {
    total: 128,
    active: 9,
    failed: 0,
    up: 1_840_000,
    down: 48_300_000,
    hosts: [
      { host: 'dl.google.com:80', connections: 8, up: 9_000, down: 1_520_000_000, upgraded: 8, last: now - 2_000 },
      { host: 'gateway.discord.gg', connections: 2, up: 210_000, down: 9_800_000, upgraded: 0, last: now - 4_000 },
      { host: 'cdn.discordapp.com', connections: 61, up: 380_000, down: 31_200_000, upgraded: 0, last: now - 9_000 },
      { host: 'discord.com', connections: 44, up: 1_120_000, down: 5_100_000, upgraded: 0, last: now - 15_000 },
      { host: 'media.discordapp.net', connections: 19, up: 120_000, down: 2_150_000, upgraded: 0, last: now - 62_000 },
      { host: 'discord:80', connections: 2, up: 10_000, down: 50_000, upgraded: 0, last: now - 600_000 },
    ],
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
      } as T;
    }
    case 'diagnostics':
      await new Promise((r) => window.setTimeout(r, 1200));
      return `Geçit 0.10.5 diagnostics · 2026-12-12 15:48 UTC+03:00
System: Windows 11 25H2 (build 26200) · x86_64
Network: TTNET - TTNet A.S., TR (AS47331) · IPv4 · WARP off
Geçit: running · system proxy on · all sites · port 10801 · DoH on · HTTPS upgrade on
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
