import { Box, Card, CardContent, Stack, Tooltip, Typography } from '@mui/material';
import { useEffect, useState } from 'react';
import { api, type CockpitData, type GecitState } from '../api';
import { useT } from '../i18n';

const bytes = (n: number) => (n >= 1e9 ? `${(n / 1e9).toFixed(2)} GB` : n >= 1e6 ? `${(n / 1e6).toFixed(1)} MB` : n >= 1e3 ? `${Math.round(n / 1e3)} kB` : `${n} B`);
const rate = (n: number) => `${bytes(n)}/s`;

function Tile({ label, value, sub, hint }: { label: string; value: string; sub?: string; hint?: string }) {
  return (
    <Box sx={{ minWidth: 0, p: 1.5, borderRadius: '12px', bgcolor: 'background.muted', border: '1px solid', borderColor: 'line.main' }}>
      <Typography variant="caption" sx={{ color: 'text.secondary', display: 'block' }}>
        {label}
      </Typography>
      <Tooltip title={hint ?? ''}>
        <Typography className="tabular-nums" sx={{ fontWeight: 700, fontSize: 18, whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>
          {value}
        </Typography>
      </Tooltip>
      {sub && (
        <Typography variant="caption" className="tabular-nums" sx={{ color: 'text.secondary', display: 'block', whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>
          {sub}
        </Typography>
      )}
    </Box>
  );
}

/** The live cockpit: totals only (no sites, no addresses), read from the
 * engine every 5 s while this page is shown; a static 15-minute chart. */
export default function Cockpit({ state }: { state: GecitState }) {
  const t = useT();
  const [data, setData] = useState<CockpitData | null>(null);
  const [warp, setWarp] = useState<boolean | null>(null);

  useEffect(() => {
    let live = true;
    const load = () => {
      if (document.visibilityState !== 'visible') return;
      api
        .cockpit()
        .then((d) => live && setData(d))
        .catch(() => live && setData(null));
    };
    load();
    api
      .warp()
      .then((w) => live && setWarp(w.installed ? w.connected : false))
      .catch(() => live && setWarp(null));
    const id = window.setInterval(load, 5000);
    document.addEventListener('visibilitychange', load);
    return () => {
      live = false;
      window.clearInterval(id);
      document.removeEventListener('visibilitychange', load);
    };
  }, []);

  const unknown = t('bilinmiyor', 'unknown');
  const samples = data?.samples ?? [];
  const last = samples[samples.length - 1];
  const failed15 = samples.reduce((a, s) => a + s.failed, 0);
  const started15 = samples.reduce((a, s) => a + s.started, 0);
  const first = state.dns.resolvers.find((r) => r.name === state.dns.first);
  const interval = data?.interval_s ?? 5;

  // The chart: bytes per second down (filled) and up (line), 15 minutes.
  const W = 600;
  const H = 84;
  const peak = Math.max(1, ...samples.map((s) => Math.max(s.down, s.up)));
  // The newest sample at the right edge, one step per interval (180 = 15 min).
  const x = (i: number) => W - ((samples.length - 1 - i) * W) / (180 - 1);
  const y = (v: number) => H - (v / peak) * (H - 6);
  const downPath = samples.length ? `M${x(0)},${H} ` + samples.map((s, i) => `L${x(i)},${y(s.down)}`).join(' ') + ` L${x(samples.length - 1)},${H} Z` : '';
  const upPath = samples.map((s, i) => `${i ? 'L' : 'M'}${x(i)},${y(s.up)}`).join(' ');

  return (
    <Card>
      <CardContent sx={{ p: 3, '&:last-child': { pb: 3 } }}>
        <Stack direction="row" sx={{ alignItems: 'baseline', justifyContent: 'space-between', gap: 2, flexWrap: 'wrap' }}>
          <Typography variant="h6">{t('Canlı durum', 'Live')}</Typography>
          <Typography variant="caption" sx={{ color: 'text.secondary' }}>
            {t('Yalnızca toplamlar; site ya da adres tutulmaz', 'Totals only; no sites or addresses are kept')}
          </Typography>
        </Stack>
        <Box sx={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(150px, 1fr))', gap: 1, mt: 1.5 }}>
          <Tile label={t('Açık bağlantı', 'Open connections')} value={data ? String(data.active) : unknown} />
          <Tile
            label={t('Şu an', 'Now')}
            value={last ? `↓ ${rate(last.down / interval)}` : unknown}
            sub={last ? `↑ ${rate(last.up / interval)}` : undefined}
            hint={t('Son {s} saniyenin ortalaması', 'Average over the last {s} seconds', { s: interval })}
          />
          <Tile
            label={t('Bu oturumda', 'This session')}
            value={data ? `↓ ${bytes(data.down_total)}` : unknown}
            sub={data ? `↑ ${bytes(data.up_total)}` : undefined}
            hint={t('TRustDPI başladığından beri', 'Since TRustDPI started')}
          />
          <Tile
            label={t('Hata (15 dk)', 'Failed (15 min)')}
            value={data ? `${failed15}/${started15}` : unknown}
            hint={t('Açılamayan / başlayan bağlantılar', 'Connections that failed / started')}
          />
          <Tile
            label={t('DNS medyan / p95', 'DNS median / p95')}
            value={!state.doh ? t('kapalı', 'off') : first?.median_ms != null ? `${first.median_ms} / ${first.p95_ms ?? '—'} ms` : unknown}
            hint={state.dns.first ?? undefined}
          />
          <Tile
            label={t('Yol', 'Routing')}
            value={state.route_all ? t('Tüm siteler', 'Every site') : t('Seçtiğim siteler', 'My sites')}
            hint={state.gaming_safe ? t('Oyun güvenli modu açık', 'Gaming Safe Mode on') : undefined}
          />
          <Tile label="WARP" value={warp === null ? unknown : warp ? t('Bağlı', 'Connected') : t('Kapalı', 'Off')} hint={t('Harici sağlayıcı', 'External provider')} />
        </Box>
        <Box sx={{ mt: 2 }}>
          <Box
            component="svg"
            viewBox={`0 0 ${W} ${H}`}
            preserveAspectRatio="none"
            role="img"
            aria-label={t('Son 15 dakikada indirilen ve gönderilen veri', 'Data down and up over the last 15 minutes')}
            sx={{ width: '100%', height: 84, display: 'block', borderBottom: '1px solid', borderColor: 'line.main' }}
          >
            {samples.length > 0 && (
              <>
                <Box component="path" d={downPath} sx={{ fill: 'currentColor', color: 'brand.main', opacity: 0.22 }} />
                <Box component="path" d={upPath} sx={{ fill: 'none', stroke: 'currentColor', color: 'text.secondary', strokeWidth: 1.5, vectorEffect: 'non-scaling-stroke' }} />
                {samples.map((s, i) => (s.failed > 0 ? <Box key={s.at} component="circle" cx={x(i)} cy={4} r={2.5} sx={{ fill: 'currentColor', color: 'error.main' }} /> : null))}
              </>
            )}
          </Box>
          <Stack direction="row" sx={{ justifyContent: 'space-between', mt: 0.5 }}>
            <Typography variant="caption" sx={{ color: 'text.secondary' }}>
              {t('15 dk önce', '15 min ago')}
            </Typography>
            <Typography variant="caption" sx={{ color: 'text.secondary' }}>
              {samples.length ? t('dolu: indirilen · çizgi: gönderilen · nokta: hata · en yüksek {peak}', 'filled: down · line: up · dot: failure · peak {peak}', { peak: rate(peak / interval) }) : t('İlk ölçüm 5 saniye içinde', 'First reading within 5 seconds')}
            </Typography>
            <Typography variant="caption" sx={{ color: 'text.secondary' }}>
              {t('şimdi', 'now')}
            </Typography>
          </Stack>
        </Box>
      </CardContent>
    </Card>
  );
}
