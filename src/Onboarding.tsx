import { Box, Button, CircularProgress, Dialog, DialogActions, DialogContent, Radio, Stack, Typography } from '@mui/material';
import { useState } from 'react';
import { api, type GecitState } from './api';
import { useNotify } from './App';
import { strategyText, useLang, useT } from './i18n';
import { Logo, StatusBadge, SwitchRow } from './kit';

/** The first-run guide: what TRustDPI does and doesn't, which sites, and a
 * test of this network. Shown once (Skip counts); settings change later in
 * the window as usual. */
export default function Onboarding({ state, refresh }: { state: GecitState; refresh: () => Promise<void> }) {
  const t = useT();
  const lang = useLang();
  const notify = useNotify();
  const [step, setStep] = useState(0);
  const [tested, setTested] = useState(false);

  const set = async (key: string, value: unknown) => {
    try {
      await api.set(key, value);
    } catch (e) {
      notify(String(e), 'error');
    }
    await refresh();
  };

  const finish = () => set('onboarded', true);

  const test = async () => {
    setTested(true);
    await api.runProbe();
    await refresh();
  };

  const p = state.probe;
  const steps = 3;

  return (
    <Dialog open maxWidth="sm" fullWidth aria-labelledby="onboarding-title">
      <DialogContent sx={{ pt: 3 }}>
        <Stack direction="row" sx={{ alignItems: 'center', gap: 1.5, mb: 2 }}>
          <Logo size={32} />
          <Typography variant="caption" sx={{ color: 'text.secondary' }}>
            {t('Adım {n}/{all}', 'Step {n} of {all}', { n: step + 1, all: steps })}
          </Typography>
        </Stack>

        {step === 0 && (
          <>
            <Typography id="onboarding-title" variant="h6" sx={{ fontWeight: 700 }}>
              {t('TRustDPI’a hoş geldin', 'Welcome to TRustDPI')}
            </Typography>
            <Typography variant="body2" sx={{ color: 'text.secondary', mt: 1 }}>
              {t(
                'TRustDPI bu bilgisayarda çalışan küçük bir proxy’dir: engelli bir siteye bağlanırken servis sağlayıcının filtresinin okuduğu ilk mesajı (TLS ClientHello) böler, filtre site adını göremez. Siteyle aranda başka bir sunucu yoktur.',
                'TRustDPI is a small proxy on this computer: when connecting to a blocked site, it splits the first message your ISP’s filter reads (the TLS ClientHello), so the filter can’t see the site’s name. There’s no server between you and the site.',
              )}
            </Typography>
            <Typography sx={{ fontWeight: 600, mt: 2 }}>{t('Ne yapmaz', 'What it doesn’t do')}</Typography>
            <Box component="ul" sx={{ m: 0, mt: 0.5, pl: 2.5, color: 'text.secondary', typography: 'body2' }}>
              <li>{t('VPN değildir: IP adresini gizlemez, trafiği şifrelemez.', 'It isn’t a VPN: it doesn’t hide your IP address or encrypt your traffic.')}</li>
              <li>{t('Sesli sohbet ve oyun trafiği (UDP) TRustDPI’dan geçmez.', 'Voice and game traffic (UDP) doesn’t go through it.')}</li>
              <li>{t('Program bazında değil, site adına göre çalışır; sistem proxy ayarına uymayan programlar onu kullanmaz.', 'It works by site name, not by program; programs that ignore the system proxy setting don’t use it.')}</li>
            </Box>
            <Typography variant="body2" sx={{ color: 'text.secondary', mt: 1.5 }}>
              {t(
                'Bunlar için isteğe bağlı harici bir sağlayıcı var: Cloudflare WARP (ayrıca kurulur, TRustDPI’ın parçası değildir). Hesap gerekmez; TRustDPI onsuz da tam çalışır.',
                'For those there’s an optional external provider: Cloudflare WARP (installed separately, not part of TRustDPI). No account is needed; TRustDPI works fully without it.',
              )}
            </Typography>
          </>
        )}

        {step === 1 && (
          <>
            <Typography id="onboarding-title" variant="h6" sx={{ fontWeight: 700 }}>
              {t('Hangi siteler TRustDPI’dan geçsin?', 'Which sites go through TRustDPI?')}
            </Typography>
            <Box role="radiogroup" sx={{ mt: 1.5, border: '1px solid', borderColor: 'line.main', borderRadius: '12px', overflow: 'hidden' }}>
              {[
                { all: true, title: t('Standart (sürücüsüz): tüm siteler', 'Standard (driverless): every site'), desc: t('Liste tutmazsın: engelli siteler açılır, diğerleri eskisi gibi çalışır.', 'No list to keep: blocked sites open, the rest work as before.') },
                { all: false, title: t('Özel: yalnızca seçtiğim siteler', 'Custom: only the sites I choose'), desc: t('Discord, Roblox ve Wattpad hazır; listeyi Siteler sayfasında değiştirirsin.', 'Discord, Roblox and Wattpad to start with; change the list on the Sites page.') },
              ].map((o, i) => (
                <Stack
                  key={String(o.all)}
                  direction="row"
                  onClick={() => state.route_all !== o.all && set('route_all', o.all)}
                  sx={{ gap: 1.5, px: 2, py: 1.5, cursor: 'pointer', borderTop: i === 0 ? 'none' : '1px solid', borderColor: 'line.main', bgcolor: state.route_all === o.all ? 'background.muted' : undefined }}
                >
                  <Radio checked={state.route_all === o.all} onChange={() => set('route_all', o.all)} slotProps={{ input: { 'aria-label': o.title } }} sx={{ p: 0.25, alignSelf: 'flex-start' }} />
                  <Box>
                    <Stack direction="row" sx={{ alignItems: 'center', gap: 1 }}>
                      <Typography sx={{ fontWeight: 600 }}>{o.title}</Typography>
                      {o.all && <StatusBadge status="info">{t('Önerilen', 'Recommended')}</StatusBadge>}
                    </Stack>
                    <Typography variant="body2" sx={{ color: 'text.secondary' }}>
                      {o.desc}
                    </Typography>
                  </Box>
                </Stack>
              ))}
            </Box>
            <Box sx={{ mt: 1 }}>
              <SwitchRow
                title={t('Oyun güvenli modu', 'Gaming Safe Mode')}
                description={t('Steam, Epic, Riot gibi oyun servislerinin siteleri TRustDPI’a uğramaz. Oyun oynuyorsan aç.', 'Game services’ sites (Steam, Epic, Riot…) stay out of TRustDPI. Turn on if you play games.')}
                checked={state.gaming_safe}
                onChange={(v) => set('gaming_safe', v)}
                last
              />
            </Box>
          </>
        )}

        {step === 2 && (
          <>
            <Typography id="onboarding-title" variant="h6" sx={{ fontWeight: 700 }}>
              {t('Bu ağı test et', 'Test this network')}
            </Typography>
            <Typography variant="body2" sx={{ color: 'text.secondary', mt: 1 }}>
              {t(
                'TRustDPI her yöntemi Discord’un sunucularında dener ve çalışanı seçer. Birkaç saniye sürer; ağ değişince kendiliğinden tekrarlanır.',
                'TRustDPI tries each method on Discord’s servers and picks one that works. It takes a few seconds, and runs again by itself when the network changes.',
              )}
            </Typography>
            <Box sx={{ mt: 2, p: 2, borderRadius: '12px', bgcolor: 'background.muted', border: '1px solid', borderColor: 'line.main' }} role="status">
              {p.running ? (
                <Stack direction="row" sx={{ alignItems: 'center', gap: 1.5 }}>
                  <CircularProgress size={18} />
                  <Typography>{t('Yöntemler deneniyor…', 'Trying the methods…')}</Typography>
                </Stack>
              ) : !tested && !p.at ? (
                <Button variant="contained" onClick={test} disabled={!state.running}>
                  {t('Testi başlat', 'Start the test')}
                </Button>
              ) : p.blocked === false ? (
                <Typography>{t('Bu ağda engel görünmüyor. TRustDPI hazır; engel olursa devreye girer.', 'Nothing looks blocked on this network. TRustDPI is ready for when something is.')}</Typography>
              ) : p.best ? (
                <Typography>{t('Engelli; “{method}” yöntemi aşıyor. Hazırsın.', 'Blocked; “{method}” gets past it. You’re set.', { method: strategyText(p.best, lang).name })}</Typography>
              ) : (
                <Typography>{t('Hiçbir yöntem aşamadı; Uygulamalar sayfasından WARP’ı deneyebilirsin. Doktor ayrıntıyı gösterir.', 'No method got past it; try WARP on the Apps page. The doctor shows the details.')}</Typography>
              )}
              {!state.running && (
                <Typography variant="body2" sx={{ color: 'text.secondary', mt: 1 }}>
                  {t('TRustDPI çalışmıyor; önce başlat.', 'TRustDPI isn’t running; start it first.')}
                </Typography>
              )}
            </Box>
          </>
        )}
      </DialogContent>
      <DialogActions sx={{ px: 3, pb: 2.5 }}>
        <Button onClick={finish} sx={{ mr: 'auto' }}>
          {t('Atla', 'Skip')}
        </Button>
        {step > 0 && (
          <Button variant="outlined" onClick={() => setStep(step - 1)}>
            {t('Geri', 'Back')}
          </Button>
        )}
        {step < steps - 1 ? (
          <Button variant="contained" onClick={() => setStep(step + 1)}>
            {t('İleri', 'Next')}
          </Button>
        ) : (
          <Button variant="contained" onClick={finish} disabled={p.running}>
            {t('Bitti', 'Done')}
          </Button>
        )}
      </DialogActions>
    </Dialog>
  );
}
