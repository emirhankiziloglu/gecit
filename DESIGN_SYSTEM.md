# Geçit design system

Material UI v9 for behaviour and accessibility, with a calm surface: a faint
canvas, white cards with a soft shadow, one dark ink primary. Tokens live in
`src/theme.ts`; reusable pieces in `src/kit.tsx`.

## Tokens

| Role | Light | Dark |
| --- | --- | --- |
| frame (behind the sidebar) | `#FAFAFA` | `#0C0C0E` |
| canvas (inset workspace) | `#F4F4F5` | `#121215` |
| surface (cards, dialogs) | `#FFFFFF` | `#18181C` |
| surface-muted | `#F7F7F8` | `#1F1F24` |
| line / line-strong | `#E4E4E7` / `#D4D4D8` | `#2A2A30` / `#3A3A42` |
| ink (primary) | `#18181B` | `#FAFAFA` |
| brand (Geçit red: logo only, never status) | `#D9432E` | `#FF7A66` |

Status uses one set everywhere (`StatusBadge`): neutral, info, pending,
success, danger, as a tint with a dot and a label that carries the meaning.

Type: Inter Variable. Page title 30/800, card title 16/600, body 14, hints 13.
Radii: controls 10, menus 12, cards and dialogs 16, workspace 20, badges full.
Cards: soft shadow in light, hairline and no shadow in dark. No ripple, no
uppercase buttons, motion 120–250 ms.

## Rules

- One filled primary button per page: Start (Dashboard, when stopped) or
  Test now (Method). Everything else is outlined or text.
- Status is never colour alone: every badge has a label.
- Settings are `SettingRow` / `SwitchRow` inside a titled `Section`.
- Anything that closes another program (restarting Discord) asks first, with
  Cancel focused.
- Copy is Turkish and English (`useT('tr', 'en')`), Turkish first.

## Why each dashboard piece exists

- **Status:** is Geçit on, on which address, with which method.
- **Discord access:** can Discord's API, gateway and CDN be reached right now.
- **Metrics:** is traffic actually flowing, and are connections failing.
- **Sites through Geçit:** which domains went through, to confirm Discord does.
