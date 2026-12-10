import ContentCopyRounded from '@mui/icons-material/ContentCopyRounded';
import ErrorOutlineRounded from '@mui/icons-material/ErrorOutlineRounded';
import LanRounded from '@mui/icons-material/LanRounded';
import SwapVertRounded from '@mui/icons-material/SwapVertRounded';
import {
  Alert,
  Box,
  Button,
  Card,
  CircularProgress,
  Grid,
  IconButton,
  Link,
  Stack,
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableRow,
  Tooltip,
  Typography,
} from '@mui/material';
import { useState } from 'react';
import { api } from '../api';
import type { PageProps } from '../App';
import { useNotify } from '../App';
import { formatAgo, formatBytes, formatNumber, strategyText, useLang, useT } from '../i18n';
import { Metric, PageHeader, Section, StatusBadge } from '../kit';
import WarpCard from '../WarpCard';

const HOST_NAMES: Record<string, { tr: string; en: string }> = {
  'discord.com': { tr: 'Discord API ve web', en: 'Discord API and web' },
  'gateway.discord.gg': { tr: 'Anlık mesajlar (gateway)', en: 'Live messages (gateway)' },
  'cdn.discordapp.com': { tr: 'Resim ve dosyalar (CDN)', en: 'Pictures and files (CDN)' },
};

function KeyValue({ label, children, last }: { label: string; children: React.ReactNode; last?: boolean }) {
  return (
    <Stack
      direction="row"
      sx={{ justifyContent: 'space-between', alignItems: 'center', gap: 2, py: 1.25, borderBottom: last ? 'none' : '1px solid', borderColor: 'line.main' }}
    >
      <Typography sx={{ color: 'text.secondary' }}>{label}</Typography>
      <Box sx={{ textAlign: 'right', minWidth: 0 }}>{children}</Box>
    </Stack>
  );
}

