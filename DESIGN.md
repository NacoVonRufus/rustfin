---
name: RustFin
description: Family net-worth tracker, French UI, local-first desktop app (Tauri + SvelteKit).
colors:
  # Light (base, :root). Source of truth: src/styles/tokens.css; keep value for value.
  ground: "#f7f8fa"
  surface: "#ffffff"
  surface-sunken: "#f3f4f6"
  sidebar: "#ffffff"
  border: "#e5e7eb"
  border-strong: "#d1d5db"
  ink: "#111827"
  ink-secondary: "#374151"
  ink-muted: "#5f6673"
  ink-faint: "#9ca3af"
  accent: "#2563eb"
  accent-solid: "#2563eb"
  accent-solid-hover: "#1d4ed8"
  on-accent: "#ffffff"
  accent-soft: "#eff4ff"
  focus: "#2563eb"
  gain: "#0f7b5f"
  loss: "#c43d0a"
  gain-soft: "#e7f4ef"
  loss-soft: "#fbebe4"
  danger: "#b91c1c"
  chart-cat-1: "#0571b0"
  chart-cat-2: "#e09c08"
  chart-cat-3: "#009e73"
  chart-cat-4: "#6a4ec7"
  chart-cat-5: "#d45e05"
  chart-cat-6: "#4eb0e6"
  chart-cat-7: "#c672a1"
  chart-cat-8: "#ada202"
  chart-seq-1: "#dde8fe"
  chart-seq-2: "#b5cbf3"
  chart-seq-3: "#91ade2"
  chart-seq-4: "#6e90d1"
  chart-seq-5: "#4d73bf"
  chart-seq-6: "#2c55ad"
  chart-seq-7: "#09369b"
  chart-div-1: "#ad3201"
  chart-div-2: "#ce6d50"
  chart-div-3: "#e7af9e"
  chart-div-4: "#e5e7eb"
  chart-div-5: "#90cdb6"
  chart-div-6: "#0ca47f"
  chart-div-7: "#007559"
  chart-surface: "#ffffff"
  chart-text: "#111827"
  chart-text-muted: "#5f6673"
  chart-grid: "#eef0f3"
  chart-axis: "#d1d5db"
  # Dark (prefers-color-scheme: dark unless data-theme="light", and data-theme="dark").
  ground-dark: "#0b0f19"
  surface-dark: "#111827"
  surface-sunken-dark: "#0e1421"
  sidebar-dark: "#0e1320"
  border-dark: "#1f2937"
  border-strong-dark: "#374151"
  ink-dark: "#f3f4f6"
  ink-secondary-dark: "#d1d5db"
  ink-muted-dark: "#9ca3af"
  ink-faint-dark: "#4b5563"
  accent-dark: "#60a5fa"
  accent-solid-dark: "#2563eb"
  accent-solid-hover-dark: "#1d4ed8"
  on-accent-dark: "#ffffff"
  accent-soft-dark: "#15233f"
  focus-dark: "#60a5fa"
  gain-dark: "#2ec4a0"
  loss-dark: "#ff8a65"
  gain-soft-dark: "#0f2a26"
  loss-soft-dark: "#33191a"
  danger-dark: "#f87171"
  chart-cat-1-dark: "#2887c8"
  chart-cat-2-dark: "#c18503"
  chart-cat-3-dark: "#009e73"
  chart-cat-4-dark: "#7a61dc"
  chart-cat-5-dark: "#cb5900"
  chart-cat-6-dark: "#399dd2"
  chart-cat-7-dark: "#c06c9b"
  chart-cat-8-dark: "#a09600"
  chart-seq-1-dark: "#213661"
  chart-seq-2-dark: "#364e7c"
  chart-seq-3-dark: "#4c6699"
  chart-seq-4-dark: "#6380b6"
  chart-seq-5-dark: "#7c9ad5"
  chart-seq-6-dark: "#95b5f4"
  chart-seq-7-dark: "#bad2ff"
  chart-div-1-dark: "#f98661"
  chart-div-2-dark: "#bc6448"
  chart-div-3-dark: "#7e4736"
  chart-div-4-dark: "#374151"
  chart-div-5-dark: "#196653"
  chart-div-6-dark: "#029678"
  chart-div-7-dark: "#0cc7a1"
  chart-surface-dark: "#111827"
  chart-text-dark: "#f3f4f6"
  chart-text-muted-dark: "#9ca3af"
  chart-grid-dark: "#1f2937"
  chart-axis-dark: "#374151"
