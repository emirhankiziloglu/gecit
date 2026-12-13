import SystemUpdateAltRounded from '@mui/icons-material/SystemUpdateAltRounded';
import { Box, Button, LinearProgress, Stack, Typography } from '@mui/material';
import { useState } from 'react';
import { api, type GecitState } from './api';
import { useT } from './i18n';
import { IconBox } from './kit';

/** The update's progress in words, shared with Settings. */
export function useUpdateText() {
  const t = useT();
  return (u: GecitState['update']) => {
    if (u.status === 'downloading') return t('İndiriliyor… %{percent}', 'Downloading… {percent}%', { percent: Math.round((u.progress ?? 0) * 100) });
    if (u.status === 'installing') return t('Kuruluyor; TRustDPI birazdan yeniden açılacak…', 'Installing; TRustDPI will reopen in a moment…');
    return null;
  };
}

/** Above every page while a newer version is out. */
export default function UpdateBanner({ state, refresh }: { state: GecitState; refresh: () => Promise<void> }) {
  const t = useT();
  const progressText = useUpdateText();
  const [later, setLater] = useState<string | null>(null);
  const u = state.update;
  const busy = u.status === 'downloading' || u.status === 'installing';
  if (!u.latest || (later === u.latest && !busy)) return null;

  const failed = u.status === 'error' && u.error;
  return (
    <Box
      role="status"
      sx={{ mb: 3, p: 2, borderRadius: '16px', bgcolor: 'background.paper', border: '1px solid', borderColor: 'line.main' }}
    >
      <Stack direction="row" sx={{ alignItems: 'center', gap: 1.5, flexWrap: 'wrap' }}>
        <IconBox tone="brand">
          <SystemUpdateAltRounded />
        </IconBox>
        <Box sx={{ flex: 1, minWidth: 220 }}>
          <Typography sx={{ fontWeight: 600, fontSize: 14 }}>{t('TRustDPI {version} hazır', 'TRustDPI {version} is available', { version: u.latest })}</Typography>
          <Typography variant="body2" sx={{ color: failed ? 'error.main' : 'text.secondary' }}>
            {failed
              ? t('Güncellenemedi: {error}', 'Couldn’t update: {error}', { error: u.error ?? '' })
              : (progressText(u) ??
                (u.can_install
                  ? t('İndirilip kurulur, TRustDPI birkaç saniye içinde yeniden açılır. Şu an {current} kullanıyorsun.', 'It downloads and installs, and TRustDPI reopens in a few seconds. You have {current}.', { current: state.version })
                  : t('Bu kopya kendini güncelleyemiyor; yeni sürümü GitHub’dan indir.', 'This copy can’t update itself; download the new version from GitHub.')))}
          </Typography>
        </Box>
        {!busy && (
          <Stack direction="row" sx={{ gap: 1 }}>
            {u.page && (
              <Button variant="text" onClick={() => api.openUrl(u.page!)}>
                {t('Neler yeni?', 'What’s new')}
              </Button>
            )}
            <Button variant="text" onClick={() => setLater(u.latest)}>
              {t('Sonra', 'Later')}
            </Button>
            {u.can_install && (
              <Button
                variant="contained"
                onClick={async () => {
                  await api.installUpdate();
                  await refresh();
                }}
              >
                {failed ? t('Tekrar dene', 'Try again') : t('Güncelle', 'Update')}
              </Button>
            )}
          </Stack>
        )}
      </Stack>
      {busy && (
        <LinearProgress
          variant={u.status === 'downloading' && u.progress != null ? 'determinate' : 'indeterminate'}
          value={(u.progress ?? 0) * 100}
          sx={{ mt: 1.5, borderRadius: 4 }}
          aria-label={progressText(u) ?? undefined}
        />
      )}
    </Box>
  );
}
