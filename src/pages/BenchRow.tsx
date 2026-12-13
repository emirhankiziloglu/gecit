import { Box, Button, CircularProgress, Table, TableBody, TableCell, TableHead, TableRow, Typography } from '@mui/material';
import { useState } from 'react';
import { api, type Bench, type BenchRoute, type GecitState } from '../api';
import { useNotify } from '../App';
import { useT } from '../i18n';
import { SettingRow } from '../kit';

/** The optional speed test: started only here, bounded, and reported as
 * measured (no "faster" claims). */
export default function BenchRow({ state }: { state: GecitState }) {
  const t = useT();
  const notify = useNotify();
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<Bench | null>(null);

  const run = async () => {
    setBusy(true);
    setResult(null);
    try {
      setResult(await api.bench());
    } catch (e) {
      notify(String(e), 'error');
    }
    setBusy(false);
  };

  const ms = (v: number | null) => (v == null ? t('bilinmiyor', 'unknown') : `${v} ms`);
  const row = (name: string, r: BenchRoute) => (
    <TableRow key={name}>
      <TableCell sx={{ fontWeight: 600 }}>{name}</TableCell>
      <TableCell align="right" className="tabular-nums">
        {r.ok}/{r.ok + r.failed}
      </TableCell>
      <TableCell align="right" className="tabular-nums">
        {ms(r.setup_median_ms)}
      </TableCell>
      <TableCell align="right" className="tabular-nums">
        {ms(r.setup_p95_ms)}
      </TableCell>
      <TableCell align="right" className="tabular-nums">
        {r.throughput_median_kbps == null ? t('bilinmiyor', 'unknown') : `${(r.throughput_median_kbps / 1000).toFixed(1)} MB/s`}
      </TableCell>
    </TableRow>
  );

  return (
    <>
      <SettingRow
        title={t('Hız testi (isteğe bağlı)', 'Speed test (optional)')}
        description={t(
          'Aynı küçük dosya (500 kB) Cloudflare’in hız testi sunucusundan beşer kez indirilir: doğrudan ve TRustDPI üzerinden. Toplam yaklaşık 5 MB. Yalnızca sen başlatınca çalışır.',
          'The same small file (500 kB) is downloaded five times each from Cloudflare’s speed test server: directly and through TRustDPI. About 5 MB in all. It runs only when you start it.',
        )}
        control={
          busy ? (
            <Button variant="outlined" onClick={() => api.cancelBench()} startIcon={<CircularProgress size={14} color="inherit" />}>
              {t('Durdur', 'Stop')}
            </Button>
          ) : (
            <Button variant="outlined" onClick={run} disabled={!state.running}>
              {t('Testi başlat', 'Start the test')}
            </Button>
          )
        }
      />
      {result && (
        <Box sx={{ pb: 2 }}>
          <Box sx={{ border: '1px solid', borderColor: 'line.main', borderRadius: '12px', overflow: 'auto' }}>
            <Table size="small" aria-label={t('Hız testi sonucu', 'Speed test result')}>
              <TableHead>
                <TableRow>
                  <TableCell>{t('Yol', 'Route')}</TableCell>
                  <TableCell align="right">{t('Başarılı', 'Succeeded')}</TableCell>
                  <TableCell align="right">{t('Kurulum (medyan)', 'Setup (median)')}</TableCell>
                  <TableCell align="right">{t('Kurulum (p95)', 'Setup (p95)')}</TableCell>
                  <TableCell align="right">{t('Hız (medyan)', 'Speed (median)')}</TableCell>
                </TableRow>
              </TableHead>
              <TableBody>
                {row(t('Doğrudan', 'Direct'), result.direct)}
                {row('TRustDPI', result.trustdpi)}
              </TableBody>
            </Table>
          </Box>
          <Typography variant="caption" sx={{ color: 'text.secondary', display: 'block', mt: 1 }}>
            {t('{n} örnek/yol · {mb} MB kullanıldı · {server}', '{n} samples per route · {mb} MB used · {server}', {
              n: result.samples,
              mb: (result.bytes_used / 1_000_000).toFixed(1),
              server: result.server,
            })}
            {result.cancelled ? ` · ${t('durduruldu', 'stopped')}` : ''}
          </Typography>
          <Typography variant="caption" sx={{ color: 'text.secondary', display: 'block' }}>
            {t(
              'Kurulum: bağlantı, TLS ve ilk bayta kadar geçen süre. Test sunucusu engelli değil: bu, TRustDPI’ın kendi maliyetini gösterir, engelli bir sitenin ne kadar hızlandığını değil. İki yol adı farklı çözer (TRustDPI DoH ile).',
              'Setup: connection, TLS and time to the first byte. The test server isn’t blocked: this shows TRustDPI’s own cost, not how much faster a blocked site gets. The routes look the name up differently (TRustDPI over DoH).',
            )}
          </Typography>
          {[...result.direct.errors, ...result.trustdpi.errors].length > 0 && (
            <Typography variant="caption" sx={{ color: 'error.main', display: 'block' }}>
              {[...new Set([...result.direct.errors, ...result.trustdpi.errors])].join(' · ')}
            </Typography>
          )}
        </Box>
      )}
    </>
  );
}
