# UI Design System

Status: Stage 1 baseline, **updated from the official reference image**
("Neon Mafia Empire Command Center.png", received 2026-12-23). The image is the
standard for the whole application. Tokens live in `src/styles/tokens.css`.
[DESIGN_REFERENCE.md](DESIGN_REFERENCE.md) records what was taken from the image
and what was chosen.

Source mark on each value: **(m)** = sampled from the reference image,
**(c)** = chosen to fill a gap the static image cannot show (hover, focus,
error, other screens).

## 1. Direction

**Neon mafia command center.** A near-black room lit by a night city through a
window. Dark charcoal panels with thin muted borders sit on a near-black page.
Deep crimson marks the active tab and the one primary action per view. Burgundy
gradients give weight to the profile card and the city hero. Muted gold is
reserved for crowns, section titles, links, rank and prestige. Data is dense:
11–13 px labels, 15–18 px values, tight rows.

Non-negotiable rules from the image:

1. **Panels are rectangles with small radii (6 px), not big rounded cards.**
   Only status pills, progress bars, avatars and the online dot are fully
   round. Nothing in the app has a radius above 10 px.
2. **Borders are 1 px, thin and muted** (`#26262B`), with a faint 1 px inner
   top highlight. No heavy shadows on in-page panels.
3. **Crimson is a signal, not a fill.** One crimson primary action per view,
   the active tab, the progress bar, danger marks and event titles. It stays
   under about 5% of pixels.
4. **Gold is prestige.** Crowns, section titles, "View all →" links, rank
   insignia, value accents, the gold-framed progression panel. Under about 3%.
5. **No real-money wording.** The image's "VIP Upgrade" card is the
   **progression panel** (gold frame, crown, earned tokens only).
6. No white cards, no big blue/purple gradients, no cartoon art, no emoji, no
   oversized buttons, no random colors, no radius-heavy "SaaS" tiles.

## 2. Color tokens

All values are CSS custom properties in `src/styles/tokens.css`.

### 2.1 Surfaces

| Token | Value | Use |
| --- | --- | --- |
| `--bg-void` | `#050506` (m) | Page behind panels, outer gaps |
| `--bg-base` | `#0A0A0C` (m) | Resource bar, main content floor |
| `--bg-nav` | `#0B0B0D` (m) | Top navigation bar |
| `--bg-panel` | `#0F0F12` (m) | All panels and cards |
| `--bg-panel-raised` | `#16161A` (m) | Quick-action rows, hovered rows, secondary buttons |
| `--bg-inset` | `#08080A` (m) | Chat input, wells, table header, inputs |
| `--bg-hover` | `#1C1C21` (c) | Row hover |
| `--bg-overlay` | `rgba(5,5,7,0.74)` (c) | Modal and drawer backdrop, 6 px blur |
| `--grad-card` | `linear-gradient(180deg, #2B0E17 0%, #160C11 48%, #0B0B0D 100%)` (m) | Profile card, org panel, hero side cards |
| `--grad-scrim` | `linear-gradient(180deg, rgba(8,8,10,0.10) 0%, rgba(8,8,10,0.50) 55%, rgba(8,8,10,0.96) 100%)` (m) | Over a hero photograph |
| `--grad-crimson` | `linear-gradient(180deg, #8F1422 0%, #6E0F1C 100%)` (m) | Active nav tab |
| `--grad-gold` | `linear-gradient(135deg, #1F1810 0%, #0E0E11 72%)` (m) | Progression (gold-framed) panel |
| `--grad-panel` | `linear-gradient(180deg, #131317 0%, #0D0D10 100%)` (c) | Tall right-column panels |

### 2.2 Lines

| Token | Value | Use |
| --- | --- | --- |
| `--line-subtle` | `#1B1B1F` (m) | Row dividers, table grid |
| `--line` | `#26262B` (m) | Panel and input borders |
| `--line-strong` | `#38383F` (c) | Hover border, focused input |
| `--line-gold` | `#6B5124` (m) | Progression panel frame, prestige marks |
| `--inner-light` | `rgba(255,255,255,0.04)` (m) | 1 px inset top highlight on panels |
| `--line-crimson` | `rgba(224,36,58,0.45)` (c) | Selected crimson row, danger hover |

### 2.3 Brand and signal colors

