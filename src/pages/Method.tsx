import CheckRounded from '@mui/icons-material/CheckRounded';
import ExpandMoreRounded from '@mui/icons-material/ExpandMoreRounded';
import { Box, Button, CircularProgress, Collapse, Radio, Stack, Typography } from '@mui/material';
import { useState } from 'react';
import { api, BYPASSES, type GecitState, type ProbeResult, type Strategy } from '../api';
import { useNotify } from '../App';
import { formatAgo, strategyText, useLang, useT } from '../i18n';
import { Section, SettingRow, StatusBadge, SwitchRow, type Status } from '../kit';

function outcomeBadge(r: ProbeResult, t: ReturnType<typeof useT>): { status: Status; text: string } {
  if (r.outcome === 'ok') return { status: 'success', text: `${r.host} · ${r.ms} ms` };
  if (r.outcome === 'blocked') return { status: 'danger', text: `${r.host} · ${t('engellendi', 'blocked')}` };
  return { status: 'pending', text: `${r.host} · ${t('bağlantı yok', 'no connection')}` };
}

/** The bypass method: automatic choice, what's used now and whether it works,
 * a new test; the four ways with their results under "Ayrıntılar". Lives in
 * Settings: most people never change it. */
export default function MethodSection({ state, refresh }: { state: GecitState; refresh: () => Promise<void> }) {
  const t = useT();
  const lang = useLang();
  const notify = useNotify();
  const [open, setOpen] = useState(false);
  const { probe } = state;

  const pick = async (s: Strategy) => {
    try {
      await api.set('strategy', s);
      notify(`${t('Yöntem', 'Method')}: ${strategyText(s, lang).name}`);
    } catch (e) {
      notify(String(e), 'error');
    }
    await refresh();
  };

  const test = async () => {
    await api.runProbe();
    await refresh();
  };

  const rowFor = (s: Strategy) => probe.rows.find((r) => r.strategy === s);
  const current = rowFor(state.strategy);
  const currentWorks = current ? current.results.length > 0 && current.results.every((r) => r.outcome === 'ok') : null;
  const fastest = current?.results.reduce<number | null>((m, r) => (r.ms != null && (m == null || r.ms > m) ? r.ms : m), null);
  const direct = rowFor('none');

  // One sentence about this connection, readable in both themes.
  let verdict: { status: Status; text: string };
  if (probe.running) verdict = { status: 'pending', text: t('Yöntemler deneniyor…', 'Trying the methods…') };
  else if (!probe.at) verdict = { status: 'neutral', text: t('Henüz test edilmedi.', 'Not tested yet.') };
  else if (probe.blocked === false) verdict = { status: 'info', text: t('Bu bağlantıda Discord engelli değil.', 'Discord isn’t blocked on this connection.') };
  else if (currentWorks) verdict = { status: 'success', text: t('Discord engelli; bu yöntem engeli aşıyor.', 'Discord is blocked; this method gets past it.') };
  else if (probe.best) verdict = { status: 'danger', text: t('Bu yöntem işe yaramıyor; “{method}” yarıyor.', 'This method doesn’t work; “{method}” does.', { method: strategyText(probe.best, lang).name }) };
  else verdict = { status: 'danger', text: t('Hiçbir yöntem işe yaramadı. Adresler de engelli olabilir; WARP deneyebilirsin.', 'No method worked. The addresses may be blocked too; try WARP.') };

  return (
    <Section
      title={t('Yöntem', 'Method')}
      description={t('TRustDPI engeli aşmak için bağlantının ilk mesajını böler. En iyi yolu kendisi seçer.', 'TRustDPI splits the first message of each connection to get past the block, and picks the best way itself.')}
    >
      <SettingRow
        title={strategyText(state.strategy, lang).name}
        description={
          <Stack component="span" direction="row" sx={{ alignItems: 'center', gap: 1, flexWrap: 'wrap', mt: 0.5 }}>
            <StatusBadge status={verdict.status}>{verdict.text}</StatusBadge>
            {probe.at && !probe.running && (
              <Typography component="span" variant="body2" sx={{ color: 'text.secondary' }}>
                {currentWorks && fastest != null ? `${fastest} ms · ` : ''}
                {formatAgo(probe.at, lang)}
              </Typography>
            )}
          </Stack>
        }
        control={
          <Stack direction="row" sx={{ gap: 1 }}>
            {!currentWorks && probe.best && probe.best !== state.strategy && !probe.running && (
              <Button variant="outlined" onClick={() => pick(probe.best!)}>
                {t('Ona geç', 'Switch to it')}
              </Button>
            )}
            <Button variant="outlined" onClick={test} disabled={probe.running} startIcon={probe.running ? <CircularProgress size={14} color="inherit" /> : undefined}>
              {probe.running ? t('Test ediliyor', 'Testing') : t('Yeniden test et', 'Test again')}
            </Button>
          </Stack>
        }
      />
      <SwitchRow
        title={t('En iyi yöntemi otomatik seç', 'Pick the best method automatically')}
        description={t('Her açılışta dener ve çalışan ilkini kullanır. Elle seçince kapanır.', 'Tests at every start and uses the first that works. Picking one yourself turns this off.')}
        checked={state.auto_strategy}
        onChange={async (v) => {
          await api.set('auto_strategy', v);
          await refresh();
        }}
        last
      />

      <Button
        variant="text"
        onClick={() => setOpen((o) => !o)}
        aria-expanded={open}
        endIcon={<ExpandMoreRounded sx={{ transform: open ? 'rotate(180deg)' : 'none', transition: 'transform 150ms' }} />}
        sx={{ mt: 1, ml: -1 }}
      >
        {open ? t('Ayrıntıları gizle', 'Hide details') : t('Ayrıntılar: dört yol ve sonuçları', 'Details: the four ways and their results')}
      </Button>
      <Collapse in={open} unmountOnExit>
        <Box role="radiogroup" aria-label={t('Yöntem', 'Method')} sx={{ mt: 1.5, border: '1px solid', borderColor: 'line.main', borderRadius: '12px', overflow: 'hidden' }}>
          {BYPASSES.map((s, i) => {
            const text = strategyText(s, lang);
            const row = rowFor(s);
            const selected = state.strategy === s;
            const works = row && row.results.length > 0 && row.results.every((r) => r.outcome === 'ok');
            return (
              <Stack
                key={s}
                direction="row"
                onClick={() => !selected && pick(s)}
                sx={(theme) => ({
                  gap: 1.5,
                  px: 2,
                  py: 1.75,
                  cursor: selected ? 'default' : 'pointer',
                  borderTop: i === 0 ? 'none' : '1px solid',
                  borderColor: 'line.main',
                  ...(selected
                    ? { bgcolor: 'background.muted' }
                    : { '&:hover': { bgcolor: 'rgba(24,24,27,.03)', ...theme.applyStyles('dark', { bgcolor: 'rgba(250,250,250,.04)' }) } }),
                })}
              >
                <Radio checked={selected} value={s} onChange={() => pick(s)} slotProps={{ input: { 'aria-label': text.name } }} sx={{ p: 0.25, alignSelf: 'flex-start' }} />
                <Box sx={{ flex: 1, minWidth: 0 }}>
                  <Stack direction="row" sx={{ alignItems: 'center', gap: 1, flexWrap: 'wrap' }}>
                    <Typography sx={{ fontWeight: 600 }}>{text.name}</Typography>
                    <Typography variant="caption" sx={{ color: 'text.secondary', fontFamily: 'ui-monospace, Consolas, monospace' }}>
                      {s}
                    </Typography>
                    {probe.best === s && <StatusBadge status="info">{t('Önerilen', 'Recommended')}</StatusBadge>}
                  </Stack>
                  <Typography variant="body2" sx={{ color: 'text.secondary', mt: 0.25 }}>
                    {text.desc}
                  </Typography>
                  {row && (
                    <Stack direction="row" sx={{ gap: 1, mt: 1, flexWrap: 'wrap' }}>
                      {row.results.map((r) => {
                        const b = outcomeBadge(r, t);
                        return (
                          <StatusBadge key={r.host} status={b.status}>
                            {b.text}
                          </StatusBadge>
                        );
                      })}
                    </Stack>
                  )}
                </Box>
                {works && <CheckRounded sx={{ color: 'success.main', alignSelf: 'center' }} aria-label={t('Çalışıyor', 'Works')} />}
              </Stack>
            );
          })}
        </Box>
        {direct && (
          <Typography variant="body2" sx={{ mt: 1.5 }}>
            <Box component="span" sx={{ fontWeight: 600 }}>
              {t('Hiçbir şey yapmadan', 'With nothing changed')}:
            </Box>{' '}
            {direct.results.map((r) => `${r.host} ${r.outcome === 'ok' ? t('açık', 'open') : r.outcome === 'blocked' ? t('engelli', 'blocked') : t('bağlantı yok', 'no connection')}`).join(' · ')}
          </Typography>
        )}
        <Typography variant="body2" sx={{ color: 'text.secondary', mt: 1.5, maxWidth: 720 }}>
          {t(
            'Nasıl çalışır? Servis sağlayıcının cihazı bağlantının ilk mesajındaki site adına bakar ve engelli bir ad görünce bağlantıyı keser. TRustDPI bu mesajı adın ortasından böler: cihaz adı bütün olarak göremez, site ise mesajı eksiksiz alır. Şifrelemeye dokunulmaz.',
            'How does it work? Your ISP’s box reads the site name in the first message of a connection and cuts it when the name is blocked. TRustDPI splits that message in the middle of the name: the box never sees the whole name, while the site still gets the full message. Encryption isn’t touched.',
          )}
        </Typography>
      </Collapse>
    </Section>
  );
}
