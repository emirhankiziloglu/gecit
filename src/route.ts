import type { Route } from './api';
import type { useT } from './i18n';

type T = ReturnType<typeof useT>;

/** Where the traffic goes, in a few words. */
export function routeVia(r: Route, t: T): string {
  if (r.via === 'trustdpi') return t('TRustDPI’dan geçer', 'Goes through TRustDPI');
  if (r.via === 'blocked') return t('Engellenir', 'Refused');
  return t('Doğrudan bağlanır', 'Connects directly');
}

/** The rule that decided it ("Why this route?"). */
export function routeReason(r: Route, t: T): string {
  const m = r.matched ?? '';
  switch (r.rule) {
    case 'local':
      return t('yerel bir ad ya da adres', 'a local name or address');
    case 'hosts_blocked':
      return t('hosts dosyası engelliyor (0.0.0.0)', 'the hosts file blocks it (0.0.0.0)');
    case 'gaming_safe':
      return t('Oyun güvenli modu açık, bu bir oyun servisi ({m})', 'Gaming Safe Mode is on and this is a game service ({m})', { m });
    case 'exception':
      return t('“{m}” istisnası', 'the “{m}” exception', { m });
    case 'all_sites':
      return t('her site TRustDPI’dan geçiyor', 'every site goes through TRustDPI');
    case 'listed':
      return t('listende ({m})', 'it’s on your list ({m})', { m });
    case 'http_upgrade':
      return t('şifresiz http:// adresi, HTTPS’e yükseltilir', 'an unencrypted http:// address, upgraded to HTTPS');
    default:
      return t('listende değil', 'it’s not on your list');
  }
}