typography:
  display:
    fontFamily: "Inter Variable, Inter, system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "3rem"
    fontWeight: 600
    lineHeight: 1.15
    letterSpacing: "-0.022em"
    fontFeature: "\"tnum\" 1, \"lnum\" 1, \"cv11\" 1"
  headline:
    fontFamily: "Inter Variable, Inter, system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "2rem"
    fontWeight: 600
    lineHeight: 1.15
    letterSpacing: "-0.022em"
    fontFeature: "\"tnum\" 1, \"lnum\" 1, \"cv11\" 1"
  kpi:
    fontFamily: "Inter Variable, Inter, system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "1.5rem"
    fontWeight: 600
    lineHeight: 1.15
    letterSpacing: "-0.022em"
    fontFeature: "\"tnum\" 1, \"lnum\" 1, \"cv11\" 1"
  page-title:
    fontFamily: "Inter Variable, Inter, system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "1.25rem"
    fontWeight: 600
    lineHeight: 1.15
    letterSpacing: "-0.015em"
  title:
    fontFamily: "Inter Variable, Inter, system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "1rem"
    fontWeight: 600
    lineHeight: 1.35
  body:
    fontFamily: "Inter Variable, Inter, system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 400
    lineHeight: 1.5
    fontFeature: "\"tnum\" 1, \"lnum\" 1, \"cv11\" 1"
  body-sm:
    fontFamily: "Inter Variable, Inter, system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "0.8125rem"
    fontWeight: 400
    lineHeight: 1.5
    fontFeature: "\"tnum\" 1, \"lnum\" 1, \"cv11\" 1"
  label:
    fontFamily: "Inter Variable, Inter, system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "0.8125rem"
    fontWeight: 500
    lineHeight: 1.5
  caption:
    fontFamily: "Inter Variable, Inter, system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "0.75rem"
    fontWeight: 400
    lineHeight: 1.5
rounded:
  xs: "4px"
  sm: "6px"
  md: "8px"
  lg: "12px"
  full: "999px"
spacing:
  "1": "0.25rem"
  "2": "0.5rem"
  "3": "0.75rem"
  "4": "1rem"
  "5": "1.25rem"
  "6": "1.5rem"
  "8": "2rem"
  "10": "2.5rem"
  "12": "3rem"
  "16": "4rem"
components:
  button-primary:
    backgroundColor: "{colors.accent-solid}"
    textColor: "{colors.on-accent}"
    typography: "{typography.label}"
    rounded: "{rounded.sm}"
    padding: "0 1rem"
    height: "36px"
  button-primary-hover:
    backgroundColor: "{colors.accent-solid-hover}"
  button-secondary:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sm}"
    padding: "0 1rem"
    height: "36px"
  button-secondary-hover:
    backgroundColor: "{colors.surface-sunken}"
  button-ghost:
    backgroundColor: "transparent"
    textColor: "{colors.ink-secondary}"
    rounded: "{rounded.sm}"
    padding: "0 1rem"
    height: "36px"
  button-ghost-hover:
    backgroundColor: "{colors.surface-sunken}"
    textColor: "{colors.ink}"
  button-sm:
    typography: "{typography.body-sm}"
    padding: "0 0.75rem"
    height: "30px"
  card:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.lg}"
    padding: "1.25rem 1.5rem"
  kpi-tile:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.lg}"
    padding: "1rem 1.25rem"
  field-input:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sm}"
    padding: "0 0.75rem"
    height: "36px"
  nav-item:
    textColor: "{colors.ink-secondary}"
    rounded: "{rounded.md}"
    padding: "0 0.75rem"
    height: "38px"
  nav-item-hover:
    backgroundColor: "{colors.surface-sunken}"
    textColor: "{colors.ink}"
  nav-item-active:
    backgroundColor: "{colors.accent-soft}"
    textColor: "{colors.accent}"
  month-chip:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    typography: "{typography.label}"
    rounded: "{rounded.full}"
    padding: "0 0.75rem"
    height: "30px"
  logo-tile:
    backgroundColor: "{colors.accent-solid}"
    textColor: "{colors.on-accent}"
    rounded: "{rounded.md}"
    size: "30px"
  empty-state-mark:
    backgroundColor: "{colors.surface-sunken}"
    textColor: "{colors.ink-muted}"
    rounded: "{rounded.md}"
    size: "44px"
