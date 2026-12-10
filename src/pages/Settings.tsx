import { Button, Stack, TextField, ToggleButton, ToggleButtonGroup } from '@mui/material';
import { useEffect, useState } from 'react';
import { api, AUTHOR_URL } from '../api';
import type { PageProps } from '../App';
import { useNotify } from '../App';
import { useT } from '../i18n';
import { PageHeader, Section, SettingRow, SwitchRow } from '../kit';

const REPO = 'https://github.com/emirhankiziloglu/gecit';

export default function Settings({ state, refresh }: PageProps) {
  const t = useT();
  const notify = useNotify();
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
              'Tarayıcılar ve Discord, Siteler listesindekiler için Geçit’i kullanır. Geçit kapanınca ayar eski haline döner. Mac’te macOS ilk seferde parolanı sorabilir.',
              'Browsers and Discord use Geçit for the sites on the Sites list. The setting goes back when Geçit closes. On a Mac, macOS may ask for your password the first time.',
            )}
            checked={state.system_proxy}
            onChange={(v) => set('system_proxy', v)}
          />
          <SwitchRow
            title={t('Şifreli DNS (DNS over HTTPS)', 'Encrypted DNS (DNS over HTTPS)')}
            description={t(
              'Adlar servis sağlayıcının DNS’i yerine Cloudflare ve Google’a şifreli sorulur; DNS ile engellemeyi de aşar.',
              'Names are asked of Cloudflare and Google over an encrypted connection instead of your ISP’s DNS, which also gets past DNS blocking.',
            )}
            checked={state.doh}
            onChange={(v) => set('doh', v)}
          />
          <SwitchRow
            title={t('HTTP indirmelerini HTTPS’e yükselt', 'Fetch HTTP downloads over HTTPS')}
            description={t(
              'Türk Telekom şifresiz HTTP indirmelerini çok yavaşlatıyor (ölçümde 0,3 MB/s; aynı dosya HTTPS ile 62 MB/s). Açıkken Geçit, http:// ile istenen dosyayı aynı sunucudan HTTPS ile çeker; sunucu desteklemiyorsa eskisi gibi HTTP ile alır. Sistem proxy ayarı açıkken tüm http:// indirmeleri buna dahil olur.',
              'Türk Telekom slows unencrypted HTTP downloads to a crawl (0.3 MB/s measured; the same file over HTTPS: 62 MB/s). When on, Geçit fetches files asked for over http:// from the same server over HTTPS, and falls back to HTTP when the server can’t. With the system proxy setting on, every http:// download is included.',
            )}
            checked={state.https_upgrade}
            onChange={(v) => set('https_upgrade', v)}
          />
          <SettingRow
            title={t('Port', 'Port')}
            description={t('Geçit’in 127.0.0.1 üzerinde dinlediği port. Değiştirince Geçit yeniden başlar.', 'The port Geçit listens on at 127.0.0.1. Changing it restarts Geçit.')}
            last
            control={
              <Stack
                component="form"
                direction="row"
                sx={{ gap: 1, alignItems: 'flex-start' }}
                onSubmit={(e) => {
                  e.preventDefault();
                  if (portValid && portNumber !== state.port) void set('port', portNumber, t(`Port ${portNumber} oldu`, `Port is now ${portNumber}`));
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
            description={t('Geçit oturum açınca arka planda, pencere açılmadan başlar.', 'Geçit starts in the background when you sign in, without opening its window.')}
            checked={state.autostart}
            onChange={(v) => set('autostart', v)}
          />
          <SwitchRow
            title={t('Kapatınca arka planda çalışmaya devam et', 'Keep running in the background when closed')}
            description={t('Pencereyi kapatmak Geçit’i durdurmaz; simgeye tıklayınca geri gelir. Kapalıysa pencereyi kapatmak Geçit’ten çıkar.', 'Closing the window doesn’t stop Geçit; click its icon to bring it back. When off, closing the window quits Geçit.')}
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
                <ToggleButton value="tr">Türkçe</ToggleButton>
                <ToggleButton value="en">English</ToggleButton>
              </ToggleButtonGroup>
            }
          />
        </Section>

        <Section title={t('Sorun giderme', 'Troubleshooting')}>
          <SettingRow
            title={t('Kayıtlar', 'Logs')}
            description={t('Geçit’in günlük dosyası ve ayarları. Hata bildirirken eklemen işe yarar.', 'Geçit’s log file and settings. Useful to attach when reporting a problem.')}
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
            description={t('Emirhan Kızıloğlu tarafından yapıldı. Açık kaynak, MIT lisansı.', 'Made by Emirhan Kızıloğlu. Open source, MIT license.')}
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
