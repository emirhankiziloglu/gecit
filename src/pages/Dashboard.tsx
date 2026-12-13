import CheckCircleRounded from '@mui/icons-material/CheckCircleRounded';
import ErrorRounded from '@mui/icons-material/ErrorRounded';
import HelpRounded from '@mui/icons-material/HelpRounded';
import PauseCircleRounded from '@mui/icons-material/PauseCircleRounded';
import TravelExploreRounded from '@mui/icons-material/TravelExploreRounded';
import { Alert, Box, Button, Card, CardContent, CircularProgress, Stack, Typography } from '@mui/material';
import { useCallback, useEffect, useState, type ReactNode } from 'react';
import { api, type DiscordInstall } from '../api';
import type { PageProps } from '../App';
import { useNotify } from '../App';
import { formatAgo, strategyText, useLang, useT } from '../i18n';
import { IconBox, PageHeader, StatusBadge } from '../kit';
import DiagnosticsDialog from '../DiagnosticsDialog';
import Cockpit from './Cockpit';

const HOST_NAMES: Record<string, { tr: string; en: string }> = {
  'discord.com': { tr: 'Discord API ve web', en: 'Discord API and web' },
  'gateway.discord.gg': { tr: 'Anlık mesajlar', en: 'Live messages' },
  'cdn.discordapp.com': { tr: 'Resim ve dosyalar', en: 'Pictures and files' },
};

type Tone = 'success' | 'danger' | 'pending' | 'neutral';

const TONE_ICON: Record<Tone, ReactNode> = {
  success: <CheckCircleRounded />,
  danger: <ErrorRounded />,
  pending: <HelpRounded />,
  neutral: <PauseCircleRounded />,
};