---

# Design System: RustFin

## Overview

**Creative North Star: "The Figures Are the Heroes"**

RustFin2 plays the personal-finance category standard (the Finary / Linxo register) at full craft, by the owner's informed choice: calm white cards on a cool off-white ground, a light sidebar with a hairline edge, one blue, and numbers set so they read before anything else on the screen. The world is not trying to be unusual; it is trying to be exact. Every figure uses tabular lining digits, every amount is integer cents formatted by one helper, and every change is signalled by sign, drawn arrow, colour and words together.

Density is calm desktop: a 14px UI base, 4px spacing grid, 12px-radius cards with a hairline plus a soft offset shadow, a 64px header and a scrolling main column beside a fixed sidebar. Light and dark are equal citizens; dark sits on near-black navy, not grey.

What the standard does cheaply, this system refuses: loose alignment, proportional digits, grey-on-grey text below AA, shadows as decoration, and red/green as the only signal of gain or loss.

**Key Characteristics:**
- Inter Variable (optical sizing) with tabular lining figures and single-storey a everywhere.
- White cards on #F7F8FA (dark: #111827 on #0B0F19), hairline border plus soft shadow, 12px radius.
- One blue accent, spent only on five named places.
- « Centimes en retrait »: display amounts set euros in full ink, cents and € smaller and muted.
- Gain/loss in Okabe–Ito bluish green and vermilion, never colour alone.
- Charts read their palette from CSS variables at runtime; categorical order is fixed.

## Colors

A cool, near-neutral grey scale carries almost everything; one saturated blue marks position and action; a bluish-green / vermilion pair marks change.

### Primary
- **Ledger Blue** (`accent`, `accent-solid`; dark text/icon form `accent-dark`): active nav item text and icon, primary button fill, focus ring, the R2 logo tile, and the pending-month dot. Light: 5.2:1 on surface as text, white label on the solid fill 5.2:1. In dark the solid fill stays the light blue so the white label holds contrast; text, icons and focus switch to the lighter blue.
- **Ledger Blue Pressed** (`accent-solid-hover`): primary button hover.
- **Blue Wash** (`accent-soft`): fill of the active nav item only.

### Change pair (semantic, not decorative)
- **Gain Bluish Green** (`gain`, 5.2:1 on light surface; `gain-dark`): positive deltas, always with + sign and up arrow.
- **Loss Vermilion** (`loss`, 5.2:1 on light surface; `loss-dark`): negative deltas, always with − sign and down arrow.
- `gain-soft` / `loss-soft`: declared tint backgrounds for change chips; not yet used by the build.
- **Form Red** (`danger`): form errors only. Never a chart series, never a delta.

### Neutral
- **Cool Paper** (`ground`): app background; dark **Night Navy** (`ground-dark`).
- **Card White** (`surface`): cards, KPI tiles, inputs, month chip, tooltips; dark `surface-dark`.
- **Sunken Grey** (`surface-sunken`): hover fills, empty-state mark.
- **Sidebar** (`sidebar`): white in light, slightly lifted navy in dark; separated from content by a 1px `border` edge.
- **Hairline** (`border`) and **Rule** (`border-strong`): dividers and table rules; control borders and secondary button borders.
- **Ink** (`ink`, 16.7:1 on ground): primary text and figures. **Ink Secondary** (`ink-secondary`, 9.7:1): nav labels, field labels, ghost buttons. **Ink Muted** (`ink-muted`, 5.4:1 on ground, 5.8:1 on surface; dark ≥ 7:1): captions, hints, KPI labels, the cents tail, icons at rest. **Ink Faint** (`ink-faint`): non-text only (input hover border); never text, never placeholders.

### Named Rules
**The One Blue Rule.** The accent appears in exactly five places: the active nav item, the primary button, the focus ring, the R2 logo tile, and the pending-month dot. Links inherit it as text colour. Nothing else is blue; a second accent is a system change, not an extension.