| Token | Value | Use |
| --- | --- | --- |
| `--crimson-700` | `#6E0F1C` (m) | Active tab gradient end, pressed primary |
| `--crimson-600` | `#8F1422` (m) | Active tab fill, burgundy button edge |
| `--crimson-500` | `#C21A2C` (m) | Primary action fill ("Start a Job") |
| `--crimson-400` | `#E0243A` (m) | Active tab bottom bar, progress bars, lightning icon, loyalty heart |
| `--crimson-300` | `#FF4D5E` (c) | Danger hover text, error text on dark |
| `--crimson-text` | `#F0465A` (m) | Crimson panel titles (event names) |
| `--burgundy-900` | `#2B0E17` (m) | Card gradient start |
| `--burgundy-800` | `#160C11` (m) | Card gradient middle |
| `--burgundy-700` | `#3E1120` (c) | Org banner, selected sidebar block |
| `--gold-700` | `#6B5124` (m) | Gold frame, gold star fill shadow |
| `--gold-600` | `#A17C36` (c) | Gold border hover, gold chart line dim |
| `--gold-500` | `#D2A548` (m) | Crown, section titles, links, value accents, gold button fill |
| `--gold-400` | `#E9C572` (m) | Gold text highlight, gold title on dark, gold button hover |
| `--gold-900` | `#1F1810` (m) | Progression panel background |
| `--cash` | `#4ED27A` (m) | Cash value and income delta (green) |
| `--green-600` | `#2F9E57` (m) | "Active" status pill fill |
| `--green-300` | `#7BE29B` (c) | Green hover, online count |
| `--cyan` | `#45C6E8` (m) | Token (diamond) icon, info marks |
| `--cyan-dim` | `#2A8FB0` (c) | Cyan border and chart fill |
| `--warn` | `#D2A548` (m) | Caution, understaffed, pending (shares gold) |
| `--danger` | `#E0243A` (m) | Error, wanted, destructive |
| `--info` | `#45C6E8` (m) | Neutral system info |
| `--police` | `#5B7FA6` (c) | Police, heat, wanted overlay on the map |
| `--rank` | `#B45CF0` (m) | Rank title under the name ("Boss") |

### 2.4 Text

| Token | Value | Use |
| --- | --- | --- |
| `--text-primary` | `#F3F1EC` (m) | Titles, values, names, message text |
| `--text-secondary` | `#A8A5A0` (m) | Row labels, body, subtitles |
| `--text-muted` | `#74727A` (m) | Timestamps, hints, disabled |
| `--text-label` | `#B9B5AE` (c) | Small-caps labels and panel eyebrows |

Chat username palette (in order): `#B45CF0`, `#58D97C`, `#45C6E8`, `#E9C572`,
`#F08A3C`, `#FF4D5E` (m). Color is assigned by a stable hash of the player ID so
a name keeps its color.

### 2.5 Map colors (chosen, the map is not in the image)

| State | Fill |
| --- | --- |
| Neutral | `#1B1B21` |
| Player / ally control | `#3E1120 → #C21A2C` by control amount |
| Rival control | `#2A2F3A` |
| AI organization | `#2A2114 → #6B5124` |
| Contested | diagonal hatch `#E0243A` at 35% over the base fill |
| Selected district | 1.5 px `#E9C572` outline with 5 px `rgba(233,197,114,0.25)` glow |
| Police overlay | 1 px `#5B7FA6` border, badge icon |

Contrast: body text ≥ 4.5:1 on its surface; large text and UI borders ≥ 3:1.

## 3. Typography

Fonts are bundled locally through `@fontsource` (latin subset). No CDN.

| Token | Family / weight | Size / line | Tracking | Use |
| --- | --- | --- | --- | --- |
| `brand` | Cinzel 700 | 20 / 24 | 0.02em | Wordmark "THE MAFIA EMPIRE", uppercase, nowrap, in a 292 px brand block |
| `brand-sub` | Inter 600 | 9 / 12 | 0.24em | Wordmark tagline, uppercase |
| `display` | Cormorant Garamond 700 | 28 / 32 | 0.005em | Screen hero titles |
| `display-sm` | Cormorant Garamond 700 | 22 / 26 | 0.005em | Panel hero, city name fallback |
| `hero-title` | Inter 700 | 22 / 26 (m) | 0 | City name on hero ("Los Santos") |
| `section` | Inter 700 | 15 / 20 (m) | 0.01em | Gold panel titles ("Active Events", "Your Stats") |
| `card-title` | Inter 600 | 13.5 / 18 (m) | 0 | Card headers ("Your Crew", "Your Businesses") |
| `label` | Inter 600 | 11 / 14 (m) | 0.09em | Small-caps labels, eyebrows, table headers, uppercase |
| `label-sm` | Inter 700 | 11 / 14 (m) | 0.06em | Links "View all →", "View Map →", status pills |
| `body` | Inter 400 | 13 / 19 (m) | 0 | Default text |
| `row` | Inter 400 | 12.5 / 17 (m) | 0 | Dense rows, panel list text, chat |
| `meta` | Inter 400 | 11 / 15 (m) | 0 | Timestamps, captions, hints |
| `value` | Inter 600, tabular | 15 / 20 (m) | 0 | Stat and resource values |
| `value-lg` | Inter 700, tabular | 18 / 22 (m) | 0 | Resource bar values, net worth, hero progress |
| `nav` | Inter 500 | 13 / 16 (m) | 0.01em | Top nav labels |
| `mono` | JetBrains Mono 500 | 12 / 17 | 0 | Invite codes, IDs, logs |

