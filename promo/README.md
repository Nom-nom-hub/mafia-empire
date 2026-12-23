# Mafia Empire — promo film and store assets

Everything in this folder is made from the real game: real engine, real saves, real clicks in a
headless browser, and a music score generated from scratch. No voiceover, no paid assets.

| File | What it is |
| --- | --- |
| `mafia-empire-promo.mp4` | Promo film, 96.0 s (2,880 frames), 1920x1080, 30 fps, H.264 High yuv420p CRF 16 + AAC 256 kbps stereo 48 kHz, 56.4 MiB (59,117,600 bytes), −16.7 LUFS |
| `poster.png` | Poster frame, 1920x1080 PNG (title card, t = 3.9 s) |
| `itch-cover.png` | itch.io cover, 630x500 PNG |
| `screenshots/01-dashboard.png` | Real `/` dashboard in the late game (Next moves, City Campaign, milestones) |
| `screenshots/02-crimes.png` | Real `/crimes` board (Start a Job) |
| `screenshots/03-businesses.png` | Real `/businesses` page (staff roles, upgrades, sell/close, ledger trail) |
| `screenshots/04-territory.png` | Real `/territory` city map (district tiles, city share, rivals) |
| `screenshots/05-boss-of-the-city.png` | Real Boss of the City milestone card |

## Build that was shot

Taken from **PR #6** — head branch `fix/game-loop-next-moves` at `b8a520c` (merge-base with `main`:
`0d75112`). That is the branch that carries the "loop and pace" work: 41 crimes, faster early pace,
Next moves panel, Campaign Tracks and the Respect / Loyalty dialogs. There is no separate local
branch named `loop-and-pace`; PR #6 is its head.

`main`, and with it PR #5 (`finish-shipped-ui`), was **not** the source. Re-shoot after either PR
merges (see below).

## Shot list

Times are film time. Every gameplay shot in scenes 2–11 is a captured clip of the real front end
(Vite dev server + `me-simctl` engine) at 1920x1080, moved with a slow camera push/drift in the
compositor. Text is animated over the footage.