export default function Dashboard({ state, refresh, go }: PageProps) {
  const t = useT();
  const lang = useLang();
  const notify = useNotify();
  const [busy, setBusy] = useState(false);
  const [report, setReport] = useState(false);
  const { probe, stats } = state;

  // A Discord opened before TRustDPI didn't read the proxy setting.
  const [early, setEarly] = useState<DiscordInstall[]>([]);
  const loadDiscord = useCallback(async () => {
    try {
      setEarly((await api.discord()).filter((d) => d.before_gecit));
    } catch {
      setEarly([]);
    }
  }, []);
  useEffect(() => {
    void loadDiscord();
    const id = window.setInterval(loadDiscord, 5000);
    return () => window.clearInterval(id);
  }, [loadDiscord]);
  const restartEarly = (name: string) =>
    run(async () => {
      await api.restartDiscord(name);
      notify(t('{name} TRustDPI ile açılıyor', '{name} is starting through TRustDPI', { name }));
      setEarly((e) => e.filter((d) => d.name !== name));
    });

  const run = async (f: () => Promise<unknown>) => {
    setBusy(true);
    try {
      await f();
    } catch (e) {
      notify(String(e), 'error');
    }
    await refresh();
    setBusy(false);
  };
  const testNow = () => run(() => api.runProbe());

  const via = probe.rows.find((r) => r.strategy === state.strategy);
  const reachable = via && via.results.length > 0 ? via.results.every((r) => r.outcome === 'ok') : null;
  const discordSeen = stats.discord_seen;
  const recent = discordSeen != null && Date.now() - discordSeen < 10 * 60_000;
  const routing = state.route_all ? t('Tüm siteler TRustDPI’dan geçiyor', 'Every site goes through TRustDPI') : t('Listedeki siteler TRustDPI’dan geçiyor', 'Listed sites go through TRustDPI');

  // The answer to "is it working?", and the one thing to do about it.
  let tone: Tone;
  let headline: string;
  let detail: string;
  let action: ReactNode = null;
  const primary = (label: string, onClick: () => void) => (
    <Button variant="contained" onClick={onClick} disabled={busy} startIcon={busy ? <CircularProgress size={16} color="inherit" /> : undefined}>
      {label}
    </Button>
  );
  if (state.error) {
    tone = 'danger';
    headline = t('TRustDPI başlatılamadı', 'TRustDPI couldn’t start');
    detail = t('Port {port} başka bir program tarafından kullanılıyor olabilir. Ayarlar’dan başka bir port seç.', 'Another program may be using port {port}. Pick another port in Settings.', { port: state.port });
    action = primary(t('Ayarlar’a git', 'Go to Settings'), () => go('settings'));
  } else if (!state.running) {
    tone = 'neutral';
    headline = t('TRustDPI durdu', 'TRustDPI is stopped');
    detail = t('İnternetin doğrudan bağlanıyor; engelli siteler açılmaz.', 'Your internet connects directly; blocked sites won’t open.');
    action = primary(t('Başlat', 'Start'), () => run(() => api.start()));
  } else if (state.system_proxy && !state.proxy_on) {
    tone = 'danger';
    headline = t('TRustDPI çalışıyor ama sistem proxy ayarı uygulanmadı', 'TRustDPI is running, but the system proxy setting isn’t applied');
    detail = t('Tarayıcılar ve Discord TRustDPI’ı kullanmıyor. Tekrar dene; olmazsa kayıtlara bak.', 'Browsers and Discord aren’t using TRustDPI. Try again; if it fails, check the logs.');
    action = primary(t('Tekrar dene', 'Try again'), () => run(() => api.start()));
  } else if (probe.running) {
    tone = 'pending';
    headline = t('Discord’a erişim deneniyor…', 'Checking access to Discord…');
    detail = routing;
  } else if (!probe.at) {
    tone = 'pending';
    headline = t('TRustDPI çalışıyor', 'TRustDPI is running');
    detail = `${routing} · ${t('Discord henüz test edilmedi', 'Discord not tested yet')}`;
    action = primary(t('Discord’u test et', 'Test Discord'), testNow);
  } else if (probe.blocked === false) {
    tone = 'success';
    headline = t('TRustDPI çalışıyor · Discord bu bağlantıda engelli değil', 'TRustDPI is running · Discord isn’t blocked here');
    detail = routing;
  } else if (reachable) {
    tone = 'success';
    headline = t('TRustDPI çalışıyor · Discord erişilebilir', 'TRustDPI is running · Discord is reachable');
    detail = routing;
  } else if (probe.best) {
    tone = 'danger';
    headline = t('Seçili yöntem Discord’a ulaşamıyor', 'The selected method can’t reach Discord');
    detail = t('“{method}” çalışıyor; ona geçmek bir tık.', '“{method}” works; switching takes one click.', { method: strategyText(probe.best, lang).name });
    action = primary(t('Çalışan yönteme geç', 'Switch to the working method'), () => run(() => api.set('strategy', probe.best)));
  } else {
    tone = 'danger';
    headline = t('Discord’a ulaşılamıyor', 'Discord can’t be reached');
    detail = t('Hiçbir yöntem işe yaramadı. Servis sağlayıcın adresleri de engelliyor olabilir; WARP deneyebilirsin.', 'No method worked. Your ISP may be blocking the addresses too; try WARP.');
    action = primary(t('WARP’a git', 'Go to WARP'), () => go('apps'));
  }


  return (
    <>
      <PageHeader title={t('Durum', 'Status')} />

      <Stack sx={{ gap: 3 }}>
        {/* The verdict, Discord's three services under it. */}
        <Card>
          <CardContent sx={{ p: 3, '&:last-child': { pb: 3 } }}>
            <Stack direction="row" sx={{ gap: 2, alignItems: 'center', flexWrap: 'wrap' }}>
              <Box
                sx={{
                  width: 48,
                  height: 48,
                  borderRadius: '14px',
                  display: 'grid',
                  placeItems: 'center',
                  flexShrink: 0,
                  color: tone === 'success' ? 'success.main' : tone === 'danger' ? 'error.main' : tone === 'pending' ? 'warning.main' : 'text.secondary',
                  bgcolor: 'background.muted',
                  '& svg': { fontSize: 28 },
                }}
                aria-hidden
              >
                {TONE_ICON[tone]}
              </Box>
              <Box sx={{ flex: 1, minWidth: 260 }}>
                <Typography variant="h5" component="p" sx={{ fontWeight: 750 }}>
                  {headline}
                </Typography>
                <Typography sx={{ color: 'text.secondary', mt: 0.5 }}>{detail}</Typography>
              </Box>
              <Stack direction="row" sx={{ gap: 1, alignItems: 'center' }}>
                {tone === 'danger' && state.running && (
                  <Button variant="text" onClick={() => setReport(true)}>
                    {t('Doktoru çalıştır', 'Run the doctor')}
                  </Button>
                )}
                {action}
                {state.running && !state.error && (
                  <Button variant="outlined" onClick={() => run(() => api.stop())} disabled={busy}>
                    {t('Durdur', 'Stop')}
                  </Button>
                )}
              </Stack>
            </Stack>

            {state.running && probe.rows.length > 0 && (
              <Box sx={{ mt: 2.5, borderTop: '1px solid', borderColor: 'line.main' }}>
                {(via ?? probe.rows[0]).results.map((r) => {
                  const name = HOST_NAMES[r.host];
                  return (
                    <Stack key={r.host} direction="row" sx={{ alignItems: 'center', gap: 2, py: 1.25, borderBottom: '1px solid', borderColor: 'line.main' }}>
                      <Typography sx={{ fontWeight: 600, minWidth: 0 }}>{name ? t(name.tr, name.en) : r.host}</Typography>
                      <Typography variant="body2" sx={{ color: 'text.secondary', flex: 1, minWidth: 0, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                        {r.host}
                      </Typography>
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
                <Stack direction="row" sx={{ alignItems: 'center', gap: 1.5, pt: 1.5, flexWrap: 'wrap' }}>
                  <Typography variant="body2" sx={{ color: 'text.secondary', flex: 1, minWidth: 220 }}>
                    {probe.at ? `${t('Son test', 'Last test')}: ${formatAgo(probe.at, lang)}` : ''}
                    {state.network_changed_at != null && Date.now() - state.network_changed_at < 30 * 60_000 &&
                      ` · ${t('Ağ değişti, yeniden test edildi', 'Network changed, tested again')} (${formatAgo(state.network_changed_at, lang)})`}
                    {recent && discordSeen != null && ` · ${t('Son Discord trafiği TRustDPI’dan geçti', 'Discord traffic last went through TRustDPI')} ${formatAgo(discordSeen, lang)}`}
                  </Typography>
                  {tone === 'success' && (
                    <Button size="small" variant="text" onClick={testNow} disabled={probe.running || busy}>
                      {t('Yeniden test et', 'Test again')}
                    </Button>
                  )}
                  <Button size="small" variant="text" onClick={() => go('settings')}>
                    {t('Yöntem', 'Method')}: {strategyText(state.strategy, lang).name}
                  </Button>
                </Stack>
              </Box>
            )}
          </CardContent>
        </Card>

        {state.running && early.map((d) => (
          <Alert
            key={d.name}
            severity="warning"
            action={
              <Button color="inherit" size="small" onClick={() => restartEarly(d.name)} disabled={busy}>
                {t('TRustDPI ile yeniden başlat', 'Restart with TRustDPI')}
              </Button>
            }
          >
            {t('{name} TRustDPI’dan önce açılmış. Bağlanamıyorsa TRustDPI ile yeniden başlat.', '{name} was opened before TRustDPI. If it can’t connect, restart it through TRustDPI.', { name: d.name })}
          </Alert>
        ))}

        {state.running && <Cockpit state={state} />}

        {/* "A site doesn't open" */}
        <Card>
          <CardContent sx={{ p: 2.5, '&:last-child': { pb: 2.5 } }}>
            <Stack direction="row" sx={{ alignItems: 'center', gap: 2, flexWrap: 'wrap' }}>
              <IconBox>
                <TravelExploreRounded />
              </IconBox>
              <Box sx={{ flex: 1, minWidth: 220 }}>
                <Typography sx={{ fontWeight: 600 }}>{t('Bir site açılmıyor mu?', 'A site won’t open?')}</Typography>
                <Typography variant="body2" sx={{ color: 'text.secondary' }}>
                  {t('Adresini yaz; TRustDPI engelli mi, hangi yolla açıldığını söylesin.', 'Type its address; TRustDPI tells you if it’s blocked and what opens it.')}
                </Typography>
              </Box>
              <Button variant="outlined" onClick={() => go('sites')}>
                {t('Siteyi test et', 'Test a site')}
              </Button>
            </Stack>
          </CardContent>
        </Card>

        <DiagnosticsDialog open={report} onClose={() => setReport(false)} />

        {state.error && (
          <Alert severity="error">
            {t('Proxy başlatılamadı', "Couldn't start the proxy")}: {state.error}
          </Alert>
        )}
      </Stack>
    </>
  );
}
