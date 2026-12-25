import CheckCircleRounded from '@mui/icons-material/CheckCircleRounded';
import ContentCopyRounded from '@mui/icons-material/ContentCopyRounded';
import ErrorRounded from '@mui/icons-material/ErrorRounded';
import FileDownloadRounded from '@mui/icons-material/FileDownloadRounded';
import RemoveCircleOutlineRounded from '@mui/icons-material/RemoveCircleOutlineRounded';
import WarningRounded from '@mui/icons-material/WarningRounded';
import { Box, Button, CircularProgress, Collapse, Dialog, DialogActions, DialogContent, DialogTitle, Stack, Typography } from '@mui/material';
import { useEffect, useState, type ReactNode } from 'react';
import { api, type Doctor, type DoctorStep } from './api';
import { useNotify } from './App';
import { useT } from './i18n';
import { CoverageTable } from './pages/Apps';

type T = ReturnType<typeof useT>;

function title(id: string, t: T): string {
  switch (id) {
    case 'listener':
      return t('TRustDPI’ın portu', 'TRustDPI’s port');
    case 'system_proxy':
      return t('Sistem proxy ayarı', 'The system proxy setting');
    case 'resolver':
      return 'DNS';
    case 'tcp_tls':
      return t('Engelli bir siteye bağlantı (TCP + TLS)', 'Connecting to a blocked site (TCP + TLS)');
    case 'provider':
      return t('Ağ ve servis sağlayıcı', 'Network and provider');
    case 'self_test':
      return t('Uçtan uca: TRustDPI üzerinden discord.com', 'End to end: discord.com through TRustDPI');
    case 'stale_proxy':
      return t('Kalmış proxy ayarı', 'A leftover proxy setting');
    case 'foreign_proxy':
      return t('Başka bir proxy', 'Another proxy');
    case 'packet_tool':
      return t('Başka bir DPI aracı (GoodbyeDPI, zapret)', 'Another DPI tool (GoodbyeDPI, zapret)');
    case 'port':
      return t('Port çakışması', 'A port conflict');
    case 'captive_portal':
      return t('Wi‑Fi giriş sayfası', 'A Wi‑Fi sign-in page');
    default:
      return id;
  }
}

function Icon({ status }: { status: DoctorStep['status'] }) {
  const sx = { fontSize: 20, mt: '1px' };
  if (status === 'ok') return <CheckCircleRounded sx={{ ...sx, color: 'success.main' }} />;
  if (status === 'warn') return <WarningRounded sx={{ ...sx, color: 'warning.main' }} />;
  if (status === 'fail') return <ErrorRounded sx={{ ...sx, color: 'error.main' }} />;
  return <RemoveCircleOutlineRounded sx={{ ...sx, color: 'text.disabled' }} />;
}

function StepRow({ step, last, action }: { step: DoctorStep; last?: boolean; action?: ReactNode }) {
  const t = useT();
  return (
    <Stack direction="row" sx={{ gap: 1.5, py: 1.25, borderBottom: last ? 'none' : '1px solid', borderColor: 'line.main' }}>
      <Icon status={step.status} />
      <Box sx={{ flex: 1, minWidth: 0 }}>
        <Stack direction="row" sx={{ gap: 1, alignItems: 'baseline', flexWrap: 'wrap' }}>
          <Typography sx={{ fontWeight: 600, fontSize: 14 }}>{title(step.id, t)}</Typography>
          {step.ms != null && (
            <Typography variant="caption" className="tabular-nums" sx={{ color: 'text.secondary' }}>
              {step.ms} ms
            </Typography>
          )}
        </Stack>
        {step.detail && (
          <Typography variant="body2" className="selectable" sx={{ color: 'text.secondary', wordBreak: 'break-word' }}>
            {step.detail}
          </Typography>
        )}
      </Box>
      {action}
    </Stack>
  );
}

/** Doctor: made when opened (a few seconds: the methods are tested afresh).
 * The timeline, the conflicts, the programs, and the report to copy or save. */
