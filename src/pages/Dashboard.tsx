import CheckCircleRounded from '@mui/icons-material/CheckCircleRounded';
import ErrorRounded from '@mui/icons-material/ErrorRounded';
import ExpandMoreRounded from '@mui/icons-material/ExpandMoreRounded';
import HelpRounded from '@mui/icons-material/HelpRounded';
import PauseCircleRounded from '@mui/icons-material/PauseCircleRounded';
import SearchRounded from '@mui/icons-material/SearchRounded';
import TravelExploreRounded from '@mui/icons-material/TravelExploreRounded';
import {
  Alert,
  Box,
  Button,
  Card,
  CardContent,
  CircularProgress,
  Collapse,
  InputAdornment,
  Stack,
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableRow,
  TextField,
  Tooltip,
  Typography,
} from '@mui/material';
import { useCallback, useEffect, useState, type ReactNode } from 'react';
import { api, lastDiscordTraffic, type DiscordInstall } from '../api';
import type { PageProps } from '../App';
import { useNotify } from '../App';
import { formatAgo, formatBytes, formatNumber, strategyText, useLang, useT } from '../i18n';
import { IconBox, PageHeader, StatusBadge } from '../kit';
import DiagnosticsDialog from '../DiagnosticsDialog';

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
  const [details, setDetails] = useState(false);
  const [search, setSearch] = useState('');
  const [report, setReport] = useState(false);
  const { probe, stats } = state;

  // A Discord opened before Geçit didn't read the proxy setting.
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
      notify(t('{name} Geçit ile açılıyor', '{name} is starting through Geçit', { name }));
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
  const discordSeen = lastDiscordTraffic(stats.hosts);
  const recent = discordSeen != null && Date.now() - discordSeen < 10 * 60_000;
  const routing = state.route_all ? t('Tüm siteler Geçit’ten geçiyor', 'Every site goes through Geçit') : t('Listedeki siteler Geçit’ten geçiyor', 'Listed sites go through Geçit');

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
    headline = t('Geçit başlatılamadı', 'Geçit couldn’t start');
    detail = t('Port {port} başka bir program tarafından kullanılıyor olabilir. Ayarlar’dan başka bir port seç.', 'Another program may be using port {port}. Pick another port in Settings.', { port: state.port });
    action = primary(t('Ayarlar’a git', 'Go to Settings'), () => go('settings'));
  } else if (!state.running) {
    tone = 'neutral';
    headline = t('Geçit durdu', 'Geçit is stopped');
    detail = t('İnternetin doğrudan bağlanıyor; engelli siteler açılmaz.', 'Your internet connects directly; blocked sites won’t open.');
    action = primary(t('Başlat', 'Start'), () => run(() => api.start()));
  } else if (state.system_proxy && !state.proxy_on) {
    tone = 'danger';
    headline = t('Geçit çalışıyor ama sistem proxy ayarı uygulanmadı', 'Geçit is running, but the system proxy setting isn’t applied');
    detail = t('Tarayıcılar ve Discord Geçit’i kullanmıyor. Tekrar dene; olmazsa kayıtlara bak.', 'Browsers and Discord aren’t using Geçit. Try again; if it fails, check the logs.');
    action = primary(t('Tekrar dene', 'Try again'), () => run(() => api.start()));
  } else if (probe.running) {
    tone = 'pending';
    headline = t('Discord’a erişim deneniyor…', 'Checking access to Discord…');
    detail = routing;
  } else if (!probe.at) {
    tone = 'pending';
    headline = t('Geçit çalışıyor', 'Geçit is running');
    detail = `${routing} · ${t('Discord henüz test edilmedi', 'Discord not tested yet')}`;
    action = primary(t('Discord’u test et', 'Test Discord'), testNow);
  } else if (probe.blocked === false) {
    tone = 'success';
    headline = t('Geçit çalışıyor · Discord bu bağlantıda engelli değil', 'Geçit is running · Discord isn’t blocked here');
    detail = routing;
  } else if (reachable) {
    tone = 'success';
    headline = t('Geçit çalışıyor · Discord erişilebilir', 'Geçit is running · Discord is reachable');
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

  const hosts = stats.hosts.filter((h) => !search.trim() || h.host.includes(search.trim().toLowerCase()));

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
                    {t('Tanılama raporu', 'Diagnostic report')}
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
                    {recent && discordSeen != null && ` · ${t('Son Discord trafiği Geçit’ten geçti', 'Discord traffic last went through Geçit')} ${formatAgo(discordSeen, lang)}`}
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
                {t('Geçit ile yeniden başlat', 'Restart with Geçit')}
              </Button>
            }
          >
            {t('{name} Geçit’ten önce açılmış. Bağlanamıyorsa Geçit ile yeniden başlat.', '{name} was opened before Geçit. If it can’t connect, restart it through Geçit.', { name: d.name })}
          </Alert>
        ))}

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
                  {t('Adresini yaz; Geçit engelli mi, hangi yolla açıldığını söylesin.', 'Type its address; Geçit tells you if it’s blocked and what opens it.')}
                </Typography>
              </Box>
              <Button variant="outlined" onClick={() => go('sites')}>
                {t('Siteyi test et', 'Test a site')}
              </Button>
            </Stack>
          </CardContent>
        </Card>

        {/* Connection details: closed unless asked for. */}
        <Card>
          <Button
            fullWidth
            onClick={() => setDetails((d) => !d)}
            aria-expanded={details}
            sx={{ justifyContent: 'space-between', px: 3, py: 2, borderRadius: 0, fontWeight: 600, color: 'text.primary' }}
            endIcon={<ExpandMoreRounded sx={{ transform: details ? 'rotate(180deg)' : 'none', transition: 'transform 150ms' }} />}
          >
            <Stack direction="row" component="span" sx={{ gap: 1.5, alignItems: 'baseline', flexWrap: 'wrap' }}>
              <span>{t('Bağlantı ayrıntıları', 'Connection details')}</span>
              <Typography component="span" variant="body2" sx={{ color: 'text.secondary' }} className="tabular-nums">
                {formatNumber(stats.total, lang)} {t('bağlantı', 'connections')} · {formatBytes(stats.down)}
                {stats.failed > 0 && ` · ${formatNumber(stats.failed, lang)} ${t('kurulamadı', 'failed')}`}
              </Typography>
            </Stack>
          </Button>
          <Collapse in={details} unmountOnExit>
            <Box sx={{ px: 3, pb: 1, borderTop: '1px solid', borderColor: 'line.main' }}>
              <Stack direction="row" sx={{ gap: 4, py: 2, flexWrap: 'wrap' }}>
                <Figure label={t('Şu an açık', 'Open now')} value={formatNumber(stats.active, lang)} />
                <Figure label={t('Alınan', 'Received')} value={formatBytes(stats.down)} />
                <Figure label={t('Gönderilen', 'Sent')} value={formatBytes(stats.up)} />
                <Figure
                  label={t('Kurulamayan', 'Failed')}
                  value={formatNumber(stats.failed, lang)}
                  hint={t('Ad çözülemedi ya da sunucu yanıt vermedi', 'Name not found or no answer from the server')}
                />
              </Stack>
              <TextField
                size="small"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder={t('Sitelerde ara', 'Search sites')}
                slotProps={{
                  htmlInput: { 'aria-label': t('Sitelerde ara', 'Search sites'), spellCheck: false },
                  input: { startAdornment: <InputAdornment position="start"><SearchRounded sx={{ fontSize: 18 }} /></InputAdornment> },
                }}
                sx={{ width: 280, mb: 1 }}
              />
            </Box>
            {hosts.length === 0 ? (
              <Typography sx={{ color: 'text.secondary', px: 3, pb: 3, pt: 1 }}>
                {stats.hosts.length === 0
                  ? state.running
                    ? t('Henüz Geçit’ten geçen bağlantı yok.', 'Nothing has gone through Geçit yet.')
                    : t('Geçit’i başlatınca burada görünecek.', 'They’ll show up here once Geçit is running.')
                  : t('Bu aramayla eşleşen site yok.', 'No site matches this search.')}
              </Typography>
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
                  {hosts.slice(0, 40).map((h) => (
                    <TableRow key={h.host} hover>
                      <TableCell sx={{ pl: 3, fontWeight: 500 }} className="selectable">
                        <Stack direction="row" sx={{ alignItems: 'center', gap: 1, flexWrap: 'wrap' }}>
                          {h.host}
                          {h.upgraded > 0 && (
                            <Tooltip title={t('http:// ile istendi, Geçit HTTPS ile indirdi; servis sağlayıcı yavaşlatamaz.', 'Requested over http://, fetched by Geçit over HTTPS, so your ISP can’t throttle it.')}>
                              <span>
                                <StatusBadge status="info">HTTPS</StatusBadge>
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
          </Collapse>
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

function Figure({ label, value, hint }: { label: string; value: string; hint?: string }) {
  const body = (
    <Box>
      <Typography variant="body2" sx={{ color: 'text.secondary' }}>
        {label}
      </Typography>
      <Typography sx={{ fontWeight: 700, fontSize: 20 }} className="tabular-nums">
        {value}
      </Typography>
    </Box>
  );
  return hint ? <Tooltip title={hint}>{body}</Tooltip> : body;
}
