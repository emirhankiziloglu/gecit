import CheckRounded from '@mui/icons-material/CheckRounded';
import { Alert, Box, Button, Card, CircularProgress, Radio, Stack, Typography } from '@mui/material';
import { api, BYPASSES, type Strategy } from '../api';
import type { PageProps } from '../App';
import { useNotify } from '../App';
import { formatAgo, strategyText, useLang, useT } from '../i18n';
import { PageHeader, Section, StatusBadge, SwitchRow } from '../kit';

export default function Method({ state, refresh }: PageProps) {
  const t = useT();
  const lang = useLang();
  const notify = useNotify();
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

  const setAuto = async (v: boolean) => {
    await api.set('auto_strategy', v);
    await refresh();
  };

  const test = async () => {
    await api.runProbe();
    await refresh();
  };

  const rowFor = (s: Strategy) => probe.rows.find((r) => r.strategy === s);
  const direct = rowFor('none');
  const blockedHere = probe.blocked;

  return (
    <>
      <PageHeader
        title={t('Yöntem', 'Method')}
        subtitle={t(
          'Servis sağlayıcının filtresini aşmanın dört yolu. Geçit dördünü de Discord’un üç servisinde aynı anda dener, test yaklaşık bir saniye sürer.',
          'Four ways around your ISP’s filter. Geçit tries all four on three Discord services at once, which takes about a second.',
        )}
        actions={
          <Button variant="contained" onClick={test} disabled={probe.running} startIcon={probe.running ? <CircularProgress size={16} color="inherit" /> : undefined}>
            {probe.running ? t('Test ediliyor', 'Testing') : t('Şimdi test et', 'Test now')}
          </Button>
        }
      />

      <Stack sx={{ gap: 3 }}>
        <Section>
          <SwitchRow
            title={t('En iyi yöntemi otomatik seç', 'Pick the best method automatically')}
            description={t('Geçit her açılışta yöntemleri dener ve çalışan ilkini kullanır. Elle bir yöntem seçersen bu kapanır.', 'Geçit tests the methods every time it starts and uses the first one that works. Choosing one yourself turns this off.')}
            checked={state.auto_strategy}
            onChange={setAuto}
            last
          />
        </Section>

        {probe.at && (
          <Alert severity={blockedHere === false ? 'info' : probe.best ? 'success' : 'error'}>
            {blockedHere === false
              ? t('Bu bağlantıda Discord engelli değil, Geçit’e ihtiyacın olmayabilir.', 'Discord isn’t blocked on this connection, so you may not need Geçit.')
              : probe.best
                ? t('Discord bu bağlantıda engelli, “{method}” yöntemi engeli aşıyor.', 'Discord is blocked on this connection, and “{method}” gets past the block.', { method: strategyText(probe.best, lang).name })
                : t('Discord engelli ve hiçbir yöntem işe yaramadı. Servis sağlayıcın Discord’un IP adreslerini de engelliyor olabilir. Bunu ancak bir VPN aşar.', 'Discord is blocked and no method worked. Your ISP may be blocking Discord’s IP addresses too, and only a VPN gets past that.')}{' '}
            <Typography component="span" variant="body2" sx={{ color: 'inherit', opacity: 0.8 }}>
              ({formatAgo(probe.at, lang)})
            </Typography>
          </Alert>
        )}

        <Card>
          <Box role="radiogroup" aria-label={t('Yöntem', 'Method')}>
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
                    px: 3,
                    py: 2.25,
                    cursor: selected ? 'default' : 'pointer',
                    borderTop: i === 0 ? 'none' : '1px solid',
                    borderColor: 'line.main',
                    transition: 'background-color 120ms',
                    ...(selected
                      ? { bgcolor: 'background.muted' }
                      : { '&:hover': { bgcolor: 'rgba(24,24,27,.03)', ...theme.applyStyles('dark', { bgcolor: 'rgba(250,250,250,.04)' }) } }),
                  })}
                >
                  <Radio checked={selected} value={s} onChange={() => pick(s)} slotProps={{ input: { 'aria-label': text.name } }} sx={{ p: 0.25, mt: -0.25, alignSelf: 'flex-start' }} />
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
                      <Stack direction="row" sx={{ gap: 1, mt: 1.25, flexWrap: 'wrap' }}>
                        {row.results.map((r) => (
                          <StatusBadge key={r.host} status={r.outcome === 'ok' ? 'success' : r.outcome === 'blocked' ? 'danger' : 'pending'}>
                            {r.host}
                            {r.outcome === 'ok' ? ` · ${r.ms} ms` : r.outcome === 'blocked' ? ` · ${t('engellendi', 'blocked')}` : ` · ${t('bağlantı yok', 'no connection')}`}
                          </StatusBadge>
                        ))}
                      </Stack>
                    )}
                  </Box>
                  {works && (
                    <CheckRounded sx={{ color: 'success.main', alignSelf: 'center' }} aria-label={t('Çalışıyor', 'Works')} />
                  )}
                </Stack>
              );
            })}
          </Box>
        </Card>

        {direct && (
          <Typography variant="body2" sx={{ color: 'text.secondary' }}>
            {t('Doğrudan (değişiklik yapmadan)', 'Direct (unchanged)')}:{' '}
            {direct.results.map((r) => `${r.host} ${r.outcome === 'ok' ? t('açık', 'open') : r.outcome === 'blocked' ? t('engelli', 'blocked') : t('bağlantı yok', 'no connection')}`).join(' · ')}
          </Typography>
        )}

        <Section title={t('Nasıl çalışır?', 'How does it work?')}>
          <Typography sx={{ color: 'text.secondary', maxWidth: 720 }}>
            {t(
              'Servis sağlayıcının DPI cihazı, TLS bağlantısının ilk mesajındaki sunucu adına (SNI) bakar ve Discord’u görünce bağlantıyı keser. Geçit bu mesajı adın ortasından ikiye böler. Cihaz adı bütün olarak göremez, Discord ise mesajı eksiksiz alır. Şifrelemeye dokunulmaz, Geçit de trafiğini okuyamaz.',
              'Your ISP’s DPI box looks at the server name (SNI) in the first message of a TLS connection and cuts the connection when it sees Discord. Geçit splits that message in the middle of the name. The box never sees the whole name, while Discord still receives the full message. Encryption stays intact, and Geçit can’t read your traffic.',
            )}
          </Typography>
        </Section>
      </Stack>
    </>
  );
}
