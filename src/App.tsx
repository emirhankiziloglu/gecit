import AppsRounded from '@mui/icons-material/AppsRounded';
import PublicRounded from '@mui/icons-material/PublicRounded';
import SettingsRounded from '@mui/icons-material/SettingsRounded';
import SpaceDashboardRounded from '@mui/icons-material/SpaceDashboardRounded';
import { Alert, Box, Button, CircularProgress, Link, List, ListItemButton, Snackbar, Stack, Typography } from '@mui/material';
import { useColorScheme } from '@mui/material/styles';
import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from 'react';
import { api, AUTHOR_URL, inTauri, useGecit, type GecitState } from './api';
import { LangContext, useT } from './i18n';
import { IconBox, Logo, StatusBadge, Wordmark } from './kit';
import Apps from './pages/Apps';
import Dashboard from './pages/Dashboard';
import Settings from './pages/Settings';
import Sites from './pages/Sites';
import Onboarding from './Onboarding';
import TitleBar from './TitleBar';
import UpdateBanner from './UpdateBanner';

export type Page = 'dashboard' | 'sites' | 'apps' | 'settings';

/** What every page gets: the state, a way to read it again now, and feedback. */
export interface PageProps {
  state: GecitState;
  refresh: () => Promise<void>;
  go: (p: Page) => void;
}

/** A message; with `undo`, the message offers to take the change back. */
type Notify = (message: string, tone?: 'info' | 'error', undo?: () => void | Promise<void>) => void;
const NotifyContext = createContext<Notify>(() => {});
export const useNotify = () => useContext(NotifyContext);

const NAV: { page: Page; icon: ReactNode; tr: string; en: string }[] = [
  { page: 'dashboard', icon: <SpaceDashboardRounded />, tr: 'Durum', en: 'Status' },
  { page: 'sites', icon: <PublicRounded />, tr: 'Siteler', en: 'Sites' },
  { page: 'apps', icon: <AppsRounded />, tr: 'Uygulamalar', en: 'Apps' },
  { page: 'settings', icon: <SettingsRounded />, tr: 'Ayarlar', en: 'Settings' },
];

function Sidebar({ page, go, state }: { page: Page; go: (p: Page) => void; state: GecitState }) {
  const t = useT();
  const status = state.error ? 'danger' : state.running ? 'success' : 'neutral';
  const label = state.error ? t('Başlatılamadı', "Couldn't start") : state.running ? t('Çalışıyor', 'Running') : t('Durduruldu', 'Stopped');
  return (
    <Box component="nav" sx={{ width: 232, flexShrink: 0, display: 'flex', flexDirection: 'column', p: 2, pr: 1.5, pt: state.platform === 'macos' ? 5.5 : 2 }}>
      <Stack data-tauri-drag-region direction="row" sx={{ alignItems: 'center', gap: 1.25, px: 1, py: 1, mb: 2, '& *': { pointerEvents: 'none' } }}>
        <Logo size={34} />
        <Box>
          <Wordmark />
          <Typography variant="caption" sx={{ color: 'text.secondary', display: 'block', lineHeight: 1.3, mt: 0.25 }}>
            {t('Açık kaynak, uyarlanabilir DPI aşımı', 'Open-source adaptive DPI bypass')}
          </Typography>
        </Box>
      </Stack>
      <List disablePadding sx={{ display: 'flex', flexDirection: 'column', gap: 0.5 }}>
        {NAV.map((n) => {
          const active = n.page === page;
          return (
            <ListItemButton
              key={n.page}
              selected={active}
              onClick={() => go(n.page)}
              aria-current={active ? 'page' : undefined}
              sx={(theme) => ({
                gap: 1.5,
                px: 1,
                py: 0.75,
                '&.Mui-selected, &.Mui-selected:hover': {
                  bgcolor: 'background.paper',
                  boxShadow: '0 1px 2px rgb(16 24 40 / .06), 0 2px 6px rgb(16 24 40 / .06)',
                  ...theme.applyStyles('dark', { boxShadow: 'none', bgcolor: 'background.muted' }),
                },
                '&:hover': { bgcolor: 'rgba(24,24,27,.04)', ...theme.applyStyles('dark', { bgcolor: 'rgba(250,250,250,.05)' }) },
              })}
            >
              <IconBox tone={active ? 'ink' : 'muted'}>{n.icon}</IconBox>
              <Typography sx={{ fontWeight: active ? 600 : 500, fontSize: 14 }}>{t(n.tr, n.en)}</Typography>
            </ListItemButton>
          );
        })}
      </List>
      <Box sx={{ flex: 1 }} />
      <Box sx={{ px: 1, pb: 0.5 }}>
        <StatusBadge status={status}>{label}</StatusBadge>
        <Typography variant="caption" component="div" sx={{ color: 'text.secondary', mt: 1 }} className="tabular-nums">
          127.0.0.1:{state.port} · v{state.version}
        </Typography>
        <Box sx={{ mt: 1.5, pt: 1.5, borderTop: '1px solid', borderColor: 'line.main' }}>
          <Typography variant="caption" component="div" sx={{ color: 'text.secondary' }}>
            {t('Yapımcı', 'Made by')}
          </Typography>
          <Link
            component="button"
            onClick={() => api.openUrl(AUTHOR_URL)}
            sx={{ fontSize: 13, fontWeight: 600, color: 'text.primary', textAlign: 'left' }}
            aria-label={t('Yapımcının sitesi: emirhankiziloglu.com', 'The maker’s site: emirhankiziloglu.com')}
          >
            emirhankiziloglu.com
          </Link>
        </Box>
      </Box>
    </Box>
  );
}

