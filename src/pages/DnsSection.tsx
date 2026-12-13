import AddRounded from '@mui/icons-material/AddRounded';
import CloseRounded from '@mui/icons-material/CloseRounded';
import {
  Box,
  Button,
  Checkbox,
  CircularProgress,
  IconButton,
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
import { useState } from 'react';
import { api, type GecitState } from '../api';
import { useNotify } from '../App';
import { formatAgo, useLang, useT } from '../i18n';
import { Section, StatusBadge, SwitchRow } from '../kit';

/** DNS Health Lab: which resolvers are asked, in what order and why, and how
 * each has been doing on this network (from real lookups, plus a measurement
 * when asked for). */
export default function DnsSection({ state, refresh }: { state: GecitState; refresh: () => Promise<void> }) {
  const t = useT();
  const lang = useLang();
  const notify = useNotify();
  const dns = state.dns;
  const [custom, setCustom] = useState('');
  const [checking, setChecking] = useState(false);
  // One list edit at a time: each starts from the list the last one saved.
  const [saving, setSaving] = useState(false);
  const active = dns.resolvers.filter((r) => r.active).map((r) => r.url);

  /** Saves; whether it worked. */
  const set = async (key: string, value: unknown, done?: string): Promise<boolean> => {
    let ok = true;
    try {
      await api.set(key, value);
      if (done) notify(done);
    } catch (e) {
      notify(String(e), 'error');
      ok = false;
    }
    await refresh();
    return ok;
  };

  const toggle = async (url: string, on: boolean) => {
    setSaving(true);
    await set('dns_resolvers', on ? [...active, url] : active.filter((u) => u !== url));
    setSaving(false);
  };

  const add = async () => {
    setChecking(true);
    try {
      const url = await api.checkResolver(custom);
      if (await set('dns_resolvers', [...active, url], t('Çözümleyici eklendi', 'Resolver added'))) setCustom('');
    } catch (e) {
      notify(t('Eklenemedi: {error}', 'Couldn’t add it: {error}', { error: String(e) }), 'error');
    }
    setChecking(false);
  };

  const measure = async () => {
    await api.measureDns();
    await refresh();
  };

  return (
    <Section
      title="DNS"
      description={t(
        'Site adları şifreli olarak bu çözümleyicilere sorulur; en hızlı ve en güvenilir olan önce. Ölçümler yalnızca bu ağda, bu bilgisayarda tutulur; sorulan adlar kaydedilmez.',
        'Site names are asked, encrypted, of these resolvers; the fastest and most reliable first. Measurements stay on this computer, for this network; the names asked aren’t kept.',
      )}
    >
      <SwitchRow
        title={t('Şifreli DNS (DNS over HTTPS)', 'Encrypted DNS (DNS over HTTPS)')}
        description={t('Kapalıyken adlar sistemin DNS’ine sorulur (servis sağlayıcın görebilir ve engelleyebilir).', 'When off, names go to the system’s DNS (your ISP can see and block them).')}
        checked={state.doh}
        onChange={(v) => set('doh', v)}
      />
      <SwitchRow
        title={t('Şifreli DNS yanıt vermezse sistem DNS’ini kullan', 'Use the system’s DNS when encrypted DNS doesn’t answer')}
        description={
          dns.system_fallbacks > 0
            ? t('Bu ağda {n} kez sistem DNS’ine düşüldü (şifresiz).', 'Fell back to the system’s DNS {n} times on this network (unencrypted).', { n: dns.system_fallbacks })
            : t('Kapalıysa şifreli DNS yanıt vermediğinde site açılmaz, ama adlar asla şifresiz gitmez.', 'When off, a site won’t open while encrypted DNS is out, but names never go unencrypted.')
        }
        checked={dns.system_fallback}
        onChange={(v) => set('dns_system_fallback', v)}
        disabled={!state.doh}
        last
      />

      <Stack direction="row" sx={{ alignItems: 'center', justifyContent: 'space-between', gap: 2, mt: 2, mb: 1, flexWrap: 'wrap' }}>
        <Typography variant="body2">
          <Box component="span" sx={{ fontWeight: 600 }}>
            {t('Önce sorulan', 'Asked first')}:
          </Box>{' '}
          {dns.first ?? '—'} <Box component="span" sx={{ color: 'text.secondary' }}>· {reasonText(dns.reason, t)}</Box>
        </Typography>
        {dns.measuring ? (
          <Button variant="outlined" onClick={async () => { await api.cancelDnsMeasure(); await refresh(); }} startIcon={<CircularProgress size={14} color="inherit" />}>
            {t('Durdur', 'Stop')}
          </Button>
        ) : (
          <Button variant="outlined" onClick={measure} disabled={!state.doh}>
            {t('Şimdi ölç', 'Measure now')}
          </Button>
        )}
      </Stack>

      <Box sx={{ border: '1px solid', borderColor: 'line.main', borderRadius: '12px', overflow: 'hidden' }}>
        <Table size="small" aria-label={t('Çözümleyiciler', 'Resolvers')}>
          <TableHead>
            <TableRow>
              <TableCell padding="checkbox" />
              <TableCell>{t('Çözümleyici', 'Resolver')}</TableCell>
              <TableCell align="right">{t('Medyan', 'Median')}</TableCell>
              <TableCell align="right">p95</TableCell>
              <TableCell align="right">{t('Hata', 'Errors')}</TableCell>
              <TableCell align="right">{t('Son', 'Last')}</TableCell>
              <TableCell padding="checkbox" />
            </TableRow>
          </TableHead>
          <TableBody>
            {dns.resolvers.map((r) => {
              const lastActive = r.active && active.length === 1;
              return (
                <TableRow key={r.url}>
                  <TableCell padding="checkbox">
                    <Checkbox
                      size="small"
                      checked={r.active}
                      disabled={lastActive || !state.doh || saving}
                      onChange={(_, v) => toggle(r.url, v)}
                      slotProps={{ input: { 'aria-label': t('{name} kullanılsın', 'Use {name}', { name: r.name }) } }}
                    />
                  </TableCell>
                  <TableCell>
                    <Typography sx={{ fontWeight: 600, fontSize: 14 }}>{r.name}</Typography>
                    <Typography variant="caption" sx={{ color: 'text.secondary', fontFamily: 'ui-monospace, Consolas, monospace' }} className="selectable">
                      {r.url}
                    </Typography>
                  </TableCell>
                  <TableCell align="right" className="tabular-nums">
                    {r.median_ms != null ? `${r.median_ms} ms` : '—'}
                  </TableCell>
                  <TableCell align="right" className="tabular-nums">
                    {r.p95_ms != null ? `${r.p95_ms} ms` : '—'}
                  </TableCell>
                  <TableCell align="right" className="tabular-nums">
                    {r.samples === 0 ? (
                      '—'
                    ) : r.errors === 0 ? (
                      <StatusBadge status="success">0/{r.samples}</StatusBadge>
                    ) : (
                      <Tooltip title={r.timeouts > 0 ? t('{n} zaman aşımı', '{n} timeouts', { n: r.timeouts }) : ''}>
                        <span>
                          <StatusBadge status={r.errors * 2 > r.samples ? 'danger' : 'pending'}>
                            {r.errors}/{r.samples}
                          </StatusBadge>
                        </span>
                      </Tooltip>
                    )}
                  </TableCell>
                  <TableCell align="right" sx={{ color: 'text.secondary', whiteSpace: 'nowrap' }}>
                    {r.last ? formatAgo(r.last, lang) : '—'}
                  </TableCell>
                  <TableCell padding="checkbox">
                    {!r.preset && (
                      <Tooltip title={t('Kaldır', 'Remove')}>
                        <span>
                          <IconButton size="small" disabled={lastActive || saving} aria-label={t('{name} kaldır', 'Remove {name}', { name: r.name })} onClick={() => toggle(r.url, false)}>
                            <CloseRounded sx={{ fontSize: 18 }} />
                          </IconButton>
                        </span>
                      </Tooltip>
                    )}
                  </TableCell>
                </TableRow>
              );
            })}
          </TableBody>
        </Table>
      </Box>

      <Stack
        component="form"
        direction="row"
        onSubmit={(e) => {
          e.preventDefault();
          void add();
        }}
        sx={{ gap: 1, mt: 2, alignItems: 'flex-start' }}
      >
        <TextField
          value={custom}
          onChange={(e) => setCustom(e.target.value)}
          placeholder="https://dns.example/dns-query"
          slotProps={{ htmlInput: { 'aria-label': t('Kendi çözümleyicin (DNS over HTTPS, JSON)', 'Your own resolver (DNS over HTTPS, JSON)'), spellCheck: false } }}
          sx={{ flex: 1, maxWidth: 440 }}
          disabled={!state.doh}
        />
        <Button type="submit" variant="outlined" startIcon={checking ? <CircularProgress size={14} color="inherit" /> : <AddRounded />} disabled={!custom.trim() || checking || saving || !state.doh}>
          {checking ? t('Deneniyor', 'Testing') : t('Ekle', 'Add')}
        </Button>
      </Stack>
      <Typography variant="caption" sx={{ color: 'text.secondary', display: 'block', mt: 0.75 }}>
        {t('Eklemeden önce bir kez denenir. JSON biçimini (application/dns-json) destekleyen bir HTTPS adresi olmalı.', 'It’s tried once before it’s added. It must be an HTTPS address that speaks the JSON format (application/dns-json).')}
      </Typography>
    </Section>
  );
}

/** The backend's reason, in the window's language. */
function reasonText(reason: string, t: ReturnType<typeof useT>): string {
  const m = reason.match(/^fastest without errors \(median (\d+) ms\)$/);
  if (m) return t('hatasız en hızlı (medyan {ms} ms)', 'fastest without errors (median {ms} ms)', { ms: m[1] });
  const b = reason.match(/^best of those measured \(median (\d+) ms, (\d+) of (\d+) failed\)$/);
  if (b) return t('ölçülenlerin en iyisi (medyan {ms} ms, {e}/{n} hata)', 'best of those measured (median {ms} ms, {e} of {n} failed)', { ms: b[1], e: b[2], n: b[3] });
  const f = reason.match(/^every resolver failed \((\d+) of (\d+) questions\)$/);
  if (f) return t('hepsi başarısız ({e}/{n} soru)', 'every resolver failed ({e} of {n} questions)', { e: f[1], n: f[2] });
  if (reason.startsWith('first in the list')) return t('listede ilk; bu ağda henüz ölçülmedi', 'first in the list; not measured on this network yet');
  return reason;
}