**The Never Colour Alone Rule.** A gain or loss always carries its sign (+ / U+2212 −), a drawn arrow, its colour, and screen-reader words (« en hausse », « en baisse », « stable »). Zero is muted with a flat arrow and no sign.

**The Two Dark Blocks Rule.** Dark is declared twice in tokens.css with identical values: under `@media (prefers-color-scheme: dark) :root:not([data-theme="light"])` and under `:root[data-theme="dark"]`. Any dark value change lands in both blocks in the same edit.

## Typography

**Display Font:** Inter Variable, opsz axis, self-hosted from `static/fonts/inter/` (OFL), with Inter, system-ui, -apple-system, Segoe UI fallback.
**Body Font:** the same family; one family carries the whole UI.

**Character:** A neutral grotesque tuned for figures: `tnum`, `lnum` and `cv11` are on globally, so columns align and digits sit on the baseline without per-component work. Optical sizing is automatic, so the 48px hero tightens while 12px captions stay open.

### Hierarchy
- **Display** (600, 3rem / 48px, 1.15, -0.022em): net-worth hero amount (Money `hero`).
- **Headline** (600, 2rem / 32px, 1.15, -0.022em): secondary hero amount (Money `xl`).
- **KPI** (600, 1.5rem / 24px, 1.15, -0.022em): KPI tile values and Money `lg`.
- **Page title** (600, 1.25rem / 20px, 1.15, -0.015em): the header h1, single line with ellipsis.
- **Title** (600, 1rem / 16px, 1.35): card titles and empty-state titles.
- **Body** (400, 0.875rem / 14px, 1.5): UI default; prose capped at 46ch in empty states.
- **Body small** (400, 0.8125rem / 13px): table cells, deltas (at 500), small buttons.
- **Label** (500, 0.8125rem / 13px): field labels, KPI labels, month chip, rail tooltips.
- **Caption** (400, 0.75rem / 12px): hints, KPI notes, table headers (at 500), chart axis labels, « Données locales ».

### Named Rules
**The Tabular Everywhere Rule.** Every number on screen uses tabular lining figures. Never turn the global `font-feature-settings` off for a component that shows digits.

**The Centimes en Retrait Rule.** At display sizes (`lg`, `xl`, `hero`) an amount sets the euros in full ink and semibold, then the decimal comma, cents and € at 0.6em, weight 500, muted ink, zero tracking. The full amount is given once to assistive tech; the split parts are aria-hidden. At body size an amount is one plain run so table columns align.

## Layout

A two-column app grid filling the window height: a fixed sidebar (232px) and a main column that alone scrolls. Below 1024px the sidebar collapses to a 72px icon rail; labels become styled tooltips (surface, hairline border, raised shadow, 13px/500) shown on hover and keyboard focus and kept in the accessibility tree; the brand name becomes visually hidden; the pending dot moves to the icon's top-right corner; the month chip drops its « Mois ouvert » label; content padding drops from 32px to 24px; the KPI row goes from 4 to 2 columns.

The header is 64px, sticky, on a 92% ground tint with a saturate-and-blur backdrop and a hairline bottom edge: page title left, month chip right, no header button. Content is capped at 1200px with 32px padding. Pages stack sections on a 24px gap.

Spacing is a 4px grid (`spacing` 1 through 16). Controls are 36px tall (small 30px); nav items 38px with 2px between them.

**The Window Rule.** The app is a desktop window, not a page: the shell is `100vh`, the sidebar never scrolls away, and only the main column scrolls under the sticky header. Designed for ≥ 1100px, usable at 900px.

## Elevation & Depth

Hybrid and quiet: cards and KPI tiles are lifted by a 1px near-transparent hairline plus a soft, low shadow, just enough to separate white from off-white. A second, larger shadow is reserved for things that float over content (rail tooltips, the skip link). In dark, shadows become plain black at higher opacity and the card hairline becomes the `border-dark` grey, so depth is carried mostly by the surface step from ground to card.

### Shadow Vocabulary
- **Card** (`--shadow-card` with `--border-card`): every card and KPI tile at rest.
- **Raised** (`--shadow-raised`): floating layers only: rail tooltips, skip link.
- **Button lift** (literal, 1px): primary and secondary buttons carry a 1px ambient shadow; ghost carries none.

