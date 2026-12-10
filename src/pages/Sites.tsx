import AddRounded from '@mui/icons-material/AddRounded';
import CloseRounded from '@mui/icons-material/CloseRounded';
import { Box, Button, Card, IconButton, Radio, Stack, TextField, Tooltip, Typography } from '@mui/material';
import { useState } from 'react';
import { api } from '../api';
import type { PageProps } from '../App';
import { useNotify } from '../App';
import { useT } from '../i18n';
import { PageHeader, Section, StatusBadge, SwitchRow } from '../kit';

const GROUPS: { id: string; name: string; tr: string; en: string; domains: string[] }[] = [
  {
    id: 'discord',
    name: 'Discord',
    tr: 'Uygulama, web sürümü, sesli sohbet bağlantıları, resimler ve davet bağlantıları',
    en: 'The app, the web version, voice connections, pictures and invite links',
    domains: ['discord.com', 'discordapp.com', 'discordapp.net', 'discord.gg', 'discord.media', 'discordcdn.com', 'discord.dev', 'discord.new', 'discord.gift', 'discordstatus.com', 'dis.gd'],
  },
  { id: 'roblox', name: 'Roblox', tr: 'Tarayıcıdaki roblox.com ve görselleri', en: 'roblox.com in the browser and its pictures', domains: ['roblox.com', 'rbxcdn.com', 'rbx.com'] },
  { id: 'wattpad', name: 'Wattpad', tr: 'Hikâyeler ve okuma', en: 'Stories and reading', domains: ['wattpad.com'] },
];