Rules: money, timers, percentages and stats always use `font-variant-numeric:
tabular-nums`. Gold section titles are `section` in `--gold-500`. The serif is
never used inside tables or buttons. Money uses thin spaces or commas per
locale and always shows cents when the value is not whole.

## 4. Spacing, size, radius, border, elevation

- **Spacing base 4 px.** Steps: 2, 4, 6, 8, 10, 12, 14, 16, 20, 24, 32.
  Panel padding 14 px (dense 12). Gap between panels 10 px. Page padding 10 px.
  Row vertical padding 6 px (dense list) to 8 px.
- **Heights:** top nav 64 px, active tab block fills the nav height minus 6 px,
  resource bar 44 px, nav/resource icons 18 px, row thumbnails 36 px, event
  thumbnails 56 × 44 px, crew crest 72 px, buttons 30 / 34 / 38 px, inputs
  32 px, progress bar 5 px (hero band 6 px), status pill 20 px.
- **Desktop grid:** left column 280 px, right column 320 px, center fluid
  (min 680 px), 10 px gaps. Window minimum 1280 × 780, default 1440 × 900.
  Left and right columns collapse to 48 px rails; below 1200 px the right column
  moves under the center as a 2-column strip. Main content is never below
  680 px.
- **Radii:** panel 6 px, button 5 px, input 5 px, thumbnail 5 px, row hover
  rectangle 6 px, modal 8 px, thumbnail-large 6 px, status pill 999 px,
  progress bar 999 px, avatar circle. **Hard maximum 10 px.**
- **Borders:** 1 px `--line` on every panel, input and secondary button; 1 px
  `--line-subtle` for row dividers inside panels (the last row has none);
  1 px `--line-gold` for the progression panel; no 2 px borders except the
  active-tab bottom bar (3 px) and the selected-nav left bar (3 px).
- **Elevation:** panels are flat with `var(--inner-light)` as `inset 0 1px 0 0`.
  Popovers, dropdowns and modals use `0 14px 36px rgba(0,0,0,0.6)` plus a 1 px
  `--line` border. The hero image is the only large depth element.
- **Motion:** hover/focus 110 ms, tab and row highlight 140 ms, popover/modal
  180 ms, drawer 220 ms, easing `cubic-bezier(.2,.7,.2,1)`. Report numbers may
  count up over 400 ms. Reduced motion (OS or Settings) removes all of it.
  No animation while large lists scroll.
- **Z-index:** content 0, sticky headers 10, resource bar 20, top nav 30,
  popover 40, drawer 50, modal 60, toast 70.

## 5. Shell layout (from the image)

```
+--------------------------------------------------------------------------------+
| TOP NAV 64px  [crown] THE MAFIA EMPIRE        [Home][My Empire][Crimes] ...   |
|               BUILD · CONTROL · DOMINATE       bell(3)  [avatar KingAlex ▾]    |
+--------------------------------------------------------------------------------+
| RESOURCE BAR 44px  [$ $2,487,650 +$125,430/hr +] [◆ 12,450 +] [★ 14,780 +]   |
|                    [♥ 98% Loyalty +]                  [date 7:14 PM ☾] [pin]  |
+--------------+-------------------------------------------+---------------------+
| LEFT 280px   | CENTER (fluid)                            | RIGHT 320px         |
| Profile card | Hero card: photo, city, weather chip     | Active Events       |
| (gradient)   | Territory Control band + View Map button  | Your Stats (Today)  |
| Quick Actions| [Your Crew][Your Businesses][Recent Act.] | Global Chat         |
| Progression  | (screen content continues below)          | (context panels)    |
+--------------+-------------------------------------------+---------------------+
```

