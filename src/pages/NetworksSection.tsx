import CloseRounded from '@mui/icons-material/CloseRounded';
import { Box, Button, IconButton, Stack, TextField, Tooltip, Typography } from '@mui/material';
import { useState } from 'react';
import { api, type GecitState, type NetworkProfile } from '../api';
import { useNotify } from '../App';
import { formatAgo, strategyText, useLang, useT } from '../i18n';
import { Section, StatusBadge } from '../kit';

/** The networks TRustDPI has been on: a name, the last method that worked
 * there, and when. No address is kept: each is known by a salted hash. */
export default function NetworksSection({ state, refresh }: { state: GecitState; refresh: () => Promise<void> }) {
  const t = useT();
  const lang = useLang();
  const notify = useNotify();
  const { current, list } = state.networks;
  const [editing, setEditing] = useState<string | null>(null);
  const [name, setName] = useState('');

  const set = async (key: string, value: unknown, done?: string) => {
    try {
      await api.set(key, value);
      if (done) notify(done);
    } catch (e) {
      notify(String(e), 'error');
    }
    await refresh();
  };

  const label = (p: NetworkProfile) => p.name || t('Adsız ağ', 'Unnamed network');

  const rename = async (p: NetworkProfile) => {
    setEditing(null);
    if (name.trim() !== p.name) await set('network_name', { id: p.id, name });
  };

  return (
    <Section
      title={t('Ağlar', 'Networks')}
      description={t(
        'Her ağda son çalışan yöntem hatırlanır; otomatik seçim açıkken o ağa dönünce hemen kullanılır, ardından test yine yapılır. Ağlar bu bilgisayara özel, tuzlanmış bir kimlikle tanınır: IP adresi ya da ağ adı saklanmaz.',
        'The last method that worked is remembered for each network; with automatic choice on, it’s used at once when you’re back there, and the test still runs after. Networks are known by a salted ID unique to this computer: no IP address or network name is kept.',
      )}
    >
      {list.length === 0 ? (
        <Typography variant="body2" sx={{ color: 'text.secondary' }}>
          {t('Henüz bir ağ yok: yöntemler ilk kez test edilince bu ağ burada görünür.', 'No network yet: this one shows up once the methods have been tested here.')}
        </Typography>
      ) : (
        list.map((p, i) => {
          const here = p.id === current;
          return (
            <Stack key={p.id} direction="row" sx={{ alignItems: 'center', gap: 2, py: 1.25, borderTop: i === 0 ? 'none' : '1px solid', borderColor: 'line.main', flexWrap: 'wrap' }}>
              <Box sx={{ flex: 1, minWidth: 220 }}>
                <Stack direction="row" sx={{ alignItems: 'center', gap: 1 }}>
                  {editing === p.id ? (
                    <TextField
                      size="small"
                      autoFocus
                      value={name}
                      onChange={(e) => setName(e.target.value)}
                      onBlur={() => rename(p)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter') void rename(p);
                        if (e.key === 'Escape') setEditing(null);
                      }}
                      slotProps={{ htmlInput: { maxLength: 40, 'aria-label': t('Ağın adı', 'The network’s name') } }}
                    />
                  ) : (
                    <Tooltip title={t('Adını değiştir', 'Rename')}>
                      <Typography
                        component="button"
                        onClick={() => {
                          setName(p.name);
                          setEditing(p.id);
                        }}
                        sx={{ all: 'unset', cursor: 'text', fontWeight: 600, fontSize: 14, color: p.name ? 'text.primary' : 'text.secondary', '&:focus-visible': { outline: '2px solid', outlineColor: 'brand.main', borderRadius: '4px' } }}
                      >
                        {label(p)}
                      </Typography>
                    </Tooltip>
                  )}
                  {here && <StatusBadge status="success">{t('Şu anki ağ', 'This network')}</StatusBadge>}
                  {p.blocked === false && <StatusBadge status="neutral">{t('Engel yok', 'Not blocked')}</StatusBadge>}
                </Stack>
                <Typography variant="body2" sx={{ color: 'text.secondary' }}>
                  {p.good
                    ? t('Son çalışan: {method} · {ago}', 'Last worked: {method} · {ago}', { method: strategyText(p.good, lang).name, ago: formatAgo(p.good_at, lang) })
                    : t('Henüz çalışan bir yöntem bulunmadı', 'No method has worked here yet')}
                  {' · '}
                  <Box component="span" sx={{ fontFamily: 'ui-monospace, Consolas, monospace', fontSize: 12 }}>
                    {p.id}
                  </Box>
                </Typography>
              </Box>
              {here && p.good && p.good !== state.strategy && (
                <Button variant="outlined" size="small" onClick={() => set('use_last_good', p.id, t('Son çalışan yönteme dönüldü', 'Back to the last method that worked'))}>
                  {t('Son çalışan yönteme dön', 'Use the last one that worked')}
                </Button>
              )}
              <Tooltip title={t('Unut', 'Forget')}>
                <IconButton size="small" aria-label={t('{name} ağını unut', 'Forget {name}', { name: label(p) })} onClick={() => set('forget_network', p.id, t('Ağ unutuldu', 'Network forgotten'))}>
                  <CloseRounded sx={{ fontSize: 18 }} />
                </IconButton>
              </Tooltip>
            </Stack>
          );
        })
      )}
    </Section>
  );
}