export default function DiagnosticsDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const t = useT();
  const notify = useNotify();
  const [doctor, setDoctor] = useState<Doctor | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [showReport, setShowReport] = useState(false);

  const run = () => {
    let live = true;
    setDoctor(null);
    setFailed(null);
    api
      .doctor()
      .then((d) => live && setDoctor(d))
      .catch((e) => live && setFailed(String(e)));
    return () => {
      live = false;
    };
  };

  useEffect(() => {
    if (!open) return;
    return run();
  }, [open]);

  const copy = async () => {
    if (!doctor) return;
    try {
      await navigator.clipboard.writeText(doctor.report);
      notify(t('Rapor kopyalandı', 'Report copied'));
    } catch {
      notify(t('Kopyalanamadı; metni seçip kopyalayabilirsin', 'Couldn’t copy; you can select the text and copy it'), 'error');
    }
  };

  const save = async () => {
    if (!doctor) return;
    try {
      const path = await api.exportDoctor(JSON.stringify(doctor, null, 1));
      notify(t('Kaydedildi: {path}', 'Saved: {path}', { path }));
    } catch (e) {
      notify(String(e), 'error');
    }
  };

  const restore = async () => {
    try {
      await api.restoreProxy();
      notify(t('Proxy ayarı geri alındı', 'The proxy setting was put back'));
      run();
    } catch (e) {
      notify(String(e), 'error');
    }
  };

  const conflictAction = (s: DoctorStep): ReactNode => {
    if (s.status === 'ok' || s.status === 'skip') return undefined;
    if (s.id === 'stale_proxy')
      return (
        <Button size="small" variant="outlined" onClick={restore}>
          {t('Ayarı geri al', 'Put it back')}
        </Button>
      );
    if (s.id === 'captive_portal')
      return (
        <Button size="small" variant="outlined" onClick={() => api.openUrl('http://www.msftconnecttest.com/redirect')}>
          {t('Giriş sayfasını aç', 'Open the sign-in page')}
        </Button>
      );
    return undefined;
  };

  const found = doctor?.conflicts.filter((c) => c.status === 'warn' || c.status === 'fail') ?? [];
  const sectionTitle = (s: string) => (
    <Typography sx={{ fontWeight: 700, fontSize: 13, textTransform: 'uppercase', letterSpacing: '.04em', color: 'text.secondary', mt: 2.5, mb: 0.5 }}>{s}</Typography>
  );

  return (
    <Dialog open={open} onClose={onClose} maxWidth="md" fullWidth>
      <DialogTitle sx={{ fontWeight: 700 }}>{t('Doktor', 'Doctor')}</DialogTitle>
      <DialogContent>
        <Typography variant="body2" sx={{ color: 'text.secondary' }}>
          {t(
            'Bağlantının izlediği yol adım adım, sık görülen çakışmalar ve programlar. Rapor ve JSON dosyası ziyaret ettiğin siteleri ve IP adresini içermez.',
            'The path a connection takes, step by step, the usual conflicts, and the programs. The report and the JSON file hold neither the sites you visit nor your IP address.',
          )}
        </Typography>
        {doctor ? (
          <>
            {sectionTitle(t('Adımlar', 'Steps'))}
            {doctor.steps.map((s, i) => (
              <StepRow key={s.id} step={s} last={i === doctor.steps.length - 1} />
            ))}
            {sectionTitle(found.length ? t('Çakışmalar ({n})', 'Conflicts ({n})', { n: found.length }) : t('Çakışma yok', 'No conflicts'))}
            {doctor.conflicts.map((s, i) => (
              <StepRow key={s.id} step={s} last={i === doctor.conflicts.length - 1} action={conflictAction(s)} />
            ))}
            {sectionTitle(t('Programlar', 'Programs'))}
            <CoverageTable apps={doctor.apps} warp={doctor.warp} />
            <Button size="small" onClick={() => setShowReport((v) => !v)} sx={{ mt: 2 }}>
              {showReport ? t('Rapor metnini gizle', 'Hide the report text') : t('Rapor metnini göster', 'Show the report text')}
            </Button>
            <Collapse in={showReport}>
              <Box
                component="pre"
                className="selectable"
                sx={{
                  m: 0,
                  mt: 1,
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
                  maxHeight: 320,
                  overflow: 'auto',
                }}
              >
                {doctor.report}
              </Box>
            </Collapse>
          </>
        ) : failed ? (
          <Typography sx={{ color: 'error.main', mt: 2 }}>{t('Rapor oluşturulamadı: {error}', 'Couldn’t make the report: {error}', { error: failed })}</Typography>
        ) : (
          <Stack direction="row" sx={{ alignItems: 'center', gap: 1.5, py: 3 }}>
            <CircularProgress size={20} />
            <Typography sx={{ color: 'text.secondary' }}>{t('Yöntemler deneniyor, birkaç saniye sürer…', 'Trying the methods, a few seconds…')}</Typography>
          </Stack>
        )}
      </DialogContent>
      <DialogActions sx={{ px: 3, pb: 2.5, gap: 1, flexWrap: 'wrap' }}>
        <Button variant="outlined" onClick={onClose}>
          {t('Kapat', 'Close')}
        </Button>
        <Button variant="outlined" onClick={save} disabled={!doctor} startIcon={<FileDownloadRounded />}>
          {t('JSON olarak kaydet', 'Save as JSON')}
        </Button>
        <Button variant="contained" onClick={copy} disabled={!doctor} startIcon={<ContentCopyRounded />}>
          {t('Raporu kopyala', 'Copy the report')}
        </Button>
      </DialogActions>
    </Dialog>
  );
}