- **Top nav:** brand block 292 px; nine tabs (Home, My Empire, Crimes,
  Businesses, Territory, Crew, Wars, Marketplace, More ▾), each an icon over a
  13 px label. Active tab: crimson gradient block with 3 px `--crimson-400`
  bottom bar and white icon and label. Inactive: `--text-secondary`, hover
  `--bg-panel-raised`. Bell icon with a crimson count badge. Profile chip:
  32 px round avatar with a green online dot, name 13 px, rank 11 px in
  `--rank`, chevron.
- **Resource bar:** resource cells left, clock and location right. Each cell:
  18 px colored icon, `value-lg`, `+` icon button (26 px, `--bg-panel-raised`,
  1 px border), optional green delta. Dividers between cells: 1 px
  `--line-subtle`, 20 px tall. Location cell uses a pin icon and the city name.
  Money in `--cash`, tokens with `--cyan` diamond, respect with `--gold-500`
  star, loyalty/health with `--crimson-400` heart.
- **Left column:**
  - **Profile card:** `--grad-card`, 280 px wide, portrait fills the top
    (square-ish, bottom fades into the card), crown + name 16 px 700, rank
    13 px in `--rank`, then stat rows (icon 14 px colored, label
    `--text-secondary` 12.5 px, value right 13.5 px 600). A progress row:
    label "Progression" + value "2,010 / 5,000" over a 5 px crimson bar.
  - **Quick Actions panel:** header "Quick Actions" 12.5 px 600 with a small
    icon. Rows are 32 px rectangles (`--bg-panel-raised`, 1 px border, 5 px
    radius, 6 px gap), icon 15 px + label 12.5 px 600. The first row is the
    crimson primary (`--crimson-500`, border `--crimson-400` at 40%).
  - **Progression panel:** `--grad-gold`, 1 px `--line-gold` border. Left: gold
    crown in a tinted square (48 px). Right: title 15 px 700 in `--gold-400`,
    one line of 11 px text, gold button (`--gold-500` fill, `#1A1305` text,
    5 px radius). No price and no real-money wording.
- **Center column:**
  - **Hero card:** 6 px radius, 1 px `--line`, 16:6 photo with `--grad-scrim`
    overlay. Top-left: pin icon + city name (`hero-title`) + subtitle 11 px.
    Top-right: weather chip (cloud/sun icon, 22 px temperature, 11 px text) on
    `rgba(15,15,18,0.72)` with 1 px `--line`, 6 px radius. Bottom band: dark
    translucent strip (`rgba(8,8,10,0.80)`), crimson target icon in a tinted
    square, title 15 px 700, one line 12.5 px `--text-secondary`, 6 px
    progress bar in `--crimson-400` on `#2A2A30`, and a secondary button
    "View Map →" (34 px, `--bg-panel-raised`, 1 px `--line-strong`).
  - **Three-panel row:** equal columns, 10 px gap, each panel 6 px radius.
    - **Your Crew:** lion-crest emblem 72 px in a gold-edged square; right:
      org name 14 px 700, member and respect rows 12.5 px; bottom line
      "♛ Crew Leader: …" 12 px with gold crown; full-width secondary button
      "Manage Crew" 34 px. Header link "View Crew →".
    - **Your Businesses:** rows of 36 px thumbnail + name 12.5 px 600 + income
      11.5 px `--text-secondary` + 20 px green "Active" pill (right). Up to 4
      rows, then "View All →". Header link "View All →".
    - **Recent Activity:** rows with a 28 px icon tile (tinted background
      `rgba(color, 0.12)`, colored icon), two-line 12 px text, right-aligned
      11 px timestamp in `--text-muted`.
- **Right column:**
  - **Active Events:** header: crimson lightning icon + gold title + "View All
    →". Each row: 56 × 44 px thumbnail with 5 px radius; title 13 px 700 in
    `--crimson-text` or `--gold-400`; description 12 px `--text-secondary`
    (up to 2 lines); countdown row: 13 px clock icon + 11 px muted text
    ("Ends in: 6d 4h"). Rows separated by 1 px `--line-subtle`.
  - **Your Stats (Today):** rows of colored icon (16 px) + label 12.5 px +
    right-aligned value 13.5 px 600.
  - **Global Chat:** header with chat icon, gold title, green member count on
    the right (people icon + count). Message list: username 12.5 px 600 in its
    palette color, message 12.5 px `--text-primary`, 6 px gap, virtualized.
    Input: `--bg-inset`, 1 px `--line`, 5 px radius, 34 px tall, placeholder
    `--text-muted`, send button 30 px square at the right.
