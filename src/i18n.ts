import { createContext, useContext } from 'react';
import type { Strategy } from './api';

export type Lang = 'tr' | 'en';
export const LangContext = createContext<Lang>('tr');

/** `t('Türkçe', 'English')`: the text in the interface's language. */
export function useT() {
  const lang = useContext(LangContext);
  return (tr: string, en: string) => (lang === 'tr' ? tr : en);
}

export function useLang() {
  return useContext(LangContext);
}

export function strategyText(s: Strategy, lang: Lang): { name: string; desc: string } {
  const tr = lang === 'tr';
  switch (s) {
    case 'tlsrec-sni':
      return tr
        ? { name: 'TLS kaydını böl', desc: 'ClientHello, sunucu adının ilk harfinden sonra iki TLS kaydına bölünür; her kayıt ayrı paketle gider.' }
        : { name: 'Split the TLS record', desc: 'The ClientHello is cut into two TLS records after the server name’s first letter, each sent in its own packet.' };
    case 'tlsrec-sni-one-segment':
      return tr
        ? { name: 'TLS kaydını böl, tek paket', desc: 'Aynı iki TLS kaydı tek pakette gönderilir.' }
        : { name: 'Split the TLS record, one packet', desc: 'The same two TLS records, sent in one packet.' };
    case 'tlsrec-multi':
      return tr
        ? { name: 'TLS kaydını dörde böl', desc: 'Sunucu adı ortadan da bölünür; daha sıkı filtreler için.' }
        : { name: 'Split the TLS record in four', desc: 'The server name is cut in the middle too, for stricter filters.' };
    case 'tcp-sni':
      return tr
        ? { name: 'TCP paketini böl', desc: 'Tek TLS kaydı, sunucu adında iki TCP paketine bölünür.' }
        : { name: 'Split the TCP packet', desc: 'One TLS record, sent as two TCP packets cut at the server name.' };
    case 'none':
      return tr ? { name: 'Doğrudan', desc: 'Hiçbir değişiklik yapılmaz.' } : { name: 'Direct', desc: 'Nothing is changed.' };
  }
}

export function formatBytes(n: number): string {
  if (n >= 1 << 30) return `${(n / (1 << 30)).toFixed(1)} GB`;
  if (n >= 1 << 20) return `${(n / (1 << 20)).toFixed(1)} MB`;
  if (n >= 1 << 10) return `${Math.round(n / 1024)} KB`;
  return `${n} B`;
}

export function formatAgo(ms: number, lang: Lang, now = Date.now()): string {
  const s = Math.max(0, Math.round((now - ms) / 1000));
  const tr = lang === 'tr';
  if (s < 10) return tr ? 'şimdi' : 'just now';
  if (s < 60) return tr ? `${s} sn önce` : `${s}s ago`;
  const m = Math.round(s / 60);
  if (m < 60) return tr ? `${m} dk önce` : `${m} min ago`;
  const h = Math.round(m / 60);
  return tr ? `${h} sa önce` : `${h} h ago`;
}

export function formatNumber(n: number, lang: Lang): string {
  return n.toLocaleString(lang === 'tr' ? 'tr-TR' : 'en-US');
}
