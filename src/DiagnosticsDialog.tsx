import ContentCopyRounded from '@mui/icons-material/ContentCopyRounded';
import { Box, Button, CircularProgress, Dialog, DialogActions, DialogContent, DialogTitle, Stack, Typography } from '@mui/material';
import { useEffect, useState } from 'react';
import { api } from './api';
import { useNotify } from './App';
import { useT } from './i18n';

/** The diagnostic report: made when opened (a second or two: the methods
 * are tested afresh), shown as text, copied with one click. */
export default function DiagnosticsDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const t = useT();
  const notify = useNotify();
  const [report, setReport] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    let live = true;
    setReport(null);
    setFailed(null);
    api
      .diagnostics()
      .then((r) => live && setReport(r))
      .catch((e) => live && setFailed(String(e)));
    return () => {
      live = false;
    };
  }, [open]);

  const copy = async () => {
    if (!report) return;
    try {
      await navigator.clipboard.writeText(report);
      notify(t('Rapor kopyalandı', 'Report copied'));
    } catch {
      notify(t('Kopyalanamadı; metni seçip kopyalayabilirsin', 'Couldn’t copy; you can select the text and copy it'), 'error');
    }
  };

  return (
    <Dialog open={open} onClose={onClose} maxWidth="md" fullWidth>
      <DialogTitle sx={{ fontWeight: 700 }}>{t('Tanılama raporu', 'Diagnostic report')}</DialogTitle>
      <DialogContent>
        <Typography variant="body2" sx={{ color: 'text.secondary', mb: 2 }}>
          {t(
            'Yardım isterken bunu yapıştır. Yöntemlerin bu bağlantıdaki sonucu, DNS ve servis sağlayıcın var; ziyaret ettiğin siteler ve IP adresin yok.',
            'Paste this when asking for help. It has how each method does on this connection, DNS and your ISP; not the sites you visit or your IP address.',
          )}
        </Typography>
        {report ? (
          <Box
            component="pre"
            className="selectable"
            sx={{
              m: 0,
              p: 2,
              borderRadius: '12px',
              bgcolor: 'background.muted',
              border: '1px solid',
              borderColor: 'line.main',
              fontFamily: 'ui-monospace, Consolas, monospace',
              fontSize: 12.5,
              lineHeight: 1.55,
              whiteSpace: 'pre-wrap',
              wordBreak: 'break-word',
              maxHeight: 420,
              overflow: 'auto',
            }}
          >
            {report}
          </Box>
        ) : failed ? (
          <Typography sx={{ color: 'error.main' }}>{t('Rapor oluşturulamadı: {error}', 'Couldn’t make the report: {error}', { error: failed })}</Typography>
        ) : (
          <Stack direction="row" sx={{ alignItems: 'center', gap: 1.5, py: 3 }}>
            <CircularProgress size={20} />
            <Typography sx={{ color: 'text.secondary' }}>{t('Yöntemler deneniyor, birkaç saniye sürer…', 'Trying the methods, a few seconds…')}</Typography>
          </Stack>
        )}
      </DialogContent>
      <DialogActions sx={{ px: 3, pb: 2.5 }}>
        <Button variant="outlined" onClick={onClose}>
          {t('Kapat', 'Close')}
        </Button>
        <Button variant="contained" onClick={copy} disabled={!report} startIcon={<ContentCopyRounded />}>
          {t('Kopyala', 'Copy')}
        </Button>
      </DialogActions>
    </Dialog>
  );
}
