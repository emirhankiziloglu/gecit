import { Box, Card, CardContent, Stack, Switch, Typography } from '@mui/material';
import { styled } from '@mui/material/styles';
import type { ReactNode } from 'react';

export type Status = 'neutral' | 'info' | 'pending' | 'success' | 'danger';

const statusColors: Record<Status, { fg: string; bg: string; fgDark: string; bgDark: string }> = {
  neutral: { fg: '#52525B', bg: '#F4F4F5', fgDark: '#D4D4D8', bgDark: '#27272A' },
  info: { fg: '#0369A1', bg: '#F0F9FF', fgDark: '#7DD3FC', bgDark: '#0C4A6E66' },
  pending: { fg: '#B45309', bg: '#FFFBEB', fgDark: '#FCD34D', bgDark: '#78350F66' },
  success: { fg: '#15803D', bg: '#F0FDF4', fgDark: '#86EFAC', bgDark: '#14532D66' },
  danger: { fg: '#BE123C', bg: '#FFF1F2', fgDark: '#FDA4AF', bgDark: '#88133766' },
};

/** A soft tint with a dot and a label; the label carries the meaning. */
export function StatusBadge({ status, children, size = 'small' }: { status: Status; children: ReactNode; size?: 'small' | 'medium' }) {
  const c = statusColors[status];
  return (
    <Box
      component="span"
      sx={(theme) => ({
        display: 'inline-flex',
        alignItems: 'center',
        gap: 0.75,
        px: size === 'small' ? 1 : 1.25,
        height: size === 'small' ? 24 : 28,
        borderRadius: 999,
        fontSize: size === 'small' ? 12 : 13,
        fontWeight: 600,
        whiteSpace: 'nowrap',
        color: c.fg,
        bgcolor: c.bg,
        ...theme.applyStyles('dark', { color: c.fgDark, bgcolor: c.bgDark }),
      })}
    >
      <Box component="span" sx={{ width: 6, height: 6, borderRadius: '50%', bgcolor: 'currentColor', flexShrink: 0 }} />
      {children}
    </Box>
  );
}

export function PageHeader({ title, subtitle, actions }: { title: string; subtitle?: string; actions?: ReactNode }) {
  return (
    <Stack direction="row" sx={{ alignItems: 'flex-end', justifyContent: 'space-between', gap: 2, mb: 3, flexWrap: 'wrap' }}>
      <Box sx={{ minWidth: 0 }}>
        <Typography variant="h4" component="h1">
          {title}
        </Typography>
        {subtitle && (
          <Typography sx={{ color: 'text.secondary', mt: 0.75, maxWidth: 640 }}>{subtitle}</Typography>
        )}
      </Box>
      {actions && <Stack direction="row" sx={{ gap: 1, alignItems: 'center' }}>{actions}</Stack>}
    </Stack>
  );
}

/** A card with a title row (and optional action on the right). */
export function Section({ title, description, action, children, dense }: { title?: string; description?: string; action?: ReactNode; children: ReactNode; dense?: boolean }) {
  return (
    <Card>
      <CardContent sx={dense ? { p: 0, '&:last-child': { pb: 0 } } : undefined}>
        {(title || action) && (
          <Stack direction="row" sx={{ alignItems: 'flex-start', justifyContent: 'space-between', gap: 2, mb: 2, ...(dense ? { px: 3, pt: 3 } : {}) }}>
            <Box sx={{ minWidth: 0 }}>
              {title && <Typography variant="h6">{title}</Typography>}
              {description && (
                <Typography variant="body2" sx={{ color: 'text.secondary', mt: 0.25 }}>
                  {description}
                </Typography>
              )}
            </Box>
            {action}
          </Stack>
        )}
        {children}
      </CardContent>
    </Card>
  );
}

/** A 36×20 pill switch. */
export const PillSwitch = styled(Switch)(({ theme }) => ({
  width: 36,
  height: 20,
  padding: 0,
  '& .MuiSwitch-switchBase': {
    padding: 2,
    '&.Mui-checked': {
      transform: 'translateX(16px)',
      color: (theme.vars || theme).palette.primary.contrastText,
      '& + .MuiSwitch-track': { backgroundColor: (theme.vars || theme).palette.primary.main, opacity: 1 },
    },
    '&.Mui-focusVisible + .MuiSwitch-track': { outline: `2px solid ${(theme.vars || theme).palette.primary.main}`, outlineOffset: 2 },
    '&.Mui-disabled + .MuiSwitch-track': { opacity: 0.38 },
  },
  '& .MuiSwitch-thumb': { width: 16, height: 16, boxShadow: 'none' },
  '& .MuiSwitch-track': {
    borderRadius: 10,
    backgroundColor: (theme.vars || theme).palette.line.strong,
    opacity: 1,
    transition: theme.transitions.create('background-color', { duration: 120 }),
  },
}));

