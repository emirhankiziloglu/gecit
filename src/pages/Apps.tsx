import ContentCopyRounded from '@mui/icons-material/ContentCopyRounded';
import ForumRounded from '@mui/icons-material/ForumRounded';
import {
  Alert,
  Box,
  Button,
  CircularProgress,
  Dialog,
  DialogActions,
  DialogContent,
  DialogContentText,
  DialogTitle,
  IconButton,
  Stack,
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableRow,
  Tooltip,
  Typography,
} from '@mui/material';
import { useCallback, useEffect, useState } from 'react';
import { api, type AppCoverage, type DiscordInstall, type GecitState } from '../api';
import type { PageProps } from '../App';
import { useNotify } from '../App';
import { formatAgo, useLang, useT } from '../i18n';
import { IconBox, PageHeader, Section, StatusBadge } from '../kit';
import { routeReason, routeVia } from '../route';
import WarpCard from '../WarpCard';

/** What TRustDPI can do for each program people ask about: honestly, by name
 * (TRustDPI decides by site, never by program) and without UDP. */
/** The programs table: running, follows the system setting, where web
 * traffic goes (and why, on hover), UDP. */
export function CoverageTable({ apps, warp }: { apps: AppCoverage[]; warp: boolean | null }) {
  const t = useT();
  const follows = (a: AppCoverage) =>
    a.follows === 'yes'
      ? t('Evet', 'Yes')
      : a.follows === 'at_start'
        ? t('Açılışta okur', 'Read at start')
        : t('Kısmen (başlatıcının sayfaları)', 'Partly (the launcher’s pages)');

  return (
    <Box sx={{ border: '1px solid', borderColor: 'line.main', borderRadius: '12px', overflow: 'auto' }}>
      <Table size="small" aria-label={t('Program kapsamı', 'Program coverage')}>
        <TableHead>
          <TableRow>
            <TableCell>{t('Program', 'Program')}</TableCell>
            <TableCell>{t('Sistem ayarına uyar', 'Follows the system setting')}</TableCell>
            <TableCell>{t('Web trafiği', 'Web traffic')}</TableCell>
            <TableCell>{t('Ses / oyun (UDP)', 'Voice / game (UDP)')}</TableCell>
          </TableRow>
        </TableHead>
        <TableBody>
          {apps.map((a) => (
            <TableRow key={a.id}>
              <TableCell>
                <Stack direction="row" sx={{ alignItems: 'center', gap: 1 }}>
                  <Typography sx={{ fontWeight: 600, fontSize: 14 }}>{a.name}</Typography>
                  {a.running && <StatusBadge status="success">{t('Açık', 'Running')}</StatusBadge>}
                </Stack>
              </TableCell>
              <TableCell sx={{ color: 'text.secondary' }}>{follows(a)}</TableCell>
              <TableCell>
                {a.active || a.route.via !== 'trustdpi' ? (
                  <Tooltip title={t('Örnek site {host}: {why}', 'Example site {host}: {why}', { host: a.route.host, why: routeReason(a.route, t) })}>
                    <span>
                      <StatusBadge status={a.route.via === 'trustdpi' ? 'info' : 'neutral'}>{routeVia(a.route, t)}</StatusBadge>
                    </span>
                  </Tooltip>
                ) : (
                  <Tooltip title={t('TRustDPI çalışmıyor ya da sistem proxy ayarı kapalı', 'TRustDPI isn’t running, or the system proxy setting is off')}>
                    <span>
                      <StatusBadge status="pending">{t('Doğrudan (TRustDPI devrede değil)', 'Direct (TRustDPI not in effect)')}</StatusBadge>
                    </span>
                  </Tooltip>
                )}
              </TableCell>
              <TableCell sx={{ color: 'text.secondary' }}>{!a.udp
                ? '—'
                : warp === null
                  ? t('Bilinmiyor', 'Unknown')
                  : warp
                    ? t('Harici sağlayıcı (WARP)', 'External provider (WARP)')
                    : t('Doğrudan (TRustDPI kapsamaz)', 'Direct (TRustDPI doesn’t cover it)')}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </Box>
  );
}

function Coverage({ state }: { state: GecitState }) {
  const t = useT();
  const [apps, setApps] = useState<AppCoverage[] | null>(null);
  // UDP goes through WARP when it's connected (an external provider).
  const [warp, setWarp] = useState<boolean | null>(null);
  useEffect(() => {
    api
      .warp()
      .then((w) => setWarp(w.installed && w.connected))
      .catch(() => setWarp(null));
  }, []);
  const key = [state.route_all, state.gaming_safe, state.excluded.join(), state.domains.join()].join('|');
  useEffect(() => {
    let live = true;
    api
      .appCoverage()
      .then((a) => live && setApps(a))
      .catch(() => live && setApps([]));
    return () => {
      live = false;
    };
  }, [key]);

  return (
    <Section
      title={t('Hangi program ne kadar kapsanıyor?', 'How much of each program is covered?')}
      description={t(
        'TRustDPI program bazında değil, site adına göre karar verir: sistem proxy ayarına uyan programların web trafiği aşağıdaki kurallarla gider. Sesli sohbet ve oyun trafiği (UDP) hiçbir zaman TRustDPI’dan geçmez.',
        'TRustDPI decides by site name, not by program: the web traffic of programs that follow the system proxy setting goes by the rules below. Voice and game traffic (UDP) never goes through TRustDPI.',
      )}
    >
      {apps === null ? (
        <CircularProgress size={22} />
      ) : (
        <CoverageTable apps={apps} warp={warp} />
      )}
    </Section>
  );
}

function CopyRow({ label, value, last }: { label: string; value: string; last?: boolean }) {
  const t = useT();
  const notify = useNotify();
  return (
    <Stack direction="row" sx={{ alignItems: 'center', justifyContent: 'space-between', gap: 2, py: 1.25, borderBottom: last ? 'none' : '1px solid', borderColor: 'line.main' }}>
      <Typography sx={{ color: 'text.secondary' }}>{label}</Typography>
      <Stack direction="row" sx={{ alignItems: 'center', gap: 0.5 }}>
        <Typography className="selectable tabular-nums" sx={{ fontWeight: 600, fontFamily: 'ui-monospace, Consolas, monospace', fontSize: 13 }}>
          {value}
        </Typography>
        <Tooltip title={t('Kopyala', 'Copy')}>
          <IconButton
            size="small"
            aria-label={`${t('Kopyala', 'Copy')}: ${label}`}
            onClick={async () => {
              await navigator.clipboard.writeText(value);
              notify(t('Kopyalandı', 'Copied'));
            }}
          >
            <ContentCopyRounded sx={{ fontSize: 16 }} />
          </IconButton>
        </Tooltip>
      </Stack>
    </Stack>
  );
}

export default function Apps({ state, go }: PageProps) {
  const t = useT();
  const lang = useLang();
  const discordSeen = state.stats.discord_seen;
  const notify = useNotify();
  const [installs, setInstalls] = useState<DiscordInstall[] | null>(null);
  const [confirm, setConfirm] = useState<DiscordInstall | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setInstalls(await api.discord());
    } catch {
      setInstalls([]);
    }
  }, []);
  useEffect(() => {
    void load();
    const id = window.setInterval(load, 3000);
    return () => window.clearInterval(id);
  }, [load]);

  const restart = async (d: DiscordInstall) => {
    setConfirm(null);
    setBusy(d.name);
    try {
      await api.restartDiscord(d.name);
      notify(t('{name} TRustDPI ile açılıyor', '{name} is starting through TRustDPI', { name: d.name }));
    } catch (e) {
      notify(String(e), 'error');
    }
    setBusy(null);
    window.setTimeout(load, 1500);
  };

  return (
    <>
      <PageHeader
        title={t('Uygulamalar', 'Apps')}
        subtitle={t('Tarayıcılar sistem proxy ayarıyla TRustDPI’ı kendiliğinden kullanır. Discord, ayara uymayan programlar ve diğerleri burada.', 'Browsers use TRustDPI on their own through the system proxy setting. Discord, programs that ignore it, and the rest are here.')}
      />

      <Stack sx={{ gap: 3 }}>
        <Section
          title="Discord"
          description={t(
            'Discord sistem proxy ayarını açılışta okur. TRustDPI’dan önce açıldıysa bir kez TRustDPI ile yeniden başlat; Discord’un dosyalarına dokunulmaz.',
            'Discord reads the system proxy setting when it starts. If it was open before TRustDPI, restart it through TRustDPI once; no Discord file is touched.',
          )}
        >
          {installs === null ? (
            <CircularProgress size={22} />
          ) : installs.length === 0 ? (
            <Box>
              <Typography sx={{ fontWeight: 600 }}>{t('Discord masaüstü uygulaması bulunamadı', 'Discord’s desktop app wasn’t found')}</Typography>
              <Typography variant="body2" sx={{ color: 'text.secondary', mt: 0.5 }}>
                {t('Tarayıcıda discord.com/app de TRustDPI ile çalışır.', 'discord.com/app in your browser works with TRustDPI too.')}
              </Typography>
            </Box>
          ) : (
            installs.map((d, i) => (
              <Box key={d.name} sx={{ py: 1.5, borderTop: i === 0 ? 'none' : '1px solid', borderColor: 'line.main', '&:first-of-type': { pt: 0 } }}>
                <Stack direction="row" sx={{ alignItems: 'center', gap: 2 }}>
                  <IconBox>
                    <ForumRounded />
                  </IconBox>
                  <Box sx={{ flex: 1, minWidth: 0 }}>
                    <Stack direction="row" sx={{ alignItems: 'center', gap: 1 }}>
                      <Typography sx={{ fontWeight: 600 }}>{d.name}</Typography>
                      {!d.running ? (
                        <StatusBadge status="neutral">{t('Kapalı', 'Closed')}</StatusBadge>
                      ) : d.before_gecit ? (
                        <StatusBadge status="pending">{t('TRustDPI’dan önce açılmış', 'Opened before TRustDPI')}</StatusBadge>
                      ) : (
                        <StatusBadge status="success">{t('Açık', 'Running')}</StatusBadge>
                      )}
                    </Stack>
                    <Typography variant="body2" sx={{ color: 'text.secondary', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                      {[
                        state.discord_restarted_at ? t('TRustDPI ile başlatıldı: {ago}', 'Started through TRustDPI {ago}', { ago: formatAgo(state.discord_restarted_at, lang) }) : null,
                        discordSeen ? t('Son Discord trafiği TRustDPI’dan geçti: {ago}', 'Discord traffic last went through TRustDPI {ago}', { ago: formatAgo(discordSeen, lang) }) : null,
                      ]
                        .filter(Boolean)
                        .join(' · ') || d.path}
                    </Typography>
                  </Box>
                  <Button
                    variant="outlined"
                    disabled={!state.running || busy === d.name}
                    onClick={() => (d.running ? setConfirm(d) : restart(d))}
                    startIcon={busy === d.name ? <CircularProgress size={14} color="inherit" /> : undefined}
                  >
                    {d.running ? t('TRustDPI ile yeniden başlat', 'Restart with TRustDPI') : t('TRustDPI ile başlat', 'Start with TRustDPI')}
                  </Button>
                </Stack>
                {d.drover && (
                  <Alert severity="warning" sx={{ mt: 1.5 }}>
                    {t(
                      'SplitWire-Turkey’in drover’ı (version.dll) bu Discord’da kurulu ve Discord’u ByeDPI’a (127.0.0.1:1080) yönlendiriyor. TRustDPI’ı kullanmak için SplitWire’da “ByeDPI’ı Kaldır”a bas.',
                      'SplitWire-Turkey’s drover (version.dll) is installed in this Discord and sends it to ByeDPI (127.0.0.1:1080). To use TRustDPI, press “Remove ByeDPI” in SplitWire.',
                    )}
                  </Alert>
                )}
              </Box>
            ))
          )}
          {!state.running && installs && installs.length > 0 && (
            <Typography variant="body2" sx={{ color: 'text.secondary', mt: 1.5 }}>
              {t('Önce TRustDPI’ı başlat.', 'Start TRustDPI first.')}
            </Typography>
          )}
        </Section>

        {!state.proxy_on && (
          <Alert
            severity="warning"
            action={
              <Button color="inherit" size="small" onClick={() => go('settings')}>
                {t('Ayarlar’da aç', 'Turn on in Settings')}
              </Button>
            }
          >
            {t('Sistem proxy ayarı kapalı: tarayıcılar ve Discord TRustDPI’ı kullanmıyor.', 'The system proxy setting is off: browsers and Discord aren’t using TRustDPI.')}
          </Alert>
        )}

        <Coverage state={state} />

        <WarpCard />

        <Section
          title={t('Elle bağla', 'Connect by hand')}
          description={t('Kendi proxy ayarı olan bir programa bu adreslerden birini yaz. TRustDPI yalnızca bu bilgisayardan gelen bağlantıları kabul eder.', 'Put one of these in a program’s own proxy setting. TRustDPI only accepts connections from this computer.')}
        >
          <CopyRow label="SOCKS5" value={`127.0.0.1:${state.port}`} />
          <CopyRow label="HTTP / HTTPS" value={`127.0.0.1:${state.port}`} />
          <CopyRow label={t('Otomatik yapılandırma (PAC)', 'Auto-config (PAC)')} value={state.pac_url} last />
        </Section>
      </Stack>

      <Dialog open={!!confirm} onClose={() => setConfirm(null)} maxWidth="xs" fullWidth>
        <DialogTitle sx={{ fontWeight: 700 }}>{t('{name} kapatılsın mı?', 'Close {name}?', { name: confirm?.name ?? '' })}</DialogTitle>
        <DialogContent>
          <DialogContentText>
            {t(
              'Discord kapanıp TRustDPI ile yeniden açılacak. Sesli sohbetteysen bağlantın kısa bir süre kopar.',
              'Discord will close and reopen through TRustDPI. If you’re in a voice call, you’ll drop out briefly.',
            )}
          </DialogContentText>
        </DialogContent>
        <DialogActions sx={{ px: 3, pb: 2.5 }}>
          <Button variant="outlined" onClick={() => setConfirm(null)} autoFocus>
            {t('Vazgeç', 'Cancel')}
          </Button>
          <Button variant="contained" onClick={() => confirm && restart(confirm)}>
            {t('Yeniden başlat', 'Restart')}
          </Button>
        </DialogActions>
      </Dialog>
    </>
  );
}
