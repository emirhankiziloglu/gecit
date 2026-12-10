import { createContext, useContext } from 'react';
import type { Strategy } from './api';
import es from './locales/es';
import ru from './locales/ru';

// Turkish and English are written next to each other where they're used:
// t('Türkçe', 'English'). Russian and Spanish come from src/locales, keyed
// by the English text; a missing entry shows the English.

export type Lang = 'tr' | 'en' | 'ru' | 'es';

export const LANGUAGES: { code: Lang; name: string }[] = [
  { code: 'tr', name: 'Türkçe' },
  { code: 'en', name: 'English' },
  { code: 'ru', name: 'Русский' },
  { code: 'es', name: 'Español' },
];

const DICTIONARIES: Record<'ru' | 'es', Record<string, string>> = { ru, es };

export const LangContext = createContext<Lang>('tr');

type Vars = Record<string, string | number>;

/** The text in `lang`, with `{name}` placeholders filled from `vars`. */
export function translate(lang: Lang, tr: string, en: string, vars?: Vars): string {
  const text = lang === 'tr' ? tr : lang === 'en' ? en : (DICTIONARIES[lang][en] ?? en);
  return vars ? text.replace(/\{(\w+)\}/g, (m, k: string) => (k in vars ? String(vars[k]) : m)) : text;
}

/** `t('Türkçe', 'English', { name: … })`: the text in the interface's language. */
export function useT() {
  const lang = useContext(LangContext);
  return (tr: string, en: string, vars?: Vars) => translate(lang, tr, en, vars);
}

export function useLang() {
  return useContext(LangContext);
}

const STRATEGIES: Record<Strategy, { tr: [string, string]; en: [string, string] }> = {
  'tlsrec-sni': {
    tr: ['TLS kaydını böl', 'ClientHello, sunucu adının ilk harfinden sonra iki TLS kaydına bölünür ve her kayıt ayrı bir paketle gider.'],
    en: ['Split the TLS record', 'The ClientHello is split into two TLS records right after the first letter of the server name, and each record goes in its own packet.'],
  },
  'tlsrec-sni-one-segment': {
    tr: ['TLS kaydını böl, tek paket', 'Aynı iki TLS kaydı tek pakette gider.'],
    en: ['Split the TLS record, one packet', 'The same two TLS records, sent in a single packet.'],
  },
  'tlsrec-multi': {
    tr: ['TLS kaydını dörde böl', 'Sunucu adı ortadan da bölünür. Daha sıkı filtreler için.'],
    en: ['Split the TLS record in four', 'The server name is also split in the middle, for stricter filters.'],
  },
  'tcp-sni': {
    tr: ['TCP paketini böl', 'Tek bir TLS kaydı, sunucu adının olduğu yerden iki TCP paketine bölünür.'],
    en: ['Split the TCP packet', 'A single TLS record, split into two TCP packets at the server name.'],
  },
  none: {
    tr: ['Doğrudan', 'Hiçbir değişiklik yapılmaz.'],
    en: ['Direct', 'Nothing is changed.'],
  },
};

export function strategyText(s: Strategy, lang: Lang): { name: string; desc: string } {
  const { tr, en } = STRATEGIES[s];
  return { name: translate(lang, tr[0], en[0]), desc: translate(lang, tr[1], en[1]) };
}

const LOCALES: Record<Lang, string> = { tr: 'tr-TR', en: 'en-US', ru: 'ru-RU', es: 'es-ES' };

export function formatBytes(n: number): string {
  if (n >= 1 << 30) return `${(n / (1 << 30)).toFixed(1)} GB`;
  if (n >= 1 << 20) return `${(n / (1 << 20)).toFixed(1)} MB`;
  if (n >= 1 << 10) return `${Math.round(n / 1024)} KB`;
  return `${n} B`;
}

export function formatAgo(ms: number, lang: Lang, now = Date.now()): string {
  const s = Math.max(0, Math.round((now - ms) / 1000));
  if (s < 10) return translate(lang, 'şimdi', 'just now');
  try {
    const rtf = new Intl.RelativeTimeFormat(LOCALES[lang], { numeric: 'always', style: 'short' });
    if (s < 60) return rtf.format(-s, 'second');
    const m = Math.round(s / 60);
    if (m < 60) return rtf.format(-m, 'minute');
    return rtf.format(-Math.round(m / 60), 'hour');
  } catch {
    return `${s}s`;
  }
}

export function formatNumber(n: number, lang: Lang): string {
  return n.toLocaleString(LOCALES[lang]);
}
