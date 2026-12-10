import ContentCopyRounded from '@mui/icons-material/ContentCopyRounded';
import ForumRounded from '@mui/icons-material/ForumRounded';
import LanguageRounded from '@mui/icons-material/LanguageRounded';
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
  Tooltip,
  Typography,
} from '@mui/material';
import { useCallback, useEffect, useState } from 'react';
import { api, type DiscordInstall } from '../api';
import type { PageProps } from '../App';
import { useNotify } from '../App';
import { useT } from '../i18n';
import { IconBox, PageHeader, Section, StatusBadge } from '../kit';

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
      notify(t('{name} Geçit ile açılıyor', '{name} is starting through Geçit', { name: d.name }));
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
        subtitle={t('Geçit’i kullanan uygulamalar ve başka bir uygulamayı nasıl bağlayacağın.', 'Which apps use Geçit, and how to connect other apps.')}
      />

      <Stack sx={{ gap: 3 }}>
        <Section
          title="Discord"
          description={t(
            'Geçit, Discord’u kendi üzerinden çalışacak şekilde yeniden başlatır. Discord’un dosyalarına dokunmaz.',
            'Discord’s app is restarted to use Geçit. No Discord file is touched.',
          )}
        >
          {installs === null ? (
            <CircularProgress size={22} />
          ) : installs.length === 0 ? (
            <Box>
              <Typography sx={{ fontWeight: 600 }}>{t('Discord masaüstü uygulaması bulunamadı', 'Discord’s desktop app wasn’t found')}</Typography>
              <Typography variant="body2" sx={{ color: 'text.secondary', mt: 0.5 }}>
                {t('Tarayıcıda discord.com/app de Geçit ile çalışır.', 'discord.com/app in your browser works with Geçit too.')}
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
                      {d.running ? <StatusBadge status="success">{t('Açık', 'Running')}</StatusBadge> : <StatusBadge status="neutral">{t('Kapalı', 'Closed')}</StatusBadge>}
                    </Stack>
                    <Typography variant="body2" sx={{ color: 'text.secondary', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                      {d.path}
                    </Typography>
                  </Box>
                  <Button
                    variant="outlined"
                    disabled={!state.running || busy === d.name}
                    onClick={() => (d.running ? setConfirm(d) : restart(d))}
                    startIcon={busy === d.name ? <CircularProgress size={14} color="inherit" /> : undefined}
                  >
                    {d.running ? t('Geçit ile yeniden başlat', 'Restart with Geçit') : t('Geçit ile başlat', 'Start with Geçit')}
                  </Button>
                </Stack>
                {d.drover && (
                  <Alert severity="warning" sx={{ mt: 1.5 }}>
                    {t(
                      'SplitWire-Turkey’in drover’ı (version.dll) bu Discord’da kurulu ve Discord’u ByeDPI’a (127.0.0.1:1080) yönlendiriyor. Geçit’i kullanmak için SplitWire’da “ByeDPI’ı Kaldır”a bas.',
                      'SplitWire-Turkey’s drover (version.dll) is installed in this Discord and sends it to ByeDPI (127.0.0.1:1080). To use Geçit, press “Remove ByeDPI” in SplitWire.',
                    )}
                  </Alert>
                )}
              </Box>
            ))
          )}
          {!state.running && installs && installs.length > 0 && (
            <Typography variant="body2" sx={{ color: 'text.secondary', mt: 1.5 }}>
              {t('Önce Geçit’i başlat.', 'Start Geçit first.')}
            </Typography>
          )}
        </Section>

        <Section
          title={t('Tarayıcılar', 'Browsers')}
          description={t(
            'Chrome, Edge, Firefox, Opera, Brave ve Vivaldi sistem proxy ayarını izler. Ayar açıkken Siteler sayfasında seçtiğin siteler kendiliğinden Geçit’ten geçer.',
            'Chrome, Edge, Firefox, Opera, Brave and Vivaldi follow the system proxy setting. While it’s on, the sites you chose on the Sites page go through Geçit automatically.',
          )}
        >
          <Stack direction="row" sx={{ alignItems: 'center', gap: 2 }}>
            <IconBox>
              <LanguageRounded />
            </IconBox>
            <Box sx={{ flex: 1 }}>
              {state.proxy_on ? (
                <StatusBadge status="success">{t('Sistem proxy ayarı açık', 'System proxy setting on')}</StatusBadge>
              ) : (
                <StatusBadge status="pending">{t('Sistem proxy ayarı kapalı', 'System proxy setting off')}</StatusBadge>
              )}
            </Box>
            {!state.proxy_on && (
              <Button variant="outlined" onClick={() => go('settings')}>
                {t('Ayarlar’da aç', 'Turn on in Settings')}
              </Button>
            )}
          </Stack>
        </Section>

        <Section
          title={t('Diğer uygulamalar', 'Other apps')}
          description={t('Proxy ayarı olan her uygulama Geçit’i kullanabilir. Geçit yalnızca bu bilgisayardan gelen bağlantıları kabul eder.', 'Any app with a proxy setting can use Geçit. Geçit only accepts connections from this computer.')}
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
              'Discord kapanıp Geçit ile yeniden açılacak. Sesli sohbetteysen bağlantın kısa bir süre kopar.',
              'Discord will close and reopen through Geçit. If you’re in a voice call, you’ll drop out briefly.',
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
