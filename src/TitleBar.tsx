import { Box } from '@mui/material';
import { useEffect, useState } from 'react';
import { inTauri } from './api';
import { useT } from './i18n';

// Windows 11's caption buttons, drawn the way Windows draws them: 46×32,
// the Segoe Fluent Icons glyphs (Segoe MDL2 Assets on Windows 10), a faint
// hover, and red only behind Close. The window has no title bar of its own
// (decorations off), so the app runs to the top edge like Windows 11's own
// apps; this strip is where it's dragged from.

const GLYPH = { minimize: '', maximize: '', restore: '', close: '' };

type Win = Awaited<ReturnType<typeof getWindow>>;
async function getWindow() {
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  return getCurrentWindow();
}

function CaptionButton({ glyph, label, onClick, close, inactive }: { glyph: string; label: string; onClick: () => void; close?: boolean; inactive: boolean }) {
  return (
    <Box
      component="button"
      type="button"
      aria-label={label}
      title={label}
      onClick={onClick}
      sx={(theme) => ({
        width: 46,
        height: 32,
        p: 0,
        border: 0,
        outline: 0,
        display: 'grid',
        placeItems: 'center',
        bgcolor: 'transparent',
        color: inactive ? 'rgba(24,24,27,.38)' : 'rgba(24,24,27,.9)',
        fontFamily: '"Segoe Fluent Icons", "Segoe MDL2 Assets"',
        fontSize: 10,
        lineHeight: 1,
        cursor: 'default',
        transition: 'background-color 83ms linear, color 83ms linear',
        '&:hover': close ? { bgcolor: '#C42B1C', color: '#FFFFFF' } : { bgcolor: 'rgba(0,0,0,.0373)' },
        '&:active': close ? { bgcolor: '#C83C31', color: 'rgba(255,255,255,.7)' } : { bgcolor: 'rgba(0,0,0,.0241)' },
        '&:focus-visible': { boxShadow: `inset 0 0 0 2px ${(theme.vars || theme).palette.primary.main}` },
        ...theme.applyStyles('dark', {
          color: inactive ? 'rgba(250,250,250,.38)' : 'rgba(250,250,250,.9)',
          '&:hover': close ? { bgcolor: '#C42B1C', color: '#FFFFFF' } : { bgcolor: 'rgba(255,255,255,.0605)' },
          '&:active': close ? { bgcolor: '#C83C31', color: 'rgba(255,255,255,.7)' } : { bgcolor: 'rgba(255,255,255,.0419)' },
        }),
      })}
    >
      {glyph}
    </Box>
  );
}

/** The strip above the workspace: dragging moves the window, a double click
 * maximizes, and Windows 11's three buttons sit on the right. */
export default function TitleBar({ platform }: { platform: string }) {
  const t = useT();
  const [win, setWin] = useState<Win | null>(null);
  const [maximized, setMaximized] = useState(false);
  const [inactive, setInactive] = useState(false);

  useEffect(() => {
    if (!inTauri) return;
    let unlisten: (() => void) | undefined;
    void getWindow().then(async (w) => {
      setWin(w);
      setMaximized(await w.isMaximized());
      unlisten = await w.onResized(async () => setMaximized(await w.isMaximized()));
    });
    const focus = () => setInactive(false);
    const blur = () => setInactive(true);
    window.addEventListener('focus', focus);
    window.addEventListener('blur', blur);
    return () => {
      unlisten?.();
      window.removeEventListener('focus', focus);
      window.removeEventListener('blur', blur);
    };
  }, []);

  return (
    <Box data-tauri-drag-region sx={{ height: 40, flexShrink: 0, display: 'flex', justifyContent: 'flex-end', alignItems: 'flex-start' }}>
      {inTauri && platform !== 'macos' && (
        <Box sx={{ display: 'flex' }}>
          <CaptionButton glyph={GLYPH.minimize} label={t('Simge durumuna küçült', 'Minimize')} inactive={inactive} onClick={() => void win?.minimize()} />
          <CaptionButton
            glyph={maximized ? GLYPH.restore : GLYPH.maximize}
            label={maximized ? t('Önceki boyut', 'Restore') : t('Ekranı kapla', 'Maximize')}
            inactive={inactive}
            onClick={() => void win?.toggleMaximize()}
          />
          <CaptionButton glyph={GLYPH.close} label={t('Kapat', 'Close')} close inactive={inactive} onClick={() => void win?.close()} />
        </Box>
      )}
    </Box>
  );
}