- **Sub-navigation:** groups with more than one screen show a tab strip under
  the page header (label 12 px, active underline 2 px crimson). Not in the
  image; follows the same grammar.

## 6. Component inventory (rules)

| Component | Rules |
| --- | --- |
| `Panel` | 6 px radius, 1 px `--line`, `--bg-panel`, 14 px padding, optional header (title + right link/action) and footer. `gradient` variant uses `--grad-panel`; `hero` variant uses `--grad-card`; `gold` variant is the progression panel only |
| `PanelHeader` | Title 13.5 px 600 `--text-primary` with optional leading icon; right side: gold `LinkArrow` ("View all →") or an icon button |
| `SectionTitle` | Gold 15 px 700 (right-column panels, page sections) |
| `LinkArrow` | 11 px 700, `--gold-500` (hover `--gold-400`), trailing →, uppercase for "View All" |
| `Button` | `primary` crimson fill (`--crimson-500`, hover `#D02035`, pressed `#A81626`, text white), `secondary` (`--bg-panel-raised`, 1 px `--line-strong`, text `--text-primary`), `ghost` (text only), `danger` (1 px `--crimson-400`, text `--crimson-300`), `gold` (fill `--gold-500`, text `#1A1305`; progression only). Sizes 30 / 34 / 38 px, 5 px radius, label 12.5–13 px 600–700. One primary per view. Always a verb |
| `IconButton` | 26–30 px square, `--bg-panel-raised`, 1 px border, 5 px radius, required aria-label and tooltip |
| `ResourceCell` | Icon + `value-lg` + optional delta + `+` button; divider on the right |
| `StatRow` | Colored icon 14–16 px + label 12.5 px + right value 13.5 px 600 tabular. Row 24–26 px |
| `ProgressBar` | 5 px (hero band 6 px), 999 px radius, track `#2A2A30`, fill `--crimson-400` (or green for business fill, gold for season) |
| `StatusPill` | 20 px tall, 999 px radius, 11 px 700 uppercase label; `active` green `--green-600`, `pending` gold tint, `danger` crimson tint, `neutral` raised gray |
| `Thumbnail` | 5 px radius, object-cover, fixed sizes (28 icon tile, 36 list, 56 × 44 event, full-width hero), lazy loaded, explicit width/height |
| `QuickActionRow` | 32 px row, `--bg-panel-raised`, 1 px border, 5 px radius, icon 15 px + label 12.5 px 600; first row crimson primary; hover border `--line-strong` |
| `EventRow` | Thumbnail + colored title + 2-line description + clock countdown; divider between rows |
| `ActivityRow` | Tinted icon tile 28 px + 2-line text + right timestamp |
| `ChatMessage` | Colored username 12.5 px 600 + message 12.5 px; grouped within 5 minutes; own messages show a small "you" mark in `--text-muted` |
| `ChatInput` | Inset input 34 px, max 500 chars, counter appears from 400, disabled send when empty or rate-limited, rate-limit line 11 px `--warn` |
| `DataTable` | Sticky header in `--bg-inset` with `label` 11 px, rows 32 px (dense 28), numeric right aligned, hover `--bg-hover`, selected row left 3 px crimson bar, virtualized above 50 rows, column visibility menu |
| `Tabs` | Underline 2 px crimson, label 12–13 px; used for sub-navigation and chat channels |
| `FilterBar` | Inset search input, select filters, removable chips, result count |
| `Modal` | 480–640 px, 8 px radius, `--bg-panel`, 1 px `--line`, backdrop `--bg-overlay`, title `section`, footer with `Cancel` + verb |
| `Drawer` | 420 px right side, full height, `--bg-panel`, 1 px left border |
| `ConfirmDialog` | States the exact amount and consequence; destructive button uses `danger` fill only on confirm |
| `Toast` | Bottom-right, `--bg-panel-raised`, 1 px `--line-strong`, left 3 px semantic bar, 4 s (errors stay until dismissed) |
| `Timer` | Tabular countdown in local time and relative form; refetches at zero |
| `RankInsignia` | Custom SVG, gold for top ranks, shown at 14–20 px |
| `Emblem` | Crest builder: shape, monogram, gold or crimson line work; roster crest displays at 72 px in a gold-edged square |
| `Portrait` | Bundled noir portraits, round for avatars, full-bleed fade for the profile card |
| `Field` | Label 11 px small caps, input 32 px, hint 11 px, error 11 px `--crimson-300`; money fields show formatted cents |
| `EmptyState` | Icon tile, one-line reason, one action button |
| `ErrorState` | Stable error code, plain message, Retry, "Copy details" |
| `Skeleton` | Panel-shaped, static block in `--bg-panel-raised`, no fast shimmer; static in reduced motion |
| `Sparkline` / `BarChart` / `Donut` | SVG only, gold/crimson/green tokens, values table toggle |
| `CityMap` | SVG district polygons with the map palette; pan by drag, zoom by wheel or buttons (0.6×–2.5×); layer toggles (owner, control, police, unrest, battles); legend; tooltip; district table view as an equal alternative |
| `LedgerTable` | Date, description, account, debit, credit, running balance; 11 px meta; CSV export |
| `CommandPalette` | Ctrl+K or search icon; jumps to screens, districts, assets, actions |

