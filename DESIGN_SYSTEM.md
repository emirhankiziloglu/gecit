# TRustDPI design system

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
| brand (TRustDPI red: logo only, never status) | `#D9432E` | `#FF7A66` |

Status uses one set everywhere (`StatusBadge`): neutral, info, pending,
success, danger, as a tint with a dot and a label that carries the meaning.

Type: Inter Variable. Page title 30/800, card title 16/600, body 14, hints 13.
Radii: controls 10, menus 12, cards and dialogs 16, workspace 20, badges full.
Cards: soft shadow in light, hairline and no shadow in dark. No ripple, no
uppercase buttons, motion 120–250 ms.

## Rules

- Four pages: Durum, Siteler, Uygulamalar, Ayarlar. Most people open the
  window to check it works or because something doesn't open; those two
  answers are on the first two pages.
- One filled primary button per page, only when there's a next step:
  the verdict's action on Durum (Başlat, Tekrar dene, Çalışan yönteme geç…),
  Test et on Siteler. Everything else is outlined or text.
- Status is never colour alone: every badge has a label.
- Settings are `SettingRow` / `SwitchRow` inside a titled `Section`.
- Outcome first in copy; mechanism (SNI, TLS records, measurements) behind
  a disclosure ("Ayrıntılar") or not at all.
- Anything that closes another program (restarting Discord) asks first, with
  Cancel focused.
- Every page opens at its top; the update banner shows on Durum only.
- Copy is Turkish and English (`useT('tr', 'en')`), Turkish first; Russian and
  Spanish in `src/locales`, keyed by the English.

## Why each piece exists

- **Durum, verdict:** one sentence answering "does it work?" (TRustDPI running,
  system proxy applied, Discord reachable with the method in use) and the one
  thing to do when it doesn't.
- **Durum, Discord's three services:** which part of Discord fails, when one does.
- **Durum, "Bir site açılmıyor mu?":** the way to the site test.
- No connection list or traffic totals: they answered no question the verdict
  and the site test don't, and a list of visited sites is the most private
  thing the app could keep. Only "Discord's traffic last went through …".
- **Siteler, site test:** a site tried every way, with the next step
  (add to the list, remove an exception, switch method, WARP).
- **Siteler, exceptions (all-sites mode):** banks, work VPNs and sites that
  misbehave through TRustDPI go directly.
- **Uygulamalar:** Discord (restart through TRustDPI, with evidence it did),
  WARP for programs that ignore the proxy, the addresses for manual setup.
- **Ayarlar, Yöntem:** the method in use and whether it works; the four ways
  under Ayrıntılar.