### Named Rules
**The Shadows Separate, Never Decorate Rule.** A shadow exists to separate a surface from what is behind it. No coloured glows, no hover lifts on cards, no shadow on the sidebar (it uses a hairline edge).

## Shapes

Softly rounded, consistent by role: 4px for shapes nested in or smaller than a control (segment buttons, keycaps, legend swatches), 6px for controls (buttons, inputs, selects, tooltips, skip link), 8px for nav items, the logo tile and the empty-state mark, 12px for cards and KPI tiles, full pill for the month chip, the pending dot and scrollbar thumbs. Borders are 1px hairlines throughout. Icons are one authored set on a 24px grid, 1.75 stroke, round caps and joins, decorative unless labelled; the select chevron is drawn from the same stroke and masked so it takes muted ink in both themes.

## Components

### Buttons
Restrained and solid: one primary per page view, the rest secondary or ghost.
- **Shape:** gently rounded (6px), 36px tall, 16px side padding, label 14px/500, optional trailing icon at 16px with an 8px gap.
- **Primary:** Ledger Blue fill, white label; hover goes to the pressed blue.
- **Secondary:** card-white fill, ink label, `border-strong` 1px border; hover fills sunken grey.
- **Ghost:** transparent, ink-secondary label; hover fills sunken grey and darkens to ink.
- **States:** colour transitions at 120ms on the out-expo curve; active nudges down 1px; disabled is 50% opacity with no nudge; focus is the global 2px focus-colour outline at 2px offset.
- **Small:** 30px tall, 12px padding, 13px label.
- **Navigation:** with `href` the component renders an `<a>` styled as a button; without it, a real `<button type="button">`.

### Cards / Containers
- **Corner Style:** 12px.
- **Background:** surface.
- **Shadow Strategy:** Card shadow plus card hairline (see Elevation).
- **Internal Padding:** 20px vertical, 24px horizontal; optional header row with a 16px/600 title and right-aligned actions, 16px below.
- **KPI tile:** same material, 16px × 20px padding; label (13px/500 muted), value (24px/600), note (12px muted). An empty value is « — » in muted ink with « pas encore de données » for screen readers. Tiles sit in a row of four on a 16px gap.

### Inputs / Fields
- **Structure:** label (13px/500, ink-secondary) above the control, 4px gap, then a hint (12px muted) or an error (12px danger) wired by `aria-describedby`.
- **Style:** 36px tall, surface fill, 1px `border-strong`, 6px radius, 12px padding, tabular figures.
- **Hover:** border shifts to ink-faint.
- **Focus:** border becomes the focus colour plus a 3px focus ring at 25% mix; no outline.
- **Error:** border becomes danger.
- **Select:** native arrow removed; the system's own 16px chevron sits 12px from the right in muted ink.

### Navigation
- **Sidebar:** brand row (30px R2 logo tile in Ledger Blue + 16px/600 wordmark), five sections, Paramètres pinned at the bottom of the nav, then a hairline-topped foot with the theme toggle and a muted « Données locales » lock line.
- **Items:** 38px, 8px radius, icon 20px in muted ink + label 14px/500 in ink-secondary. Hover: sunken fill, ink text. Active (`aria-current="page"`): Blue Wash fill, label and icon in Ledger Blue.
- **Pending-month dot:** 7px Ledger Blue dot with an 18% blue halo, at the end of « Saisie du mois », with the month announced in words.
- **Rail (< 1024px):** see Layout.
- **Month chip:** 30px pill in the header, calendar icon, muted « Mois ouvert » + month in ink 500. Display-only for now.

### Money (signature)
Integer cents in, text out through one helper (`src/lib/money.ts`): Intl fr-FR currency (narrow no-break thousands space, decimal comma, € suffix), typographic minus U+2212, a thrown error on non-integer cents. Sizes `body` (single run), `lg`, `xl`, `hero` (« centimes en retrait », see Typography). Self-check: `scripts/money.test.mjs` via `npm run test:money`.

### Delta
Inline signed change in cents or percent (one decimal, signed except zero): drawn arrow icon at 14px, signed value at 13px/500, sr-only direction words, optional muted label. Up = gain colour, down = loss colour, zero = muted with a flat arrow.

