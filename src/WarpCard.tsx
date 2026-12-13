import VpnLockRounded from '@mui/icons-material/VpnLockRounded';
import { Box, Button, Card, CardContent, CircularProgress, Stack, Typography } from '@mui/material';
import { useCallback, useEffect, useState } from 'react';
import { api, type Warp } from './api';
import { useNotify } from './App';
import { useT } from './i18n';
import { IconBox, StatusBadge } from './kit';

/** Cloudflare WARP, the whole PC's traffic in an encrypted tunnel: for
 * programs that ignore Windows' proxy setting (game launchers), voice chat,
 * and throttled downloads. TRustDPI drives the WARP client already installed. */
export default function WarpCard() {
  const t = useT();
  const notify = useNotify();
  const [warp, setWarp] = useState<Warp | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try {
      setWarp(await api.warp());
    } catch {
      setWarp(null);
    }
  }, []);
  useEffect(() => {
    void load();
    const id = window.setInterval(load, 4000);
    return () => window.clearInterval(id);
  }, [load]);

  const toggle = async () => {
    if (!warp) return;
    setBusy(true);
    try {
      const w = await api.setWarp(!warp.connected);
      setWarp(w);
      notify(w.connected ? t('WARP bağlandı: tüm trafik şifreli', 'WARP connected: all traffic is encrypted') : t('WARP bağlantısı kesildi', 'WARP disconnected'));
    } catch (e) {
      notify(String(e), 'error');
    }
    setBusy(false);
  };

  const connecting = warp?.state.toLowerCase() === 'connecting';
  return (
    <Card>
      <CardContent>
        <Stack direction="row" sx={{ alignItems: 'center', gap: 2, flexWrap: 'wrap' }}>
          <IconBox>
            <VpnLockRounded />
          </IconBox>
          <Box sx={{ flex: 1, minWidth: 240 }}>
            <Stack direction="row" sx={{ alignItems: 'center', gap: 1, flexWrap: 'wrap' }}>
              <Typography variant="h6">WARP</Typography>
              {warp === null ? null : !warp.installed ? (
                <StatusBadge status="neutral">{t('Kurulu değil', 'Not installed')}</StatusBadge>
              ) : warp.connected ? (
                <StatusBadge status="success">{t('Bağlı', 'Connected')}</StatusBadge>
              ) : connecting ? (
                <StatusBadge status="pending">{t('Bağlanıyor', 'Connecting')}</StatusBadge>
              ) : (
                <StatusBadge status="neutral">{t('Bağlı değil', 'Not connected')}</StatusBadge>
              )}
            </Stack>
            <Typography variant="body2" sx={{ color: 'text.secondary', mt: 0.25 }}>
              {warp && !warp.installed
                ? t(
                    'Cloudflare’in ücretsiz WARP uygulaması bilgisayarındaki tüm trafiği şifreli bir tünelden geçirir. Kurarsan TRustDPI onu buradan tek tıkla açıp kapatabilir.',
                    'Cloudflare’s free WARP app sends all your computer’s traffic through an encrypted tunnel. Once it’s installed, TRustDPI can turn it on and off from here.',
                  )
                : t(
                    'Bilgisayarın tüm trafiği Cloudflare’den şifreli geçer: proxy ayarına uymayan oyunlar ve başlatıcılar, sesli sohbet, TRustDPI’ın açamadığı siteler için. Ping biraz artabilir; oyunda gerekmiyorsa kapalı tut.',
                    'All your computer’s traffic goes through Cloudflare, encrypted: for games and launchers that ignore the proxy setting, voice chat, and sites TRustDPI can’t open. Ping may rise a little; keep it off in games that don’t need it.',
                  )}
            </Typography>
          </Box>
          {warp && !warp.installed ? (
            <Button variant="outlined" onClick={() => api.openUrl('https://one.one.one.one/')}>
              {t('WARP’ı indir', 'Get WARP')}
            </Button>
          ) : (
            <Button
              variant="outlined"
              onClick={toggle}
              disabled={!warp || busy}
              startIcon={busy ? <CircularProgress size={14} color="inherit" /> : undefined}
              sx={{ minWidth: 150 }}
            >
              {warp?.connected ? t('Bağlantıyı kes', 'Disconnect') : t('Bağlan', 'Connect')}
            </Button>
          )}
        </Stack>
      </CardContent>
    </Card>
  );
}