export default function App() {
  const { state, failed, refresh } = useGecit(1000);
  const [page, setPage] = useState<Page>('dashboard');
  // Every page opens at its top (they share one scrolling area).
  const mainRef = useRef<HTMLElement>(null);
  useEffect(() => {
    mainRef.current?.scrollTo({ top: 0 });
  }, [page]);
  const [toast, setToast] = useState<{ message: string; tone: 'info' | 'error'; key: number; undo?: () => void | Promise<void> } | null>(null);
  const { setMode, mode, systemMode } = useColorScheme();
  const notify = useCallback<Notify>((message, tone = 'info', undo) => setToast({ message, tone, key: Date.now(), undo }), []);

  // The theme the setting asks for, in the page.
  const themeSetting = state?.theme;
  useEffect(() => {
    if (themeSetting) setMode(themeSetting);
  }, [themeSetting, setMode]);

  // Windows' own title bar, coloured like the page (light or dark as shown).
  const resolved = mode === 'system' ? systemMode : mode;
  useEffect(() => {
    if (inTauri && resolved) void api.setTitleBar(resolved === 'dark').catch(() => {});
  }, [resolved]);

  if (!state) {
    return (
      <Box sx={{ height: '100vh', display: 'grid', placeItems: 'center' }}>
        {failed ? <Alert severity="error">{failed}</Alert> : <CircularProgress size={28} />}
      </Box>
    );
  }

  const props: PageProps = { state, refresh, go: setPage };
  return (
    <LangContext.Provider value={state.language}>
      <NotifyContext.Provider value={notify}>
        <Box sx={{ display: 'flex', height: '100vh', bgcolor: 'background.frame' }}>
          <Sidebar page={page} go={setPage} state={state} />
          <Box sx={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column' }}>
          <TitleBar platform={state.platform} />
          <Box
            component="main"
            ref={mainRef}
            sx={(theme) => ({
              flex: 1,
              minHeight: 0,
              mr: 1,
              mb: 1,
              borderRadius: '20px',
              bgcolor: 'background.default',
              outline: `1px solid ${(theme.vars || theme).palette.line.main}`,
              overflow: 'auto',
            })}
          >
            <Box sx={{ maxWidth: 1040, mx: 'auto', px: { xs: 2, md: 4 }, py: 4 }}>
              {page === 'dashboard' && <UpdateBanner state={state} refresh={refresh} />}
              {page === 'dashboard' && <Dashboard {...props} />}
              {page === 'sites' && <Sites {...props} />}
              {page === 'apps' && <Apps {...props} />}
              {page === 'settings' && <Settings {...props} />}
            </Box>
          </Box>
          </Box>
        </Box>
        {!state.onboarded && <Onboarding state={state} refresh={refresh} />}
        <Snackbar
          key={toast?.key}
          open={!!toast}
          autoHideDuration={toast?.tone === 'error' ? 8000 : toast?.undo ? 7000 : 3500}
          onClose={(_, reason) => reason !== 'clickaway' && setToast(null)}
          anchorOrigin={{ vertical: 'bottom', horizontal: 'center' }}
        >
          {toast?.tone === 'error' ? (
            <Alert severity="error" variant="filled" onClose={() => setToast(null)}>
              {toast.message}
            </Alert>
          ) : (
            <Alert
              icon={false}
              onClose={() => setToast(null)}
              action={
                toast?.undo ? (
                  <Button
                    color="inherit"
                    size="small"
                    onClick={() => {
                      const undo = toast.undo;
                      setToast(null);
                      void undo?.();
                    }}
                    sx={{ fontWeight: 700 }}
                  >
                    {({ tr: 'Geri al', ru: 'Отменить', es: 'Deshacer' } as Record<string, string>)[state.language] ?? 'Undo'}
                  </Button>
                ) : undefined
              }
              sx={{ bgcolor: 'primary.main', color: 'primary.contrastText' }}
            >
              {toast?.message}
            </Alert>
          )}
        </Snackbar>
      </NotifyContext.Provider>
    </LangContext.Provider>
  );
}