| # | Time (s) | Scene | Real footage | On-screen type | Audio |
| --- | --- | --- | --- | --- | --- |
| 1 | 0.0 – 6.6 | Title card | Key art (city, boss portrait, lion crest) | "VESPER BAY · TWELVE DISTRICTS · ONE THRONE" / **THE MAFIA EMPIRE** / "BUILD · CONTROL · DOMINATE" / "A mafia strategy MMORPG · Windows PC" | Low string drone, horn swell, timpani, choir; theme motif (D–F–A–G–F–E–D) |
| 2 | 6.6 – 14.2 | Create your boss | `create` clip: character creation — type first and last name, pick a face, "Found your empire" | "NEW SOLO WORLD · VESPER BAY" / **EVERY EMPIRE STARTS WITH A NAME** / "Vito Moretti · The Boss · Enforcer" | Piano + harp, heartbeat pulse, typing ticks |
| 3 | 14.2 – 21.2 | Day one dashboard | `dashboard` clip: fresh world, scroll over city hero band, City Campaign bar, milestones | "DAY ONE · LANTERN QUARTER" / **ONE CORNER BAR. TWELVE DISTRICTS.** | Groove enters: ostinato, bass, kick, sidestick, shaker |
| 4 | 21.2 – 30.2 | Next moves | `nextmove` clip: Next moves panel, click **Do it now** on Run Pickpocket, real outcome notice and ledger answer | "NEXT MOVES" / **NEVER A DEAD END** / "The three best moves for your minute — with real costs and real payouts." / "One click. A job done. The ledger answers." | Strings take the melody; UI ticks on the click |
| 5 | 30.2 – 38.8 | Crimes | `crimes` clip: `/crimes` board, open Wallet Dip in Maple Heights, **Start job**, outcome panel with roll, chance, heat and payout | "41 CRIMES · TEN TRACKS · TWELVE DISTRICTS" / **FROM PICKPOCKET TO EMPIRE** / "Energy, cooldowns and heat. Every attempt rolls against the real rules." | Brass stabs, toms, melody on violins; coin/tick accents |
| 6 | 38.8 – 46.8 | Businesses earning | `businesses` clip: Corner Bar, staff roles, scroll to Chop Shop, **Collect** a day of waiting income through the ledger | "BUSINESSES · DAILY INCOME" / **THEY EARN WHILE YOU SLEEP** / "Income posts at every day boundary. Collect moves it through the ledger." | Chords Dm F Gm A; cash/register ticks |
| 7 | 46.8 – 55.2 | City map | `map` clip: `/territory` city map, select Old Town Row, **Claim · $45,000**, **Confirm claim**, tile flips; city share climbs | "CITY MAP" / **TAKE THE MAP, BLOCK BY BLOCK** / "Claim a district. Hire guards. Watch your city share climb." | War drums enter, 16th low ostinato, low brass, choir; riser into the war |
| 8 | 55.2 – 62.8 | War and district take | `wars` clip: `/wars` war room, Lv. 5 mobster guard roster, Crimson Court shown as BROKEN, then the `district` clip: Old Town Row now **YOUR CREW · 100% control** | "WAR ROOM" / **BREAK A RIVAL. TAKE THE BLOCK.** / "Declare war. Hire elite guards. Attack from district detail." / "Old Town Row is yours." | Hit at 55.2, war-horn theme (D–A–Bb–A–G–A–D), choir, accent at 59.2 when the district lands |
| 9 | 62.8 – 70.8 | Police heat and raid | `police_squad` clip: `/police` Lantern Quarter **Raid Squad** investigation; `police_raid` clip: raid resolution in the job log — cash counted and seized, exile order shown | "POLICE HEAT" / **PATROLS. WARRANTS. RAID SQUAD.** / "Heat draws investigations. Bribe, lay low — or brace for the raid." / in red: "The raid lands. The ledger remembers." | Tension: tremolo strings, pulse, sparse hits, siren-like muted trumpet; alarm + seizure hits |
| 10 | 70.8 – 80.2 | Crew, Respect, Loyalty, Campaign Tracks | `dialogs` clip: late-game `/crew`, then the real **How to earn respect**, **Crew loyalty** and **Campaign Tracks** dialogs opened from the resource bar | "THE CREW" / **RESPECT IS EARNED. LOYALTY IS KEPT.** / chapters Respect · Loyalty · Campaign Tracks | Warm groove returns, harp arpeggios, piano melody |
| 11 | 80.2 – 89.2 | Boss of the City, and the game goes on | `boss` clip: **Boss of the City** milestone card ("The city answers to you", reward $100,000.00 + 25 reputation) → **Continue building**; `lategame` clip: 75.0 % control, 9 of 12 districts, $792K cash, federal task force notice | "BOSS OF THE CITY" / **BOSS OF THE CITY** / "Hold 70% of Vesper Bay for ten days. $100,000 and 25 reputation." / "The run goes on. Rivals come back. The federal task force is watching." | Full hero statement of the theme, timpani, brass, choir |
| 12 | 89.2 – 96.0 | End card | Key art | **THE MAFIA EMPIRE** / "BUILD · CONTROL · DOMINATE" / "OUT NOW — Windows 10/11 · v1.0.0" / "PLAY — Solo campaign · 12 districts · 41 crimes" | Final D major cadence, timpani roll, harp flourish, ring out |

Film length is 96.0 s (2,880 frames at 30 fps). Scene boundaries are in `B = [...]` in both
`film/film.html` (the `B` array) and `scripts/film/score.py`.

## How it is made

1. **World states** — `scripts/world-seed` is a small Rust helper crate. It links the game's own
   `me-app` API and prepares save files for the world we want to show (`empty`, `fresh`, `city`,
   `collect`, `claim`, `empire`, `war`, `police_squad`, `police_raid`, `boss`, `lategame`) plus the
   tick logs that make a day of income wait to be collected, a raid resolve, a rival break and the
   Boss milestone fire. This is the same approach as the project's own `run_lifecycle` tests. Pure
   API calls do the work; a few raw pins set district counts, a rival status and ledger grants where
   no test helper exists. Read the crate if a save fails to load on a newer build.
2. **Capture** — `scripts/capture/capture.mjs` (Playwright, Chromium headless) serves the real front
   end from a worktree of the chosen build with `vite`, with the repo's dev bridge (`engineBridge`)
   spawning `target/debug/me-simctl ipc <cmd> --data-dir out/dev-world`. For each clip it copies a
   prepared state into `out/dev-world`, opens the route at 1920x1080, performs real clicks, typing
   and scrolling, and records video; `ffmpeg` turns that into JPEG frames. `--stills` takes the five
   store screenshots from the same states without any compositing (plus three extras that are not
   shipped).
3. **Compositor** — `film/film.html` is a deterministic page: every frame is a pure function of
   time (`window.renderFrame(t)`), so any frame can be rendered alone and the render can be split
   into chunks. `scripts/film/render.mjs` drives it in headless Chromium and saves each frame.
   `film/itch-cover.html` is the cover art page.