Interactive states: hover border `--line-strong` or background `--bg-hover`;
focus-visible ring 2 px `--gold-400` offset 2 px; active/pressed darkens one
step; disabled 45% opacity with a tooltip that says why.

## 7. Interaction rules (mouse only)

- No WASD, no character movement, no mouse-look. Drag is used only for map pan
  and sliders.
- Hover may reveal row actions, but every action also exists in the row menu or
  the detail panel. No action is hover-only.
- Right-click and double-click are never required.
- Money and time are confirmed in full before commit ("Start Operation —
  costs $12,500.00, 30 energy, ends in 12m"). Success chance shows the exact
  percent and the top modifiers.
- Operation, auction and cooldown ends show local time and relative time.
  Timers are never computed as "done" on the client; they refetch at zero.
- The world status pill (Live, Paused — no host, Reconnecting, Relayed, Solo)
  is always visible in the top nav in multiplayer.

## 8. Imagery and iconography

- City hero: one 1600 px WebP per city (≤ 120 KB), dark graded, night city
  with a scrim. District thumbnails 208 × 116 px (≤ 15 KB). Event and business
  thumbnails 96 px (≤ 10 KB). All bundled locally, credits in
  `src/assets/credits.json`. Sources must be CC0/public domain or generated
  for this project; no hotlinks.
- Portraits: 24 bundled noir portraits, chosen at Character Creation.
- Icons: `lucide-react`, 1.5–1.75 px stroke, sizes 13 / 15 / 18 / 20. Custom
  SVG only for the crown, rank insignia, org emblems, city crests and the app
  mark. Icon tiles use a 12% tint of the icon color.
- App icon: gold crown over a burgundy `#8F1422` rounded square, `.ico` with
  16–256 px sizes.

## 9. Audio

Master, Music, Ambience, Effects sliders (0–100) and mute. Off by default until
the player enables audio. Low city ambience bed, restrained UI clicks and
confirm tones. Ogg Vorbis, lazy loaded, paused when the window is hidden.

## 10. Accessibility

- Contrast AA. `--text-muted` is not used for body copy, only timestamps,
  hints and disabled states.
- Focus-visible ring on every control; Esc closes overlays; focus returns to the
  trigger.
- ARIA labels on icon buttons; live regions for toasts and resource changes;
  `aria-sort` on sortable headers.
- Color is never the only signal: pills have text, map states have a legend and
  a table view.
- Text scale 100 / 110 / 125% in Settings; layouts reflow without clipping.
- Click targets 26 px minimum (toolbar), 30–34 px for primary actions.

## 11. Performance rules

- Lists above 50 rows are virtualized; tables render only the visible window.
- Images lazy load with fixed dimensions. The hero photo loads after first
  paint.
- No polling. Data updates come from session events. Timers tick once per
  second only when visible. Hidden screens stop timers.
- Chat keeps 500 messages in memory. Charts are SVG with at most 60 points.
- Animation only on transform and opacity.

## 12. Do and do not

| Do | Do not |
| --- | --- |
| Use 6 px rectangles with a 1 px `#26262B` border | Use 16–24 px rounded cards or pill panels |
| Use one crimson primary action per view | Fill every header and button with crimson |
| Put gold on titles, links, crown and prestige | Make gold a background for large areas |
| Show 11–13 px labels and 15–18 px values | Use 28 px values for every stat |
| Use the gradient only on the profile, hero and progression cards | Gradient every panel |
| Say "Empire Progression" with earned tokens | Write "VIP", a price or "buy" |
| Show real empty states with one action | Leave blank panels or "coming soon" |
| Show the world status honestly | Make a paused world look live |