export default function Dashboard({ state, refresh, go }: PageProps) {
  const t = useT();
  const lang = useLang();
  const notify = useNotify();
  const [busy, setBusy] = useState(false);
  const { probe, stats } = state;

  const toggle = async () => {
    setBusy(true);
    try {
      if (state.running) await api.stop();
      else await api.start();
    } catch (e) {
      notify(String(e), 'error');
    }
    await refresh();
    setBusy(false);
  };

  const copy = async (text: string) => {
    await navigator.clipboard.writeText(text);
    notify(t('Kopyalandı', 'Copied'));
  };

  const testNow = async () => {
    await api.runProbe();
    await refresh();
  };

  const via = probe.rows.find((r) => r.strategy === state.strategy);
  const direct = probe.rows.find((r) => r.strategy === 'none');
  const reachable = via ? via.results.every((r) => r.outcome === 'ok') : null;

  return (
    <>
      <PageHeader
        title={t('Panel', 'Dashboard')}
        subtitle={
          state.running
            ? state.route_all
              ? t('Her site Geçit’ten geçiyor; engelli olanlar açılıyor, diğerleri eskisi gibi çalışıyor.', 'Every site goes through Geçit: blocked ones open, the rest work as before.')
              : t('Discord ve listedeki siteler Geçit’ten geçiyor, diğer trafiğe dokunulmuyor.', 'Discord and the sites on your list go through Geçit. Everything else connects directly.')
            : t('Geçit durduruldu: engelli siteler açılmaz.', 'Geçit is stopped: blocked sites won’t open.')
        }
        actions={
          <Button
            variant={state.running ? 'outlined' : 'contained'}
            onClick={toggle}
            disabled={busy}
            startIcon={busy ? <CircularProgress size={16} color="inherit" /> : undefined}
            sx={{ minWidth: 120 }}
          >
            {state.running ? t('Durdur', 'Stop') : t('Başlat', 'Start')}
          </Button>
        }
      />

      {state.error && (
        <Alert severity="error" sx={{ mb: 3 }}>
          {t('Proxy başlatılamadı', "Couldn't start the proxy")} ({state.error}).{' '}
          {t('Portu başka bir program kullanıyor olabilir. Ayarlar’dan değiştirebilirsin.', 'Another program may be using the port. You can change it in Settings.')}
        </Alert>
      )}

      <Grid container spacing={3} sx={{ mb: 3 }}>
        <Grid size={{ xs: 12, md: 6 }}>
          <Section title={t('Durum', 'Status')}>
            <KeyValue label={t('Geçit', 'Geçit')}>
              {state.error ? (
                <StatusBadge status="danger">{t('Başlatılamadı', "Couldn't start")}</StatusBadge>
              ) : state.running ? (
                <StatusBadge status="success">{t('Çalışıyor', 'Running')}</StatusBadge>
              ) : (
                <StatusBadge status="neutral">{t('Durduruldu', 'Stopped')}</StatusBadge>
              )}
            </KeyValue>
            <KeyValue label={t('Proxy adresi', 'Proxy address')}>
              <Stack direction="row" sx={{ alignItems: 'center', gap: 0.5 }}>
                <Typography className="tabular-nums selectable" sx={{ fontWeight: 600 }}>
                  127.0.0.1:{state.port}
                </Typography>
                <Tooltip title={t('Kopyala', 'Copy')}>
                  <IconButton size="small" aria-label={t('Proxy adresini kopyala', 'Copy proxy address')} onClick={() => copy(`127.0.0.1:${state.port}`)}>
                    <ContentCopyRounded sx={{ fontSize: 16 }} />
                  </IconButton>
                </Tooltip>
              </Stack>
            </KeyValue>
            <KeyValue label={t('Sistem proxy ayarı', 'System proxy setting')}>
              {state.proxy_on ? (
                <StatusBadge status="success">{state.route_all ? t('Tüm siteler için açık', 'On for every site') : t('Listedeki siteler için açık', 'On for listed sites')}</StatusBadge>
              ) : (
                <Link component="button" onClick={() => go('settings')} sx={{ fontWeight: 600 }}>
                  {t('Kapalı — aç', 'Off — turn on')}
                </Link>
              )}
            </KeyValue>
            <KeyValue label={t('Yöntem', 'Method')}>
              <Link component="button" onClick={() => go('method')} color="inherit" sx={{ fontWeight: 600 }}>
                {strategyText(state.strategy, lang).name}
              </Link>
              {state.auto_strategy && (
                <Typography variant="body2" sx={{ color: 'text.secondary' }}>
                  {t('her açılışta otomatik seçilir', 'picked automatically at every start')}
                </Typography>
              )}
            </KeyValue>
            <KeyValue label={t('Şifreli DNS', 'Encrypted DNS')}>
              <Typography sx={{ fontWeight: 600 }}>{state.doh ? t('Açık', 'On') : t('Kapalı', 'Off')}</Typography>
            </KeyValue>
            <KeyValue label={t('HTTP → HTTPS yükseltme', 'HTTP → HTTPS upgrade')} last>
              <Typography sx={{ fontWeight: 600 }}>{state.https_upgrade ? t('Açık', 'On') : t('Kapalı', 'Off')}</Typography>
            </KeyValue>
          </Section>
        </Grid>

        <Grid size={{ xs: 12, md: 6 }}>
          <Section
            title={t('Discord erişimi', 'Discord access')}
            description={
              probe.at
                ? `${t('Son test', 'Last test')}: ${formatAgo(probe.at, lang)}`
                : t('Henüz test edilmedi', 'Not tested yet')
            }
            action={
              <Button size="small" variant="outlined" onClick={testNow} disabled={probe.running} startIcon={probe.running ? <CircularProgress size={14} color="inherit" /> : undefined}>
                {probe.running ? t('Test ediliyor', 'Testing') : t('Test et', 'Test')}
              </Button>
            }
          >
            {probe.rows.length === 0 ? (
              <Typography sx={{ color: 'text.secondary', py: 2 }}>
                {probe.running ? t('Discord’un üç servisi deneniyor…', 'Trying Discord’s three services…') : t('Test et’e bas, yaklaşık bir saniye sürer.', 'Press Test. It takes about a second.')}
              </Typography>
            ) : (
              <>
                {(via ?? direct)?.results.map((r, i, all) => {
                  const d = direct?.results.find((x) => x.host === r.host);
                  const name = HOST_NAMES[r.host];
                  return (
                    <Stack
                      key={r.host}
                      direction="row"
                      sx={{ alignItems: 'center', justifyContent: 'space-between', gap: 2, py: 1.25, borderBottom: i === all.length - 1 ? 'none' : '1px solid', borderColor: 'line.main' }}
                    >
                      <Box sx={{ minWidth: 0 }}>
                        <Typography sx={{ fontWeight: 600 }}>{name ? t(name.tr, name.en) : r.host}</Typography>
                        <Typography variant="body2" sx={{ color: 'text.secondary' }}>
                          {r.host}
                          {d && ` · ${t('doğrudan', 'direct')}: ${d.outcome === 'ok' ? t('açık', 'open') : d.outcome === 'blocked' ? t('engelli', 'blocked') : t('bağlantı yok', 'no connection')}`}
                        </Typography>
                      </Box>
                      {r.outcome === 'ok' ? (
                        <StatusBadge status="success">{`${t('Erişilebilir', 'Reachable')} · ${r.ms} ms`}</StatusBadge>
                      ) : r.outcome === 'blocked' ? (
                        <StatusBadge status="danger">{t('Engelli', 'Blocked')}</StatusBadge>
                      ) : (
                        <StatusBadge status="pending">{t('Bağlantı yok', 'No connection')}</StatusBadge>
                      )}
                    </Stack>
                  );
                })}
                {reachable === false && (
                  <Alert severity="warning" sx={{ mt: 2 }} action={<Button size="small" color="inherit" onClick={() => go('method')}>{t('Yöntemler', 'Methods')}</Button>}>
                    {probe.best
                      ? t('Seçili yöntem işe yaramıyor ama başka bir yöntem çalışıyor.', 'The selected method doesn’t work, but another one does.')
                      : t('Hiçbir yöntem işe yaramadı. Servis sağlayıcın Discord’un adreslerini de engelliyor olabilir.', 'No method worked. Your ISP may be blocking Discord’s addresses as well.')}
                  </Alert>
                )}
              </>
            )}
          </Section>
        </Grid>
      </Grid>

      <WarpCard />

      <Stack direction="row" sx={{ gap: 3, mb: 3 }}>
        <Metric
          icon={<LanRounded />}
          label={t('Bağlantılar', 'Connections')}
          value={formatNumber(stats.total, lang)}
          hint={`${formatNumber(stats.active, lang)} ${t('şu an açık', 'open now')}`}
        />
        <Metric
          icon={<SwapVertRounded />}
          label={t('Aktarılan veri', 'Data transferred')}
          value={formatBytes(stats.down)}
          hint={`${formatBytes(stats.up)} ${t('gönderildi', 'sent')}`}
        />
        <Metric
          icon={<ErrorOutlineRounded />}
          label={t('Kurulamayan bağlantı', 'Failed connections')}
          value={formatNumber(stats.failed, lang)}
          hint={stats.failed > 0 ? t('ad çözülemedi ya da sunucu yanıt vermedi', 'name not found or no answer from the server') : t('sorun yok', 'none')}
        />
      </Stack>

      <Card>
        <Box sx={{ px: 3, pt: 3, pb: 2 }}>
          <Typography variant="h6">{t('Geçit’ten geçen siteler', 'Sites through Geçit')}</Typography>
          <Typography variant="body2" sx={{ color: 'text.secondary', mt: 0.25 }}>
            {t('Bu oturumda Geçit üzerinden açılan bağlantılar.', 'Connections opened through Geçit this session.')}
          </Typography>
        </Box>
        {stats.hosts.length === 0 ? (
          <Box sx={{ px: 3, pb: 4, pt: 2 }}>
            <Typography sx={{ fontWeight: 600 }}>{t('Henüz bağlantı yok', 'No connections yet')}</Typography>
            <Typography variant="body2" sx={{ color: 'text.secondary', mt: 0.5 }}>
              {state.running
                ? t('Tarayıcıda discord.com’u aç ya da Discord’u Uygulamalar’dan yeniden başlat.', 'Open discord.com in your browser, or restart Discord from Apps.')
                : t('Geçit’i başlatınca burada görünecek.', 'They’ll show up here once Geçit is running.')}
            </Typography>
          </Box>
        ) : (
          <Table size="small">
            <TableHead>
              <TableRow>
                <TableCell sx={{ pl: 3 }}>{t('Site', 'Site')}</TableCell>
                <TableCell align="right">{t('Bağlantı', 'Connections')}</TableCell>
                <TableCell align="right">{t('Alınan', 'Received')}</TableCell>
                <TableCell align="right">{t('Gönderilen', 'Sent')}</TableCell>
                <TableCell align="right" sx={{ pr: 3 }}>
                  {t('Son', 'Last')}
                </TableCell>
              </TableRow>
            </TableHead>
            <TableBody>
              {stats.hosts.slice(0, 12).map((h) => (
                <TableRow key={h.host} hover>
                  <TableCell sx={{ pl: 3, fontWeight: 500 }} className="selectable">
                    <Stack direction="row" sx={{ alignItems: 'center', gap: 1, flexWrap: 'wrap' }}>
                      {h.host}
                      {h.upgraded > 0 && (
                        <Tooltip title={t('http:// ile istendi, Geçit HTTPS ile indirdi. Servis sağlayıcı bunu yavaşlatamaz.', 'Requested over http://, downloaded by Geçit over HTTPS, so your ISP can’t throttle it.')}>
                          <span>
                            <StatusBadge status="info">{t('HTTPS’e yükseltildi', 'Upgraded to HTTPS')}</StatusBadge>
                          </span>
                        </Tooltip>
                      )}
                    </Stack>
                  </TableCell>
                  <TableCell align="right">{formatNumber(h.connections, lang)}</TableCell>
                  <TableCell align="right">{formatBytes(h.down)}</TableCell>
                  <TableCell align="right">{formatBytes(h.up)}</TableCell>
                  <TableCell align="right" sx={{ pr: 3, color: 'text.secondary' }}>
                    {formatAgo(h.last, lang)}
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        )}
      </Card>
    </>
  );
}