4. **Score** — `scripts/film/score.py` composes the music as MIDI (theme, cues per scene, hits at
   cut points), renders it with `tinysoundfont` and the free GeneralUser GS SoundFont, then adds
   numpy sound design (risers, whooshes, sub booms, impacts, shimmer, UI ticks on the real actions),
   convolution reverb, glue and a soft limiter. Output is 48 kHz stereo WAV at about −19.2 LUFS
   integrated, peak −1.0 dBFS. The mux step adds 3 dB with a limiter; the shipped film measures
   −16.7 LUFS integrated, −0.7 dBFS true peak (EBU R128 via ffmpeg).
5. **Mux** — `ffmpeg` combines frames and WAV into H.264 + AAC with `+faststart`, metadata stripped
   down to title/artist/comment, no tool names.

## Re-running and re-shooting

The capture, state and compositor scripts are meant to be re-run. Both PR #5 and PR #6 will change
before release, so expect to re-shoot some or all clips after they merge.

**What the scripts assume (done once on the shoot machine):**

- A worktree of the ref to shoot, with `npm ci` done, and `me-simctl` built (`cargo build
  --bin me-simctl`, copied to `target/debug/me-simctl`).
- This `promo/` folder copied into that worktree so the film and cover pages can reach
  `promo/assets` and the Vite bridge can serve state files.
- Node 20+, Playwright with Chromium, `ffmpeg`, Python 3 with `numpy` and `tinysoundfont`
  (`pip install --user --break-system-packages tinysoundfont numpy`).
- `GeneralUser-GS.sf2` (free, by S. Christian Collins) downloaded separately; it is not committed
  (32 MB). Pass its path to `score.py`.

**On a Linux box without root** (the case this was built on): unpack the needed Ubuntu library
`.deb` files with `dpkg-deb -x` into a folder and start Chromium with `LD_LIBRARY_PATH` pointing at
those `usr/lib/x86_64-linux-gnu` folders, `PLAYWRIGHT_BROWSERS_PATH` at the downloaded browser, and
`FONTCONFIG_FILE` at a small fonts config. Playwright's bundled `chromium-headless-shell` was the
browser that worked. `ffmpeg` was a static build. Nothing in `promo/` depends on those paths; they
live in the environment only.

**Steps (path names are examples):**

```sh
# 0. once per shoot machine
#    worktree at the ref, npm ci, cargo build -r me-simctl -> target/debug/me-simctl
#    copy promo/ into the worktree
# 1. build the state helper and prepare states (into $STATES)
RUSTUP_TOOLCHAIN=stable CARGO_TARGET_DIR=/tmp/promo-tools/seed-target \
  cargo build --manifest-path $SHOOT/promo/scripts/world-seed/Cargo.toml
#    usage: world-seed <data-dir> <scenario> [base-tick]
#    scenarios: fresh | city | empire | war | police | boss
#    continue-<name> advances an existing state by draining its tick log:
#      continue-police2, continue-police3   police -> warrant -> squad -> raid
#      continue-boss                        the Boss milestone fires
#      continue-collect, continue-claim     waiting income / a pending claim
#    The film used base tick 29967761 so the in-game dates stay consistent.
#    capture.mjs expects these folder names in $STATES:
#      empty fresh city collect claim empire war police_squad police_raid boss lategame
# 2. serve the game (from the worktree, stays running)
npx vite --port 1420 --host 127.0.0.1
# 3. capture clips and stills
PROMO_GAME_URL=http://127.0.0.1:1420 PROMO_SHOOT_ROOT=$SHOOT PROMO_STATES=$STATES \
PROMO_CAPTURE=/tmp/promo-tools/capture PROMO_FFMPEG=ffmpeg PROMO_EXTRACT_FPS=15 \
  node promo/scripts/capture/capture.mjs              # all clips
  node promo/scripts/capture/capture.mjs --stills     # the eight stills
# 4. render frames (three parallel chunks are fine)
PROMO_FILM_HTML=$SHOOT/promo/film/film.html PROMO_CLIPS=/tmp/promo-tools/capture/clips \
PROMO_FRAMES=/tmp/promo-tools/film/frames \
  node promo/scripts/film/render.mjs --from 0 --to 960      # ... 960-1920, 1920-2880
# 5. score
python3 promo/scripts/film/score.py /path/GeneralUser-GS.sf2 /tmp/promo-tools/film/score.wav
# 6. mux
ffmpeg -y -framerate 30 -start_number 0 -i /tmp/promo-tools/film/frames/f%05d.jpg \
  -i /tmp/promo-tools/film/score.wav \
  -af "volume=3.0dB,alimiter=limit=0.891:level=disabled:attack=5:release=80" \
  -c:v libx264 -preset slow -crf 16 -pix_fmt yuv420p -profile:v high -level 4.2 -r 30 \
  -c:a aac -b:a 256k -ar 48000 -shortest -movflags +faststart \
  -metadata title="Mafia Empire - Official Promo Film" -metadata artist="Mafia Empire" promo/mafia-empire-promo.mp4
# 7. art
PROMO_CLIPS=/tmp/promo-tools/capture/clips node promo/scripts/film/cover.mjs cover \
  $SHOOT/promo/film/itch-cover.html /tmp/promo-tools/cover-2x.png
ffmpeg -y -i /tmp/promo-tools/cover-2x.png -vf scale=630:500:flags=lanczos promo/itch-cover.png
PROMO_CLIPS=/tmp/promo-tools/capture/clips node promo/scripts/film/cover.mjs poster \
  $SHOOT/promo/film/film.html 3.9 promo/poster.png
```

