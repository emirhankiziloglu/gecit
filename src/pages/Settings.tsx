import { Button, Stack, TextField, ToggleButton, ToggleButtonGroup } from '@mui/material';
import { useEffect, useState } from 'react';
import { api, AUTHOR_URL } from '../api';
import type { PageProps } from '../App';
import { useNotify } from '../App';
import { formatAgo, LANGUAGES, useLang, useT } from '../i18n';
import { useUpdateText } from '../UpdateBanner';
import { PageHeader, Section, SettingRow, SwitchRow } from '../kit';

const REPO = 'https://github.com/emirhankiziloglu/gecit';

export default function Settings({ state, refresh }: PageProps) {
  const t = useT();
  const lang = useLang();
  const notify = useNotify();
  const progressText = useUpdateText();
  const u = state.update;
  const updating = u.status === 'downloading' || u.status === 'installing';
  const [port, setPort] = useState(String(state.port));
  useEffect(() => setPort(String(state.port)), [state.port]);
  const portNumber = Number(port);
  const portValid = Number.isInteger(portNumber) && portNumber >= 1024 && portNumber <= 65535;

  const set = async (key: string, value: unknown, done?: string) => {
    try {
      await api.set(key, value);
      if (done) notify(done);
    } catch (e) {
      notify(String(e), 'error');
    }
    await refresh();
  };

  return (
    <>
      <PageHeader title={t('Ayarlar', 'Settings')} />

      <Stack sx={{ gap: 3 }}>
        <Section title={t('Bağlantı', 'Connection')}>
          <SwitchRow
            title={t('Sistem proxy ayarını kullan', 'Use the system proxy setting')}
            description={t(
              'Tarayıcılar, Discord ve proxy ayarına uyan diğer programlar Geçit’i kullanır; hangi sitelerin geçeceğini Siteler sayfasında seçersin. Geçit kapanınca ayar eski haline döner. Mac’te macOS ilk seferde parolanı sorabilir.',
              'Browsers, Discord and other programs that follow the proxy setting use Geçit; you choose which sites on the Sites page. The setting goes back when Geçit closes. On a Mac, macOS may ask for your password the first time.',
            )}
            checked={state.system_proxy}
            onChange={(v) => set('system_proxy', v)}
          />
          <SwitchRow
            title={t('Şifreli DNS (DNS over HTTPS)', 'Encrypted DNS (DNS over HTTPS)')}
            description={t(
              'Adlar servis sağlayıcının DNS’i yerine Cloudflare ve Google’a şifreli olarak sorulur. Böylece DNS engeli de aşılır.',
              'Names are looked up through Cloudflare and Google over an encrypted connection instead of your ISP’s DNS, which also gets around DNS blocking.',
            )}
            checked={state.doh}
            onChange={(v) => set('doh', v)}
          />
          <SwitchRow
            title={t('HTTP indirmelerini HTTPS’e yükselt', 'Fetch HTTP downloads over HTTPS')}
            description={t(
              'Türk Telekom şifresiz HTTP indirmelerini çok yavaşlatıyor: ölçümde 0,3 MB/s, aynı dosya HTTPS ile 62 MB/s. Bu açıkken Geçit, http:// ile istenen dosyayı aynı sunucudan HTTPS ile indirir. Sunucu HTTPS desteklemiyorsa HTTP ile devam eder. Sistem proxy ayarı açıksa tüm http:// indirmeleri bundan yararlanır.',
              'Türk Telekom throttles unencrypted HTTP downloads heavily: 0.3 MB/s in our test, versus 62 MB/s for the same file over HTTPS. With this on, Geçit downloads files requested over http:// from the same server over HTTPS, and falls back to HTTP if the server doesn’t support it. With the system proxy setting on, this covers every http:// download.',
            )}
            checked={state.https_upgrade}
            onChange={(v) => set('https_upgrade', v)}
          />
          <SettingRow
            title={t('Port', 'Port')}
            description={t('Geçit’in 127.0.0.1 üzerinde dinlediği port. Değiştirirsen Geçit yeniden başlar.', 'The port Geçit listens on at 127.0.0.1. Changing it restarts Geçit.')}
            last
            control={
              <Stack
                component="form"
                direction="row"
                sx={{ gap: 1, alignItems: 'flex-start' }}
                onSubmit={(e) => {
                  e.preventDefault();
                  if (portValid && portNumber !== state.port) void set('port', portNumber, t('Port artık {port}', 'Port is now {port}', { port: portNumber }));
                }}
              >
                <TextField
                  value={port}
                  onChange={(e) => setPort(e.target.value.replace(/\D/g, '').slice(0, 5))}
                  error={!portValid}
                  slotProps={{ htmlInput: { inputMode: 'numeric', 'aria-label': t('Port', 'Port'), className: 'tabular-nums' } }}
                  sx={{ width: 104 }}
                />
                <Button type="submit" variant="outlined" disabled={!portValid || portNumber === state.port}>
                  {t('Uygula', 'Apply')}
                </Button>
              </Stack>
            }
          />
        </Section>

        <Section title={t('Başlangıç', 'Startup')}>
          <SwitchRow
            title={t('Oturum açılınca başlat', 'Start at sign-in')}
            description={t('Oturum açtığında Geçit arka planda, pencere açmadan başlar.', 'Geçit starts in the background when you sign in, without opening a window.')}
            checked={state.autostart}
            onChange={(v) => set('autostart', v)}
          />
          <SwitchRow
            title={t('Kapatınca arka planda çalışmaya devam et', 'Keep running in the background when closed')}
            description={t('Pencereyi kapatınca Geçit çalışmaya devam eder, simgesine tıklayarak geri açabilirsin. Bu kapalıysa pencereyi kapatmak Geçit’ten çıkar.', 'Closing the window keeps Geçit running. Click its icon to bring it back. With this off, closing the window quits Geçit.')}
            checked={state.close_to_tray}
            onChange={(v) => set('close_to_tray', v)}
            last
          />
        </Section>

        <Section title={t('Görünüm', 'Appearance')}>
          <SettingRow
            title={t('Tema', 'Theme')}
            control={
              <ToggleButtonGroup size="small" exclusive value={state.theme} onChange={(_, v) => v && set('theme', v)} aria-label={t('Tema', 'Theme')}>
                <ToggleButton value="system">{t('Sistem', 'System')}</ToggleButton>
                <ToggleButton value="light">{t('Açık', 'Light')}</ToggleButton>
                <ToggleButton value="dark">{t('Koyu', 'Dark')}</ToggleButton>
              </ToggleButtonGroup>
            }
          />
          <SettingRow
            title={t('Dil', 'Language')}
            last
            control={
              <ToggleButtonGroup size="small" exclusive value={state.language} onChange={(_, v) => v && set('language', v)} aria-label={t('Dil', 'Language')}>
                {LANGUAGES.map((l) => (
                  <ToggleButton key={l.code} value={l.code} lang={l.code}>
                    {l.name}
                  </ToggleButton>
                ))}
              </ToggleButtonGroup>
            }
          />
        </Section>

        <Section title={t('Güncellemeler', 'Updates')}>
          <SettingRow
            title={u.latest ? t('Geçit {version} hazır', 'Geçit {version} is available', { version: u.latest }) : t('Geçit {version}', 'Geçit {version}', { version: state.version })}
            description={
              progressText(u) ??
              (u.status === 'error' && u.error
                ? u.latest
                  ? t('Güncellenemedi: {error}', 'Couldn’t update: {error}', { error: u.error })
                  : t('Denetlenemedi: {error}', 'Couldn’t check: {error}', { error: u.error })
                : u.latest
                  ? t('Şu an {current} kullanıyorsun.', 'You have {current}.', { current: state.version })
                  : u.checked_at
                    ? t('Güncel. Son denetim: {ago}', 'Up to date. Last checked {ago}', { ago: formatAgo(u.checked_at, lang) })
                    : t('Henüz denetlenmedi.', 'Not checked yet.'))
            }
            control={
              u.latest && !updating ? (
                u.can_install ? (
                  <Button variant="contained" onClick={async () => { await api.installUpdate(); await refresh(); }}>
                    {t('Güncelle', 'Update')}
                  </Button>
                ) : (
                  <Button variant="outlined" onClick={() => u.page && api.openUrl(u.page)}>
                    {t('İndirme sayfası', 'Download page')}
                  </Button>
                )
              ) : (
                <Button
                  variant="outlined"
                  disabled={u.status === 'checking' || updating}
                  onClick={async () => {
                    await api.checkUpdate();
                    await refresh();
                  }}
                >
                  {u.status === 'checking' ? t('Denetleniyor…', 'Checking…') : t('Şimdi denetle', 'Check now')}
                </Button>
              )
            }
          />
          <SwitchRow
            title={t('Güncellemeleri kendiliğinden denetle', 'Check for updates automatically')}
            description={t(
              'Geçit açılışta ve günde iki kez GitHub’da yeni sürüm var mı diye bakar. Kurmadan önce sana sorar.',
              'Geçit looks for a new version on GitHub when it starts and twice a day. It asks before installing anything.',
            )}
            checked={state.auto_update}
            onChange={(v) => set('auto_update', v)}
            last
          />
        </Section>

        <Section title={t('Sorun giderme', 'Troubleshooting')}>
          <SettingRow
            title={t('Kayıtlar', 'Logs')}
            description={t('Geçit’in kayıt dosyası ve ayarları. Bir sorun bildirirken bunları da eklersen işimize yarar.', 'Geçit’s log file and settings. Attach them when you report a problem.')}
            control={
              <Button variant="outlined" onClick={() => api.openLogs()}>
                {t('Klasörü aç', 'Open folder')}
              </Button>
            }
          />
          <SettingRow
            title={t('Sistem proxy ayarını geri al', 'Restore the system proxy setting')}
            description={t('Geçit’i durdurur ve sistem proxy ayarını Geçit’ten önceki haline getirir.', 'Stops Geçit and puts the system proxy setting back to how it was before Geçit.')}
            control={
              <Button
                variant="outlined"
                onClick={async () => {
                  try {
                    await api.restoreProxy();
                    notify(t('Sistem proxy ayarı geri alındı; Geçit durdu', 'System proxy setting restored; Geçit stopped'));
                  } catch (e) {
                    notify(String(e), 'error');
                  }
                  await refresh();
                }}
              >
                {t('Geri al', 'Restore')}
              </Button>
            }
          />
          <SettingRow
            title={t('Geçit’ten çık', 'Quit Geçit')}
            description={t('Bağlantıları kapatır ve sistem proxy ayarını geri alır.', 'Closes connections and restores the system proxy setting.')}
            last
            control={
              <Button variant="outlined" color="error" onClick={() => api.quit()} sx={{ color: 'error.main' }}>
                {t('Çık', 'Quit')}
              </Button>
            }
          />
        </Section>

        <Section title={t('Hakkında', 'About')}>
          <SettingRow
            title={`Geçit ${state.version}`}
            description={t('Emirhan Kızıloğlu yaptı. Açık kaynak, MIT lisanslı.', 'Made by Emirhan Kızıloğlu. Open source under the MIT license.')}
            last
            control={
              <Stack direction="row" sx={{ gap: 1 }}>
                <Button variant="outlined" onClick={() => api.openUrl(AUTHOR_URL)}>
                  emirhankiziloglu.com
                </Button>
                <Button variant="outlined" onClick={() => api.openUrl(REPO)}>
                  GitHub
                </Button>
              </Stack>
            }
          />
        </Section>
      </Stack>
    </>
  );
}