### Empty State
Centred in a card, 48px × 24px padding: a neutral 44px mark (sunken fill, 8px radius, 22px icon in muted ink), a 16px/600 title, a muted sentence (max 46ch), and the page's one action 24px below. The mark is never tinted with the accent.

### Charts
ECharts reads its palette at runtime: `readChartTheme()` collects the `--chart-*` variables, gain/loss and the font from the active `<html>`, and `echartsTheme()` turns them into a theme object (transparent background, muted 12px axis labels, no ticks, grid lines in chart-grid, 2px lines with 8px symbols, bars rounded 4px at the top). Re-read the theme after every theme change; never hard-code a chart colour.
- **Categorical:** 8 slots, Okabe–Ito hues re-stepped into the readable band (violet replaces Okabe–Ito black). Fixed order, never cycled; a 9th series folds into « Autres ». Validated with the dataviz `validate_palette.js` on #FFFFFF and #111827: all gates pass; worst adjacent pair light ΔE 10.1 under CVD / 20.7 normal, dark 8.9 / 19.1. Slots 1 to 3 pass all-pairs in both modes, so scatter plots and maps use at most 3 categories.
- **Sequential:** 7 steps on the accent hue, low to high. In light, ordinal use starts at step 3 (≥ 2:1 on surface).
- **Diverging:** 7 steps, strongest loss (vermilion) at 1, neutral grey at 4, strongest gain (bluish green) at 7.

**The Relief Rule.** Light categorical slots 2, 6 and 8 sit below 3:1 on white, so every chart ships direct labels or its table view; every chart has a table anyway.

### Setup wizard (`/bienvenue`)
Full window, outside the shell: the 64px header holds the R2 brand, a five-step progress row (18px dots: done = ink-secondary fill with a check, current = 5px Ledger Blue ring, pending = hairline ring; labels hidden below 1024px except the current one) and « Données locales » or « Quitter la configuration ». Body column 760px (1040px for the accounts step), 32px page title, 16px lead in ink-secondary, a sticky footer with Retour (ghost), « Ctrl + Entrée pour continuer » caption, Passer cette étape (ghost, optional steps only) and Continuer (primary).
- **Preset tile:** 1px hairline, 8px radius, label 14px/500 + ceiling caption; once added it gets an ink-secondary border and a small ink pill with a check and the count. No accent: the blue stays for the primary button.
- **Owner chip:** 36px pill, member colour dot, `aria-pressed`; pressed = ink-secondary border, sunken fill, check icon.
- **Amount fields** are right-aligned, parsed by `parseCents` and rewritten to « 1 234,50 » on blur. Errors appear under the field after Continuer, clear as soon as the field is edited, and focus moves to the first invalid field.
- **Demo notice:** sunken strip with a hairline border above page content, info icon, link to Paramètres.

## Do's and Don'ts

### Do:
- **Do** read every colour, radius, space and duration from the tokens in `src/styles/tokens.css`; DESIGN.md and that file match value for value.
- **Do** render every amount through `Money` (or `formatCents`), from integer cents, with the U+2212 minus.
- **Do** use « centimes en retrait » for amounts at 24px and above, and a single run at body size.
- **Do** give every change its sign, drawn arrow, colour and words (`Delta`).
- **Do** keep one primary button per view; route secondary actions to secondary or ghost.
- **Do** draw new icons on the 24px grid at 1.75 stroke with round caps, inline SVG.
- **Do** update both dark blocks in tokens.css together, and re-read the chart theme after a theme switch.
- **Do** honour `prefers-reduced-motion`: durations drop to 0ms.
- **Do** ship a table view (or direct labels) with every chart.

### Don't:
- **Don't** use the blue beyond its five places: no blue headings, badges, chart highlights or tinted empty-state marks.
- **Don't** use red or green as the only signal of change, and don't use `danger` for losses or chart series.
- **Don't** cycle the categorical palette or reorder its slots; fold the 9th series into « Autres ».
- **Don't** use more than 3 categories in scatter plots or maps.
- **Don't** set text in ink-faint, and don't drop body text below ink-muted.
- **Don't** add shadows for decoration or hover lift on cards.
- **Don't** set digits in proportional figures.
