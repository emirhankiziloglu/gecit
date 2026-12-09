import { createTheme } from '@mui/material/styles';

// Material supplies the system (roles, type scale, behaviour); the surface is
// calm: a faint canvas, white cards with a soft shadow, one dark ink primary,
// and Geçit's red only as a small accent.

declare module '@mui/material/styles' {
  interface TypeBackground {
    frame: string;
    muted: string;
  }
  interface Palette {
    line: { main: string; strong: string };
    brand: Palette['primary'];
  }
  interface PaletteOptions {
    line?: { main: string; strong: string };
    brand?: PaletteOptions['primary'];
  }
}

export const shadow = {
  card: '0 1px 2px rgb(16 24 40 / .04), 0 1px 3px rgb(16 24 40 / .06)',
  raised: '0 1px 2px rgb(16 24 40 / .06), 0 2px 6px rgb(16 24 40 / .06)',
  menu: '0 8px 24px -6px rgb(16 24 40 / .14), 0 2px 6px rgb(16 24 40 / .06)',
  dialog: '0 24px 48px -12px rgb(16 24 40 / .22)',
};

export const theme = createTheme({
  cssVariables: { colorSchemeSelector: 'class' },
  colorSchemes: {
    light: {
      palette: {
        primary: { main: '#18181B', contrastText: '#FFFFFF' },
        brand: { main: '#D9432E', contrastText: '#FFFFFF' },
        background: { default: '#F4F4F5', paper: '#FFFFFF', frame: '#FAFAFA', muted: '#F7F7F8' },
        text: { primary: '#18181B', secondary: '#71717A' },
        divider: '#E4E4E7',
        line: { main: '#E4E4E7', strong: '#D4D4D8' },
        success: { main: '#15803D', light: '#F0FDF4' },
        warning: { main: '#B45309', light: '#FFFBEB' },
        error: { main: '#BE123C', light: '#FFF1F2' },
        info: { main: '#0369A1', light: '#F0F9FF' },
      },
    },
    dark: {
      palette: {
        primary: { main: '#FAFAFA', contrastText: '#18181B' },
        brand: { main: '#FF7A66', contrastText: '#0C0C0E' },
        background: { default: '#121215', paper: '#18181C', frame: '#0C0C0E', muted: '#1F1F24' },
        text: { primary: '#FAFAFA', secondary: '#A1A1AA' },
        divider: '#2A2A30',
        line: { main: '#2A2A30', strong: '#3A3A42' },
        success: { main: '#86EFAC', light: '#14532D66' },
        warning: { main: '#FCD34D', light: '#78350F66' },
        error: { main: '#FDA4AF', light: '#88133766' },
        info: { main: '#7DD3FC', light: '#0C4A6E66' },
      },
    },
  },
  shape: { borderRadius: 10 },
  typography: {
    fontFamily: '"Inter Variable", "Inter", system-ui, "Segoe UI", sans-serif',
    h4: { fontSize: '1.875rem', fontWeight: 800, letterSpacing: '-0.02em', lineHeight: 1.15 },
    h5: { fontSize: '1.75rem', fontWeight: 700, letterSpacing: '-0.01em', lineHeight: 1.1 },
    h6: { fontSize: '1rem', fontWeight: 600, letterSpacing: '-0.005em', lineHeight: 1.4 },
    subtitle2: { fontSize: '0.875rem', fontWeight: 600 },
    body1: { fontSize: '0.875rem', lineHeight: 1.5 },
    body2: { fontSize: '0.8125rem', lineHeight: 1.45 },
    caption: { fontSize: '0.75rem', fontWeight: 500, letterSpacing: '0.01em' },
    button: { textTransform: 'none', fontWeight: 600, letterSpacing: 0 },
    overline: { textTransform: 'none', fontSize: '0.75rem', fontWeight: 500, letterSpacing: '0.01em' },
  },
  transitions: {
    easing: {
      easeInOut: 'cubic-bezier(0.2, 0, 0, 1)',
      easeOut: 'cubic-bezier(0, 0, 0, 1)',
      easeIn: 'cubic-bezier(0.3, 0, 1, 1)',
      sharp: 'cubic-bezier(0.2, 0, 0, 1)',
    },
    duration: { shortest: 120, shorter: 160, short: 200, standard: 250, complex: 300, enteringScreen: 250, leavingScreen: 200 },
  },
  components: {
    MuiCssBaseline: {
      styleOverrides: (theme) => ({
        body: { backgroundColor: theme.vars.palette.background.frame, userSelect: 'none' },
        'input, textarea, .selectable': { userSelect: 'text' },
        '.tabular-nums, table': { fontVariantNumeric: 'tabular-nums' },
        '*::-webkit-scrollbar': { width: 12, height: 12 },
        '*::-webkit-scrollbar-track': { background: 'transparent' },
        '*::-webkit-scrollbar-thumb': {
          backgroundColor: theme.vars.palette.line.strong,
          borderRadius: 999,
          border: '3px solid transparent',
          backgroundClip: 'content-box',
        },
        '*::-webkit-scrollbar-thumb:hover': { backgroundColor: theme.vars.palette.text.secondary },
        '@media (prefers-reduced-motion: reduce)': {
          '*, *::before, *::after': { transitionDuration: '0.01ms !important', animationDuration: '0.01ms !important' },
        },
      }),
    },
    MuiButtonBase: { defaultProps: { disableRipple: true } },
    MuiButton: {
      defaultProps: { disableElevation: true },
      styleOverrides: {
        root: ({ theme }) => ({
          borderRadius: 10,
          minHeight: 40,
          paddingInline: 16,
          '&.Mui-focusVisible': { outline: `2px solid ${theme.vars.palette.primary.main}`, outlineOffset: 2 },
          variants: [
            { props: { size: 'small' }, style: { minHeight: 34, paddingInline: 12 } },
            {
              props: { variant: 'outlined' },
              style: {
                borderColor: theme.vars.palette.line.main,
                color: theme.vars.palette.text.primary,
                backgroundColor: theme.vars.palette.background.paper,
                '&:hover': { borderColor: theme.vars.palette.line.strong, backgroundColor: theme.vars.palette.background.muted },
              },
            },
            { props: { variant: 'text', color: 'primary' }, style: { color: theme.vars.palette.text.primary } },
          ],
        }),
      },
    },
    MuiIconButton: {
      styleOverrides: {
        root: ({ theme }) => ({
          borderRadius: 10,
          '&.Mui-focusVisible': { outline: `2px solid ${theme.vars.palette.primary.main}`, outlineOffset: 2 },
        }),
      },
    },
    MuiPaper: { defaultProps: { elevation: 0 }, styleOverrides: { root: { backgroundImage: 'none' } } },
    MuiCard: {
      styleOverrides: {
        root: ({ theme }) => ({
          borderRadius: 16,
          boxShadow: shadow.card,
          ...theme.applyStyles('dark', { boxShadow: 'none', border: `1px solid ${theme.vars.palette.line.main}` }),
        }),
      },
    },
    MuiCardContent: { styleOverrides: { root: { padding: 24, '&:last-child': { paddingBottom: 24 } } } },
    MuiTextField: { defaultProps: { size: 'small' } },
    MuiFormControl: { defaultProps: { size: 'small' } },
    MuiOutlinedInput: {
      styleOverrides: {
        root: ({ theme }) => ({
          borderRadius: 10,
          backgroundColor: theme.vars.palette.background.paper,
          '& .MuiOutlinedInput-notchedOutline': { borderColor: theme.vars.palette.line.main },
          '&:hover .MuiOutlinedInput-notchedOutline': { borderColor: theme.vars.palette.line.strong },
          '&.Mui-focused .MuiOutlinedInput-notchedOutline': { borderColor: theme.vars.palette.primary.main, borderWidth: 1.5 },
        }),
      },
    },
    MuiTableCell: {
      styleOverrides: {
        root: ({ theme }) => ({ borderColor: theme.vars.palette.line.main, fontSize: 14, paddingBlock: 12 }),
        head: ({ theme }) => ({
          fontSize: 12,
          fontWeight: 600,
          color: theme.vars.palette.text.secondary,
          backgroundColor: theme.vars.palette.background.muted,
          paddingBlock: 9,
        }),
      },
    },
    MuiChip: { styleOverrides: { root: { borderRadius: 999, fontWeight: 500 }, sizeSmall: { height: 24 } } },
    MuiTooltip: {
      defaultProps: { arrow: true },
      styleOverrides: {
        tooltip: ({ theme }) => ({
          backgroundColor: theme.vars.palette.primary.main,
          color: theme.vars.palette.primary.contrastText,
          fontSize: 12,
          borderRadius: 8,
          padding: '6px 8px',
        }),
        arrow: ({ theme }) => ({ color: theme.vars.palette.primary.main }),
      },
    },
    MuiMenu: {
      styleOverrides: {
        paper: ({ theme }) => ({ borderRadius: 12, border: `1px solid ${theme.vars.palette.line.main}`, boxShadow: shadow.menu }),
      },
    },
    MuiDialog: { styleOverrides: { paper: { borderRadius: 16, boxShadow: shadow.dialog } } },
    MuiBackdrop: { styleOverrides: { root: { variants: [{ props: { invisible: false }, style: { backgroundColor: 'rgb(9 9 11 / .4)' } }] } } },
    MuiSnackbarContent: {
      styleOverrides: {
        root: ({ theme }) => ({ borderRadius: 12, backgroundColor: theme.vars.palette.primary.main, color: theme.vars.palette.primary.contrastText }),
      },
    },
    MuiAlert: { styleOverrides: { root: { borderRadius: 12, fontSize: 14, alignItems: 'center' } } },
    MuiListItemButton: { styleOverrides: { root: { borderRadius: 14 } } },
    MuiToggleButton: {
      styleOverrides: {
        root: ({ theme }) => ({
          textTransform: 'none',
          fontWeight: 500,
          paddingInline: 14,
          borderColor: theme.vars.palette.line.main,
          '&.Mui-selected': { backgroundColor: theme.vars.palette.background.muted, fontWeight: 600 },
        }),
      },
    },
    MuiLink: { defaultProps: { underline: 'hover' } },
  },
});