`promo/scripts/capture/capture.mjs` and `promo/scripts/film/cover.mjs` import `playwright`, so run
them from a folder whose `node_modules` has it (the shoot machine used a tools folder and copies,
or run them from the worktree after `npm i -D playwright`).

**When PR #5 / PR #6 change the UI:**

- If a selector breaks (buttons, dialog close labels, tabs), update it in the `CLIPS` table of
  `scripts/capture/capture.mjs`; the script fails loudly per clip and lists what it waited for.
- If the top nav loses the `Marketplace` placeholder in PR #5, no clip selector changes: none of
  the clips click `Marketplace`.
- If a clip gets shorter or longer, adjust its `seconds` in `capture.mjs` and the matching `dur`
  in the `film/film.html` scene definitions; keep the clip in the same order.
- If the whole timeline changes, update `B` in `film.html`, the same `B` in `score.py`, and the
  matching scene text timings; every hit, riser and whoosh in `score.py` is tied to `B`.
- Re-run steps 3–7. The poster time (3.9 s) is inside scene 1 and needs no change.

## Honest notes

- **The world states are prepared, not played from scratch.** Each clip starts from a save built
  by `world-seed` and then performs real in-game actions (typing, clicks, claims, collects). The
  numbers on screen are the engine's own responses to those actions. No frame is mocked or edited
  by hand.
- **Music** is composed in code and rendered with a free GeneralUser GS SoundFont. It is real
  composed music with a theme, cues and hits on the cuts, but it is SoundFont synthesis, not a
  recorded orchestra; a real recording would sound richer.
- **No voiceover**, as requested. Story is carried by type, footage and score.
- **Art in `assets/art`** is the game's own key art (city hero, boss portrait, crest, business
  tiles) taken from the project, used for the title card, end card and itch cover. Gameplay frames
  are untouched captures.
- **The 3D opener** option was not used: the title card is a composited 2D/parallax card from the
  game's art. No 3D scene file is shipped.

## Visual flaws seen in the build (reported, not fixed)

Per the brief, game code and look were not changed. Seen while capturing PR #6:

1. **Territory page, city share wording.** The header pill says `VESPER BAY · 41.7% SHARE` while the
   summary tile says `CITY SHARE 100.0%`. Both are real numbers (districts held vs. share of the
   districts you hold that are fully controlled), but side by side they read like a contradiction.
2. **Rival names truncated.** In the Territory right sidebar the rivals list cuts names to
   "Vesper Do…", "Crimson C…", "Ironworks…". Full names show on the Wars page.
3. **Business staffing wording.** The Corner Bar header reads "4 OF 10 STAFF · Fully staffed" and
   the Staff roles bar reads "4 of 10 staff", next to "Hire Front of House — This role is full".
   It is consistent with the rules (four roles filled, cap ten) but confusing at a glance.
4. **Marketplace tab placeholder.** The PR #6 top nav still lists `Marketplace`, which opens a
   "later phase" placeholder. It is part of the game chrome in wide gameplay shots. PR #5 is
   expected to remove it; re-shoot after merge to drop it from the film.
5. **Crimes outcome district.** The `Wallet Dip` outcome in the film reads "Maple Heights" because
   that is the default district in the selector for that job; it is a real result, not a staged
   label.
6. **Boss card backdrop.** The milestone card appears over an almost black, blurred backdrop with
   no dashboard visible behind it. The compositor uses it as a hero card, which works, but on its
   own the screen is stark.
7. **Rivals can take player districts before 70%.** Design choice, not a bug: a rival can claim a
   district the player holds if it borders them. The film does not show it; noted because it
   surprised us while preparing states.

## Credits

- Music and sound design: composed and generated by `scripts/film/score.py` for this project.
  SoundFont: GeneralUser GS by S. Christian Collins (free for use; not committed).
- Typefaces (SIL Open Font License): Cinzel, Cormorant Garamond, Inter, JetBrains Mono.
- Game, art and footage: Mafia Empire.
