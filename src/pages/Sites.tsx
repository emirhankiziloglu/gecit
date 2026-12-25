import AddRounded from '@mui/icons-material/AddRounded';
import CloseRounded from '@mui/icons-material/CloseRounded';
import {
  Box,
  Button,
  Card,
  CardContent,
  CircularProgress,
  IconButton,
  Radio,
  Stack,
  TextField,
  Tooltip,
  Typography,
} from '@mui/material';
import { useState, type ReactNode } from 'react';
import { api, type GecitState, type SiteTest } from '../api';
import type { PageProps } from '../App';
import { useNotify } from '../App';
import { strategyText, useLang, useT } from '../i18n';
import { routeReason, routeVia } from '../route';
import { PageHeader, Section, StatusBadge, SwitchRow, type Status } from '../kit';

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

export default function Sites({ state, refresh, go }: PageProps) {
  const t = useT();
  const notify = useNotify();

  /** Saves a route setting; the message offers to put the old value back. */
  const change = async (key: string, value: unknown, before: unknown, message: string) => {
    try {
      await api.set(key, value);
      notify(message, 'info', async () => {
        try {
          await api.set(key, before);
          notify(t('Geri alındı', 'Undone'));
        } catch (e) {
          notify(String(e), 'error');
        }
        await refresh();
      });
    } catch (e) {
      notify(String(e), 'error');
    }
    await refresh();
  };

  const save = (key: 'domains' | 'excluded', list: string[], message: string) => change(key, list, state[key], message);

  const setMode = (all: boolean) =>
    change('route_all', all, state.route_all, all ? t('Artık her site TRustDPI’dan geçiyor', 'Every site now goes through TRustDPI') : t('Artık yalnızca listedeki siteler TRustDPI’dan geçiyor', 'Only the sites on the list go through TRustDPI now'));

  const setGaming = (on: boolean) =>
    change('gaming_safe', on, state.gaming_safe, on ? t('Oyun servisleri artık doğrudan bağlanıyor', 'Game services now connect directly') : t('Oyun servisleri artık diğer siteler gibi', 'Game services are now like any other site'));

  return (
    <>
      <PageHeader
        title={t('Siteler', 'Sites')}
        subtitle={t('Bir siteyi dene, hangi sitelerin TRustDPI’dan geçeceğini seç.', 'Try a site, and choose which sites go through TRustDPI.')}
      />

      <Stack sx={{ gap: 3 }}>
        <SiteTester state={state} refresh={refresh} go={go} save={save} />

        <Card>
          <Box sx={{ px: 3, pt: 3, pb: 1.5 }}>
            <Typography variant="h6">{t('Hangi siteler TRustDPI’dan geçsin?', 'Which sites go through TRustDPI?')}</Typography>
          </Box>
          <Box role="radiogroup" aria-label={t('Hangi siteler TRustDPI’dan geçsin?', 'Which sites go through TRustDPI?')}>
            {[
              {
                all: true,
                title: t('Tüm siteler', 'Every site'),
                desc: t('Liste tutmazsın: engelli siteler açılır, diğerleri eskisi gibi çalışır.', 'No list to keep: blocked sites open, the rest work as before.'),
              },
              {
                all: false,
                title: t('Yalnızca seçtiğim siteler', 'Only the sites I choose'),
                desc: state.https_upgrade
                  ? t('Geri kalan siteler doğrudan bağlanır; yalnızca şifresiz http:// adresleri, HTTPS’e yükseltilmek için TRustDPI’dan geçer.', 'Other sites connect directly; only unencrypted http:// addresses go through TRustDPI, to be upgraded to HTTPS.')
                  : t('Geri kalan her şey TRustDPI’a hiç uğramadan bağlanır.', 'Everything else connects without going near TRustDPI.'),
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
                    py: 1.75,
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

        <Section
          title={t('Oyun güvenli modu', 'Gaming Safe Mode')}
          description={t(
            'Oyun başlatıcılarının ve servislerinin siteleri (Steam, Epic, Riot, Battle.net, EA, Ubisoft, Xbox, PlayStation, Minecraft…) engelli değildir ve bazıları proxy arkasında sorun çıkarır. Açıkken bunlar TRustDPI’a hiç uğramaz. Oyun trafiğinin kendisi (UDP) zaten TRustDPI’dan geçmez. Roblox engelli olduğu için bu listede yok.',
            'Game launchers’ and services’ sites (Steam, Epic, Riot, Battle.net, EA, Ubisoft, Xbox, PlayStation, Minecraft…) aren’t blocked, and some misbehave behind a proxy. When on, they never go near TRustDPI. Game traffic itself (UDP) never goes through TRustDPI anyway. Roblox isn’t in this list, since it’s blocked.',
          )}
        >
          <SwitchRow
            title={t('Oyun servislerini doğrudan bağla', 'Connect game services directly')}
            description={!state.route_all ? t('Yalnızca seçtiğin siteler TRustDPI’dan geçtiği için şu an bir şey değiştirmez (bir oyun sitesini listene eklemediysen).', 'Only your chosen sites go through TRustDPI, so this changes nothing now (unless you listed a game site).') : undefined}
            checked={state.gaming_safe}
            onChange={setGaming}
            last
          />
        </Section>

        {!state.route_all && (
          <>
            <Section title={t('Hazır listeler', 'Presets')} description={t('Türkiye’de engellenen ve TRustDPI’ın aşabildiği servisler.', 'Services blocked in Türkiye that TRustDPI can get past.')}>
              {GROUPS.map((g, i) => {
                const listed = g.domains.filter((d) => state.domains.includes(d)).length;
                const on = listed === g.domains.length;
                return (
                  <SwitchRow
                    key={g.id}
                    title={g.name}
                    description={t(g.tr, g.en)}
                    checked={on}
                    last={i === GROUPS.length - 1}
                    onChange={(v) =>
                      save(
                        'domains',
                        v ? [...state.domains, ...g.domains.filter((d) => !state.domains.includes(d))] : state.domains.filter((d) => !g.domains.includes(d)),
                        v ? t('{site} eklendi', '{site} added', { site: g.name }) : t('{site} kaldırıldı', '{site} removed', { site: g.name }),
                      )
                    }
                  />
                );
              })}
            </Section>
            <DomainList
              title={t('Seçtiğin siteler', 'Your sites')}
              description={t('Bu siteler ve alt alan adları TRustDPI’dan geçer.', 'These sites and their subdomains go through TRustDPI.')}
              items={state.domains}
              empty={t('Liste boş: hiçbir site TRustDPI’dan geçmiyor. Yukarıdan Discord’u aç ya da bir site ekle.', 'The list is empty: no site goes through TRustDPI. Turn on Discord above or add a site.')}
              tag={(d) => GROUPS.find((g) => g.domains.includes(d))?.name}
              onSave={(list, msg) => save('domains', list, msg)}
              reset={() => save('domains', state.default_domains, t('Varsayılan liste geri yüklendi', 'Default list restored'))}
            />
          </>
        )}

        <DomainList
          title={t('TRustDPI’dan geçmesin', 'Keep out of TRustDPI')}
          description={t(
            'Kara liste: bankan, iş VPN’inin adresleri, yurt ya da otel Wi‑Fi’ının giriş sayfası veya TRustDPI’dan geçince sorun çıkaran bir site. Bunlar ve alt alan adları her zaman doğrudan bağlanır.',
            'Your bank, your work VPN’s addresses, a dormitory’s or hotel’s Wi‑Fi sign-in page, or a site that misbehaves through TRustDPI: these and their subdomains always connect directly.',
          )}
          items={state.excluded}
          empty={state.route_all ? t('İstisna yok; her site TRustDPI’dan geçiyor.', 'No exceptions: every site goes through TRustDPI.') : t('İstisna yok.', 'No exceptions.')}
          onSave={(list, msg) => save('excluded', list, msg)}
        />
      </Stack>
    </>
  );
}

/** "A site doesn't open": try one site every way and say what to do. */
function SiteTester({
  state,
  go,
  save,
}: {
  state: GecitState;
  refresh: () => Promise<void>;
  go: PageProps['go'];
  save: (key: 'domains' | 'excluded', list: string[], message: string) => Promise<void>;
}) {
  const t = useT();
  const lang = useLang();
  const notify = useNotify();
  const [input, setInput] = useState('');
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<SiteTest | null>(null);
  const [invalid, setInvalid] = useState(false);

  const test = async () => {
    const site = normalize(input);
    if (!site) {
      setInvalid(true);
      return;
    }
    setBusy(true);
    setResult(null);
    try {
      setResult(await api.testSite(site));
    } catch (e) {
      notify(String(e), 'error');
    }
    setBusy(false);
  };

  // What was seen, and the next step.
  let verdict: { status: Status; title: string; text: string; action?: ReactNode } | null = null;
  if (result) {
    const best = result.works[0];
    const way = best ? `${strategyText(best[0], lang).name} · ${best[1]} ms` : '';
    if (!result.resolved) {
      verdict = { status: 'danger', title: t('Bu ad bulunamadı', 'This name wasn’t found'), text: t('Adresi kontrol et. Şifreli DNS de bu adı bulamadı.', 'Check the address. Encrypted DNS couldn’t find it either.') };
    } else if (result.direct === 'ok') {
      verdict = {
        status: 'info',
        title: t('Bu site bu bağlantıda engelli görünmüyor', 'This site doesn’t look blocked here'),
        text: t(
          'Doğrudan bağlantı cevap aldı. Yine açılmıyorsa site kapalı olabilir ya da kullandığın uygulama sistem proxy ayarına uymuyor olabilir; o durumda WARP işe yarar.',
          'A direct connection got an answer. If it still won’t open, the site may be down, or the app you use may ignore the system proxy setting; WARP helps then.',
        ),
      };
    } else if (result.works.length === 0) {
      verdict = {
        status: 'danger',
        title: t('TRustDPI bu siteyi açamadı', 'TRustDPI couldn’t open this site'),
        text:
          result.direct === 'offline'
            ? t('Siteye hiç bağlanılamadı: kapalı olabilir ya da adresleri engelli olabilir. WARP deneyebilirsin.', 'No connection at all: it may be down, or its addresses may be blocked. Try WARP.')
            : t('Hiçbir yöntem cevap almadı; adresleri de engelli olabilir. WARP deneyebilirsin.', 'No method got an answer; its addresses may be blocked too. Try WARP.'),
        action: (
          <Button variant="outlined" onClick={() => go('apps')}>
            {t('WARP’a git', 'Go to WARP')}
          </Button>
        ),
      };
    } else if (result.route.rule === 'gaming_safe') {
      verdict = {
        status: 'pending',
        title: t('Engelli; TRustDPI açabilir ama Oyun güvenli modu bunu doğrudan bağlıyor', 'Blocked; TRustDPI can open it, but Gaming Safe Mode sends it directly'),
        text: way,
      };
    } else if (result.excluded) {
      // The one rule that covers it (the most specific), shown by name: a
      // rule for the parent domain covers all its other subdomains too.
      const rule = state.excluded.filter((d) => result.host === d || result.host.endsWith(`.${d}`)).sort((a, b) => b.length - a.length)[0];
      verdict = {
        status: 'pending',
        title: t('Engelli; TRustDPI açabilir ama bu site istisnalarda', 'Blocked; TRustDPI can open it, but it’s an exception'),
        text: rule && rule !== result.host ? `${way}. ${t('“{rule}” istisnası {rule} ve tüm alt alan adlarını kapsar.', 'The “{rule}” exception covers {rule} and all its subdomains.', { rule })}` : way,
        action: rule ? (
          <Button variant="outlined" onClick={() => save('excluded', state.excluded.filter((d) => d !== rule), t('“{rule}” istisnası kaldırıldı', 'The “{rule}” exception was removed', { rule }))}>
            {t('“{rule}” istisnasını kaldır', 'Remove the “{rule}” exception', { rule })}
          </Button>
        ) : undefined,
      };
    } else if (!result.routed) {
      verdict = {
        status: 'pending',
        title: t('Engelli; TRustDPI açabilir ama bu site listende değil', 'Blocked; TRustDPI can open it, but it’s not on your list'),
        text: way,
        action: (
          <Button variant="outlined" onClick={() => save('domains', [...state.domains, result.host], t('{site} eklendi', '{site} added', { site: result.host }))}>
            {t('Listeye ekle', 'Add to the list')}
          </Button>
        ),
      };
    } else if (
      // A listed site gets the TLS-record ways (and the one in use); only
      // the TCP split working isn't something TRustDPI tries there by itself.
      state.domains.some((d) => result.host === d || result.host.endsWith(`.${d}`)) &&
      !result.works.some(([s]) => s === state.strategy || s.startsWith('tlsrec'))
    ) {
      verdict = {
        status: 'pending',
        title: t('Engelli; yalnızca “{method}” yöntemi açıyor', 'Blocked; only “{method}” opens it', { method: strategyText(result.works[0][0], lang).name }),
        text: t('Bu yönteme geçersen TRustDPI bu siteyi açar.', 'Switch to this method and TRustDPI opens this site.'),
        action: (
          <Button variant="outlined" onClick={() => go('settings')}>
            {t('Yönteme bak', 'See the method')}
          </Button>
        ),
      };
    } else {
      verdict = {
        status: 'success',
        title: t('Engelli; TRustDPI açıyor', 'Blocked; TRustDPI opens it'),
        text: `${way}. ${t('Tarayıcıda hâlâ açılmıyorsa sayfayı yenile ya da tarayıcıyı yeniden başlat.', 'If your browser still won’t open it, reload or restart the browser.')}`,
      };
    }
  }

  return (
    <Card>
      <CardContent sx={{ p: 3, '&:last-child': { pb: 3 } }}>
        <Typography variant="h6">{t('Bir site açılmıyor mu?', 'A site won’t open?')}</Typography>
        <Typography variant="body2" sx={{ color: 'text.secondary', mt: 0.25 }}>
          {t('TRustDPI onu her yolla dener: doğrudan engelli mi, hangi yöntem açıyor.', 'TRustDPI tries it every way: is it blocked directly, and which method opens it.')}
        </Typography>
        <Stack
          component="form"
          direction="row"
          onSubmit={(e) => {
            e.preventDefault();
            void test();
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
            helperText={invalid ? t('Bir site adresi yaz, örneğin ornek.com', 'Type a site address, for example example.com') : undefined}
            slotProps={{ htmlInput: { 'aria-label': t('Test edilecek site', 'Site to test'), spellCheck: false } }}
            sx={{ flex: 1, maxWidth: 440 }}
          />
          <Button type="submit" variant="contained" disabled={busy || !input.trim()} startIcon={busy ? <CircularProgress size={16} color="inherit" /> : undefined} sx={{ minWidth: 104 }}>
            {busy ? t('Deneniyor', 'Testing') : t('Test et', 'Test')}
          </Button>
        </Stack>
        {verdict && result && (
          <Box sx={{ mt: 2, p: 2, borderRadius: '12px', bgcolor: 'background.muted', border: '1px solid', borderColor: 'line.main' }} role="status">
            <Stack direction="row" sx={{ gap: 2, alignItems: 'center', flexWrap: 'wrap' }}>
              <Box sx={{ flex: 1, minWidth: 240 }}>
                <Stack direction="row" sx={{ gap: 1, alignItems: 'center', flexWrap: 'wrap' }}>
                  <StatusBadge status={verdict.status}>{result.host}</StatusBadge>
                  <Typography sx={{ fontWeight: 600 }}>{verdict.title}</Typography>
                </Stack>
                {verdict.text && (
                  <Typography variant="body2" sx={{ color: 'text.secondary', mt: 0.75 }}>
                    {verdict.text}
                  </Typography>
                )}
                <Typography variant="body2" sx={{ color: 'text.secondary', mt: 0.75 }}>
                  <Box component="span" sx={{ fontWeight: 600, color: 'text.primary' }}>
                    {t('Neden bu yol?', 'Why this route?')}
                  </Box>{' '}
                  {routeVia(result.route, t)}: {routeReason(result.route, t)}.
                </Typography>
              </Box>
              {verdict.action}
            </Stack>
          </Box>
        )}
      </CardContent>
    </Card>
  );
}

/** A list of sites with an add box: the sites that go through TRustDPI, or the
 * ones that never do. */
function DomainList({
  title,
  description,
  items,
  empty,
  tag,
  onSave,
  reset,
}: {
  title: string;
  description: string;
  items: string[];
  empty: string;
  tag?: (d: string) => string | undefined;
  onSave: (list: string[], message: string) => void;
  reset?: () => void;
}) {
  const t = useT();
  const notify = useNotify();
  const [input, setInput] = useState('');
  const [invalid, setInvalid] = useState(false);

  const add = () => {
    const d = normalize(input);
    if (!d) {
      setInvalid(true);
      return;
    }
    setInput('');
    setInvalid(false);
    if (items.includes(d)) {
      notify(t('{site} zaten listede', '{site} is already on the list', { site: d }));
      return;
    }
    onSave([...items, d], t('{site} eklendi', '{site} added', { site: d }));
  };

  return (
    <Card>
      <Box sx={{ px: 3, pt: 3, pb: 2 }}>
        <Stack direction="row" sx={{ alignItems: 'flex-start', justifyContent: 'space-between', gap: 2 }}>
          <Box>
            <Stack direction="row" sx={{ alignItems: 'baseline', gap: 1 }}>
              <Typography variant="h6">{title}</Typography>
              <Typography sx={{ color: 'text.secondary' }} className="tabular-nums">
                {items.length}
              </Typography>
            </Stack>
            <Typography variant="body2" sx={{ color: 'text.secondary', mt: 0.25 }}>
              {description}
            </Typography>
          </Box>
          {reset && (
            <Button variant="text" onClick={reset}>
              {t('Varsayılana dön', 'Reset to default')}
            </Button>
          )}
        </Stack>
        <Stack
          component="form"
          direction="row"
          onSubmit={(e) => {
            e.preventDefault();
            add();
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
            helperText={invalid ? t('Bir alan adı yaz, örneğin ornek.com', 'Type a domain, for example example.com') : undefined}
            slotProps={{ htmlInput: { 'aria-label': `${title}: ${t('eklenecek site', 'site to add')}`, spellCheck: false } }}
            sx={{ flex: 1, maxWidth: 440 }}
          />
          <Button type="submit" variant="outlined" startIcon={<AddRounded />} disabled={!input.trim()}>
            {t('Ekle', 'Add')}
          </Button>
        </Stack>
      </Box>
      {items.length === 0 ? (
        <Typography variant="body2" sx={{ color: 'text.secondary', px: 3, pb: 3 }}>
          {empty}
        </Typography>
      ) : (
        <Box component="ul" sx={{ listStyle: 'none', m: 0, p: 0 }}>
          {items.map((d) => {
            const group = tag?.(d);
            return (
              <Stack component="li" key={d} direction="row" sx={{ alignItems: 'center', gap: 2, px: 3, py: 1.25, borderTop: '1px solid', borderColor: 'line.main' }}>
                <Typography sx={{ fontWeight: 500, flex: 1, minWidth: 0 }} className="selectable">
                  {d}
                </Typography>
                {tag && (group ? <StatusBadge status="neutral">{group}</StatusBadge> : <StatusBadge status="info">{t('Senin eklediğin', 'Added by you')}</StatusBadge>)}
                <Tooltip title={t('Kaldır', 'Remove')}>
                  <IconButton size="small" aria-label={t('{site} sitesini kaldır', 'Remove {site}', { site: d })} onClick={() => onSave(items.filter((x) => x !== d), t('{site} kaldırıldı', '{site} removed', { site: d }))}>
                    <CloseRounded sx={{ fontSize: 18 }} />
                  </IconButton>
                </Tooltip>
              </Stack>
            );
          })}
        </Box>
      )}
    </Card>
  );
}
