# Design reference — "Neon Mafia Empire Command Center.png"

Status: **received and applied** (2026-12-23). The image is the standard for the
whole application. [UI_DESIGN_SYSTEM.md](UI_DESIGN_SYSTEM.md) holds the tokens
and component rules taken from it. The earlier "pending reference" note is
dropped.

## 1. What the image shows

One desktop dashboard, 1656 × 948 px:

- **Top nav:** crown mark, "THE MAFIA EMPIRE" wordmark, small tagline
  "BUILD · CONTROL · DOMINATE", nine tabs with icon over label, the active Home
  tab as a deep crimson block with a bright red bar on its bottom edge, a
  notification bell with a red count badge, and a profile chip (avatar,
  KingAlex, Boss, online dot, chevron).
- **Resource bar:** four resource cells on the left (cash with a green `$` icon
  and a green `+$125,430/hr` delta, cyan diamond, gold star, red heart
  "98% Loyalty"), each with a small `+` button, then on the right a date and
  time with a moon icon and a location "Los Santos, CA" with a pin.
- **Left column:** a profile card with a full-bleed portrait fading into a
  burgundy-to-near-black gradient. Gold crown and name, purple rank, five
  icon–label–value stat rows, a progress bar with "Progression 2,010 / 5,000",
  a boxed "Quick Actions" list where the first row is crimson and the rest are
  dark, and a gold-framed "VIP Upgrade" card.
- **Center column:** a wide cinematic city hero (night skyline, helicopter
  searchlight) with a pin and city name, a weather chip, and a dark band holding
  the "Territory Control" title, one line of text, a red progress bar and a
  "View Map →" button. Under it a row of three panels: Your Crew (lion crest
  emblem in a gold frame, org name, members, respect, leader line, button),
  Your Businesses (thumbnail rows, income, green "Active" pills, "View All →"),
  Recent Activity (colored icons in tinted squares, two-line text, right-aligned
  timestamps).
- **Right column:** Active Events (crimson lightning icon, rows with image
  thumbnails, crimson or gold titles, "Ends in: …" countdowns, "View All →"),
  Your Stats (Today) (colored icon, label, right-aligned value), Global Chat
  (green member count, colored usernames, white message text, input with a send
  button).

## 2. What was taken from the image

- The near-black page (`#050506`) and darker panel tone (`#0F0F12`).
- The crimson active tab (`#8F1422` fill, `#E0243A` bottom bar), the red
  primary action (`#C21A2C`), and the red progress bar (`#E0243A`).
- The burgundy-to-near-black gradients (`#2B0E17 → #160C11 → #0B0B0D`).
- Gold (`#D2A548`) for the crown, section titles, value accents and links, with
  a dark brass border (`#6B5124`) for the gold-framed panel.
- Resource icons: green cash (`#4ED27A`), cyan diamond (`#45C6E8`), gold star
  (`#D2A548`), red loyalty (`#E0243A`).
- The green "Active" pill (`#2F9E57`) and the purple rank text (`#B45CF0`).
- Type roles: 11–13 px labels, 15–18 px values, small-caps tracking, bold
  titles.
- Thin 1 px muted borders (`#26262B`), 10 px gaps, 14 px panel padding, 6 px
  panel radii.
- The exact panel inventory and placement described in section 1.

## 3. What was chosen, not taken from the image

- Hover, focus, active and disabled states (not visible in a static image).
- Secondary and error text shades, the warning amber, and the police blue.
- Extra map colors for rival and AI control (the map is not in the image).
- The exact font families: Cinzel (wordmark), Cormorant Garamond (display),
  Inter (UI), JetBrains Mono (IDs). The image shows a classical serif wordmark
  and a neutral sans UI; these are the closest bundled open fonts.
- The window sizes and the collapse behavior of the sidebars (the image shows
  only the expanded 16:9 layout).

## 4. One rule that changes the image's wording

The image's gold-framed "VIP Upgrade" card is built as a **progression panel**:
same gold frame, crown, gradient and gold button, but no real-money wording.
It is titled "Empire Progression", shows earned progression (tokens come only
from play; nothing is ever bought with real money), and its button opens the
progression tracks. No price, no "buy", no "VIP".

## 5. How the match was applied

- Tokens live in `src/styles/tokens.css` and are documented in
  UI_DESIGN_SYSTEM.md with a source mark: **(m)** = sampled from the reference
  image, **(c)** = chosen.
- The shell (top nav, resource bar, left column, center column, right column)
  is built from those tokens in Phase 0 as a "System" page and is compared with
  the image in the browser.
- Screens not shown in the image (tables, map, modals, war room, forms) use the
  same panel grammar: rectangle, 6 px radius, 1 px `#26262B` border, 14 px
  padding, same type roles and colors.
- Any future visual change goes through tokens, not one-off styles.