/** Same rules as the backend: lower case, no scheme, path or `*.`. */
function normalize(input: string): string | null {
  let d = input.trim().toLowerCase().replace(/^https?:\/\//, '');
  d = d.split(/[/:?#]/)[0].replace(/^\*\./, '').replace(/^\.+|\.+$/g, '');
  return /^[a-z0-9.-]+\.[a-z0-9-]+$/.test(d) ? d : null;
}

export default function Sites({ state, refresh }: PageProps) {
  const t = useT();
  const notify = useNotify();
  const [input, setInput] = useState('');
  const [invalid, setInvalid] = useState(false);
  const domains = state.domains;

  const save = async (list: string[], message: string) => {
    try {
      await api.set('domains', list);
      notify(message);
    } catch (e) {
      notify(String(e), 'error');
    }
    await refresh();
  };

  const add = async () => {
    const d = normalize(input);
    if (!d) {
      setInvalid(true);
      return;
    }
    setInput('');
    setInvalid(false);
    if (domains.includes(d)) {
      notify(t('{site} zaten listede', '{site} is already on the list', { site: d }));
      return;
    }
    await save([...domains, d], t('{site} eklendi', '{site} added', { site: d }));
  };

  const groupOf = (d: string) => GROUPS.find((g) => g.domains.includes(d));

  const setMode = async (all: boolean) => {
    try {
      await api.set('route_all', all);
      notify(all ? t('Artık her site Geçit’ten geçiyor', 'Every site now goes through Geçit') : t('Artık yalnızca listedeki siteler Geçit’ten geçiyor', 'Only the sites on the list go through Geçit now'));
    } catch (e) {
      notify(String(e), 'error');
    }
    await refresh();
  };

  return (
    <>
      <PageHeader
        title={t('Siteler', 'Sites')}
        subtitle={
          state.route_all
            ? t('Her site Geçit’ten geçiyor, liste tutman gerekmiyor. Yerel ağ adresleri doğrudan gider.', 'Every site goes through Geçit, so there’s no list to keep. Local network addresses connect directly.')
            : t('Yalnızca bu siteler (alt alan adlarıyla birlikte) Geçit’ten geçer. Geri kalan her şey her zamanki gibi doğrudan gider.', 'Only these sites and their subdomains go through Geçit. Everything else connects directly, as usual.')
        }
        actions={
          state.route_all ? undefined : (
            <Button variant="outlined" onClick={() => save(state.default_domains, t('Varsayılan liste geri yüklendi', 'Default list restored'))}>
              {t('Varsayılana dön', 'Reset to default')}
            </Button>
          )
        }
      />

      <Stack sx={{ gap: 3 }}>
        <Card>
          <Box sx={{ px: 3, pt: 3, pb: 1 }}>
            <Typography variant="h6">{t('Hangi siteler Geçit’ten geçsin?', 'Which sites go through Geçit?')}</Typography>
          </Box>
          <Box role="radiogroup" aria-label={t('Hangi siteler Geçit’ten geçsin?', 'Which sites go through Geçit?')}>
            {[
              {
                all: true,
                title: t('Tüm siteler', 'Every site'),
                desc: t(
                  'SplitWire’daki ByeDPI tüneli gibi: engelli olsun olmasın her site Geçit’ten geçer, liste tutmazsın. Engelli olmayan siteler eskisi gibi açılır.',
                  'Like SplitWire’s ByeDPI tunnel: every site goes through Geçit, blocked or not, and you keep no list. Sites that aren’t blocked open as before.',
                ),
              },
              {
                all: false,
                title: t('Yalnızca listedeki siteler', 'Only the sites on a list'),
                desc: t('Sadece aşağıdaki listeye eklediğin siteler Geçit’ten geçer.', 'Only the sites you add to the list below go through Geçit.'),
              },
            ].map((o) => {
              const selected = state.route_all === o.all;
              return (
                <Stack
                  key={String(o.all)}
                  direction="row"
                  onClick={() => !selected && setMode(o.all)}
                  sx={(theme) => ({
                    gap: 1.5,
                    px: 3,
                    py: 2,
                    cursor: selected ? 'default' : 'pointer',
                    borderTop: '1px solid',
                    borderColor: 'line.main',
                    ...(selected
                      ? { bgcolor: 'background.muted' }
                      : { '&:hover': { bgcolor: 'rgba(24,24,27,.03)', ...theme.applyStyles('dark', { bgcolor: 'rgba(250,250,250,.04)' }) } }),
                  })}
                >
                  <Radio checked={selected} onChange={() => setMode(o.all)} slotProps={{ input: { 'aria-label': o.title } }} sx={{ p: 0.25, alignSelf: 'flex-start' }} />
                  <Box sx={{ minWidth: 0 }}>
                    <Stack direction="row" sx={{ alignItems: 'center', gap: 1 }}>
                      <Typography sx={{ fontWeight: 600 }}>{o.title}</Typography>
                      {o.all && <StatusBadge status="info">{t('Önerilen', 'Recommended')}</StatusBadge>}
                    </Stack>
                    <Typography variant="body2" sx={{ color: 'text.secondary', mt: 0.25 }}>
                      {o.desc}
                    </Typography>
                  </Box>
                </Stack>
              );
            })}
          </Box>
        </Card>

        {!state.route_all && (
        <>
        <Section title={t('Hazır listeler', 'Presets')} description={t('Türkiye’de engellenen ve Geçit’in aşabildiği servisler.', 'Services blocked in Turkey that Geçit can get past.')}>
          {GROUPS.map((g, i) => {
            const listed = g.domains.filter((d) => domains.includes(d)).length;
            const on = listed === g.domains.length;
            const count =
              listed > 0 && !on
                ? t('{listed}/{total} alan adı listede, açarsan kalanlar da eklenir', '{listed} of {total} domains listed, turning this on adds the rest', { listed, total: g.domains.length })
                : `${g.domains.length} ${t('alan adı', g.domains.length === 1 ? 'domain' : 'domains')}`;
            return (
              <SwitchRow
                key={g.id}
                title={g.name}
                description={`${t(g.tr, g.en)} · ${count}`}
                checked={on}
                last={i === GROUPS.length - 1}
                onChange={(v) =>
                  save(
                    v ? [...domains, ...g.domains.filter((d) => !domains.includes(d))] : domains.filter((d) => !g.domains.includes(d)),
                    v ? t('{site} eklendi', '{site} added', { site: g.name }) : t('{site} kaldırıldı', '{site} removed', { site: g.name }),
                  )
                }
              />
            );
          })}
        </Section>

        <Card>
          <Box sx={{ px: 3, pt: 3, pb: 2 }}>
            <Stack direction="row" sx={{ alignItems: 'baseline', gap: 1 }}>
              <Typography variant="h6">{t('Tüm siteler', 'All sites')}</Typography>
              <Typography sx={{ color: 'text.secondary' }} className="tabular-nums">
                {domains.length}
              </Typography>
            </Stack>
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
                value={input}
                onChange={(e) => {
                  setInput(e.target.value);
                  setInvalid(false);
                }}
                placeholder={t('ornek.com', 'example.com')}
                error={invalid}
                helperText={invalid ? t('Bir alan adı yaz, örneğin ornek.com', 'Type a domain, for example example.com') : ' '}
                slotProps={{ htmlInput: { 'aria-label': t('Eklenecek site', 'Site to add'), spellCheck: false } }}
                sx={{ flex: 1, maxWidth: 420 }}
              />
              <Button type="submit" variant="outlined" startIcon={<AddRounded />} disabled={!input.trim()}>
                {t('Ekle', 'Add')}
              </Button>
            </Stack>
          </Box>
          {domains.length === 0 ? (
            <Box sx={{ px: 3, pb: 4 }}>
              <Typography sx={{ fontWeight: 600 }}>{t('Liste boş', 'The list is empty')}</Typography>
              <Typography variant="body2" sx={{ color: 'text.secondary', mt: 0.5 }}>
                {t('Hiçbir site Geçit’ten geçmiyor. Yukarıdan Discord’u aç ya da bir site ekle.', 'No site goes through Geçit. Turn on Discord above or add a site.')}
              </Typography>
            </Box>
          ) : (
            <Box component="ul" sx={{ listStyle: 'none', m: 0, p: 0 }}>
              {domains.map((d) => {
                const g = groupOf(d);
                return (
                  <Stack
                    component="li"
                    key={d}
                    direction="row"
                    sx={{ alignItems: 'center', gap: 2, px: 3, py: 1.25, borderTop: '1px solid', borderColor: 'line.main' }}
                  >
                    <Typography sx={{ fontWeight: 500, flex: 1, minWidth: 0 }} className="selectable">
                      {d}
                    </Typography>
                    <Typography variant="body2" sx={{ color: 'text.secondary', display: { xs: 'none', sm: 'block' } }}>
                      *.{d}
                    </Typography>
                    {g ? <StatusBadge status="neutral">{g.name}</StatusBadge> : <StatusBadge status="info">{t('Senin eklediğin', 'Added by you')}</StatusBadge>}
                    <Tooltip title={t('Kaldır', 'Remove')}>
                      <IconButton
                        size="small"
                        aria-label={t('{site} sitesini kaldır', 'Remove {site}', { site: d })}
                        onClick={() => save(domains.filter((x) => x !== d), t('{site} kaldırıldı', '{site} removed', { site: d }))}
                      >
                        <CloseRounded sx={{ fontSize: 18 }} />
                      </IconButton>
                    </Tooltip>
                  </Stack>
                );
              })}
            </Box>
          )}
        </Card>
        </>
        )}

        <Typography variant="body2" sx={{ color: 'text.secondary' }}>
          {t('Sistem proxy ayarı bu adresi kullanıyor', 'The system proxy setting uses this address')}:{' '}
          <Box component="span" className="selectable" sx={{ fontFamily: 'ui-monospace, Consolas, monospace' }}>
            {state.pac_url}
          </Box>
        </Typography>
      </Stack>
    </>
  );
}