/** Title and description on the left, a control on the right. */
export function SettingRow({ title, description, control, last }: { title: string; description?: ReactNode; control: ReactNode; last?: boolean }) {
  return (
    <Stack
      direction="row"
      sx={{
        alignItems: 'center',
        justifyContent: 'space-between',
        gap: 3,
        py: 2,
        borderBottom: last ? 'none' : '1px solid',
        borderColor: 'line.main',
        '&:first-of-type': { pt: 0.5 },
      }}
    >
      <Box sx={{ minWidth: 0 }}>
        <Typography variant="subtitle2">{title}</Typography>
        {description && (
          <Typography variant="body2" sx={{ color: 'text.secondary', mt: 0.25 }}>
            {description}
          </Typography>
        )}
      </Box>
      <Box sx={{ flexShrink: 0 }}>{control}</Box>
    </Stack>
  );
}

export function SwitchRow(props: { title: string; description?: ReactNode; checked: boolean; onChange: (v: boolean) => void; last?: boolean; disabled?: boolean }) {
  return (
    <SettingRow
      title={props.title}
      description={props.description}
      last={props.last}
      control={
        <PillSwitch
          checked={props.checked}
          disabled={props.disabled}
          onChange={(_, v) => props.onChange(v)}
          slotProps={{ input: { 'aria-label': props.title } }}
        />
      }
    />
  );
}

/** A 34 px square with a hairline, holding an icon. */
export function IconBox({ children, tone = 'muted' }: { children: ReactNode; tone?: 'muted' | 'ink' | 'brand' }) {
  return (
    <Box
      sx={{
        width: 34,
        height: 34,
        borderRadius: '10px',
        display: 'grid',
        placeItems: 'center',
        flexShrink: 0,
        ...(tone === 'ink'
          ? { bgcolor: 'primary.main', color: 'primary.contrastText' }
          : tone === 'brand'
            ? { bgcolor: 'brand.main', color: 'brand.contrastText' }
            : { bgcolor: 'background.muted', color: 'text.primary', border: '1px solid', borderColor: 'line.main' }),
        '& svg': { fontSize: 19 },
      }}
    >
      {children}
    </Box>
  );
}

export function Metric({ icon, label, value, hint }: { icon: ReactNode; label: string; value: ReactNode; hint?: ReactNode }) {
  return (
    <Card sx={{ flex: 1, minWidth: 0 }}>
      <CardContent sx={{ p: 2.5, '&:last-child': { pb: 2.5 } }}>
        <Stack direction="row" sx={{ alignItems: 'center', gap: 1.25, mb: 1.5 }}>
          <IconBox>{icon}</IconBox>
          <Typography variant="body2" sx={{ color: 'text.secondary', fontWeight: 500 }}>
            {label}
          </Typography>
        </Stack>
        <Typography variant="h5" className="tabular-nums">
          {value}
        </Typography>
        {hint && (
          <Typography variant="body2" sx={{ color: 'text.secondary', mt: 0.5 }} className="tabular-nums">
            {hint}
          </Typography>
        )}
      </CardContent>
    </Card>
  );
}

/** The TRustDPI mark: a T whose crossbar runs on into an arrow (a way
 * through), as in the app icon (assets/trustdpi.svg). */
export function Logo({ size = 32 }: { size?: number }) {
  return (
    <Box component="svg" viewBox="0 0 64 64" sx={{ width: size, height: size, flexShrink: 0, display: 'block' }} aria-hidden>
      <rect width="64" height="64" rx="16" fill="#DD6538" />
      <path d="M13 22H47" fill="none" stroke="#fff" strokeWidth="7" strokeLinecap="round" />
      <path d="M40 14.5L48.5 22L40 29.5" fill="none" stroke="#fff" strokeWidth="6" strokeLinecap="round" strokeLinejoin="round" />
      <path d="M26 22V50" fill="none" stroke="#fff" strokeWidth="7" strokeLinecap="round" />
    </Box>
  );
}

/** The wordmark: "Rust" in the brand colour, T and DPI in the text colour. */
export function Wordmark({ size = 17 }: { size?: number }) {
  return (
    <Typography component="span" sx={{ display: 'block', fontWeight: 800, fontSize: size, letterSpacing: '-0.01em', lineHeight: 1.1 }}>
      T
      <Box component="span" sx={{ color: 'brand.main' }}>
        Rust
      </Box>
      DPI
    </Typography>
  );
}
