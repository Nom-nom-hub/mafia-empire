# MAFIA EMPIRE

A Windows desktop, peer-to-peer mafia strategy MMORPG. You do not walk a
character. You run a criminal operation through a strategic, mouse-driven
interface: crime, businesses, property, territory, crew, organizations,
warfare, politics, police and a player marketplace.

Owner: Teck.

License: free to play, free to edit, free to share, no commercial use. See [LICENSE](LICENSE).

## Download: Mafia Empire 1.0.0 (first Windows release)

Windows 10/11 x64. The builds are unsigned; on first run, click SmartScreen **More info**, then **Run anyway**.

- Release page: [Mafia Empire v1.0.0](https://github.com/Nom-nom-hub/mafia-empire/releases/tag/v1.0.0)
- Setup: [MafiaEmpire_1.0.0_x64-setup.exe](https://github.com/Nom-nom-hub/mafia-empire/releases/download/v1.0.0/MafiaEmpire_1.0.0_x64-setup.exe)
- MSI: [MafiaEmpire_1.0.0_x64_en-US.msi](https://github.com/Nom-nom-hub/mafia-empire/releases/download/v1.0.0/MafiaEmpire_1.0.0_x64_en-US.msi)
- Checksums: [SHA256SUMS.txt](https://github.com/Nom-nom-hub/mafia-empire/releases/download/v1.0.0/SHA256SUMS.txt)
- Notes: [RELEASE_NOTES.md](RELEASE_NOTES.md), including install steps and where saves live.

Saves live in `%APPDATA%\com.mafiaempire.desktop\worlds\solo.db` on Windows.

## Current status: v1.0.0 (Phases 0-14 done)

Phase 0 delivered the documents, the six-crate workspace, the SQLite storage
proof, the Tauri 2 shell and the React front end (commit `8050077`).

Phase 1 (commits `cfe3c76` and the current one) delivers the pure rules core,
the content schema and the seeded replay, with no UI work:

- `me-core` (pure, no I/O, no clock, no threads, no floats; enforced by the
  source guard test): ranks, characters, crime, seeded RNG, business, property,
  territory, combat, double-entry ledger and the world clock, plus:
  - `cooldowns` (schedule end, ready/expired checks, remaining ticks),
  - `time` day/week/season helpers (`TICKS_PER_WEEK`, `WEEKS_PER_SEASON`,
    `TICKS_PER_SEASON`, boundary checks, ticks until next boundary, bounds),
  - `achievements` (12 lifetime metrics, progress, one-time unlock, claim),
  - `org` (9 permissions shared with content, configurable rank templates,
    members, loyalty, contribution, ledger-backed treasury deposits and
    withdrawals with spend limits, promote/demote, succession, invitations),
  - `war` (casus belli, war declaration cost, battle outcomes, victory checks,
    war end, treaties, ceasefires, breaking them),
  - `politics` (offices, reputation, influence, 7 policies with real effects
    on districts, businesses, crime chance, heat, evidence, arrest chance and
    investigation speed, favours with leak and pause effects, deterministic
    seeded elections),
  - `police` (heat and 5 wanted levels, cases and evidence, investigation that
    needs evidence, surveillance, arrest chance and seeded arrest attempts,
    jail, bail, reputation damage, asset seizure, appeal/buy-back/auction
    recovery path).
- `me-content`: typed, field-checked schemas, validator with field paths,
  brief count targets and a small seed pack; `OrgPermission` now comes from
  `me-core`.
- `me-sim`: `replay` runs a scripted 30-day world (43,200 ticks) on the real
  rules and hashes the final state with BLAKE3. The same seed and script
  always give the same hash. `me-simctl run-script` prints the report as JSON.

Phase 2 storage (`me-store`) is in place:

- Schema v2 (`migrations/world/0002_game.sql`): every table from
  `docs/DATABASE_SCHEMA.md` section 2 (84 tables in total with `world_meta`,
  `saves` and `_migrations`), `STRICT`, foreign keys on, CHECK constraints,
  and the key indexes. Migrates from v1 and keeps existing `world_meta` and
  `saves` rows.
- Repositories: players/characters/attributes/skills/records/achievements;
  businesses/properties/districts/items/vehicles/market listings; organizations,
  ranks, members, diplomacy, wars, treaties; notifications, chat messages,
  world events, snapshots; and a ledger repository that stores every money
  change as a balanced double-entry transaction and updates account balances
  in the same SQL transaction.
- Integrity, backups and restore: `integrity_check` verifies SQLite, schema
  version, foreign keys, ledger conservation/balance cache and every save
  checksum. `backup` uses the SQLite online backup API, verifies the copy and
  rotates to the newest 5. `restore_from_backup` verifies the backup first,
  keeps the previous database as `<file>.restore-backup.db`, replaces the file
  atomically and reopens. A damaged backup fails with `BackupInvalid` and
  leaves the current save untouched.
- Tests prove persistence, v1→v2 migration, ledger consistency and tamper
  detection, backup rotation, restore and damaged-save handling, and that two
  database files stay fully independent.

Phase 3 adds the solo world pipeline and the first real screen:

- Save/load pipeline (`crates/me-app/src/world.rs`): the live state is one
  canonical `WorldSave` (JSON payload of the versioned save `current`, schema
  v2), hashed with BLAKE3 (`hash_canonical`) and mirrored into `world_meta`
  and the `snapshots` table. A round-trip test proves the hash survives save,
  load and a dashboard reload. Load order: main save (`worlds/solo.db`) →
  newest valid backup in `backups/solo/` (damaged backups are skipped and the
  damaged main file is kept as `solo.db.damaged`) → plain player error
  ("We could not open your world. … Nothing was deleted"). A backup restore is
  reported to the screen with a banner naming the backup.
- Solo world and character creation through the engine: name, portrait,
  background, 9 attributes on the 45-point budget, validated in `me-app`.
  The new world starts alive: starter cash from the mint ($75,000 stake, a
  $50,000 Corner Bar bought from it), a crew with the crew's Chop Shop, real
  ledger postings, districts with control shares (25.0% city share), AI
  organizations from the content pack (Vesper Dockers, treasury $150,000, one
  front, Harbor Row), content-pack world events with end ticks, a welcome
  notification and an activity feed built from those facts.
- One-call dashboard DTO (`get_dashboard`): world clock, next tick, weather,
  player, character with stat rows, resources (cash from the ledger, tokens,
  respect, loyalty), progression, organization, businesses, counts, territory,
  events with countdowns, activity, stats and the chat empty state. All labels,
  money formats and countdowns come from Rust; the front end renders only.
- Dashboard screen (`src/app/dashboard/`): top nav with crimson Home tab and
  bell badge, resource bar, profile card with portrait/rank/stat rows, boxed
  quick actions with one crimson primary, gold-framed Empire Progression card,
  city hero, territory band, crew crest panel, business rows with green Active
  pills, right column with Active Events, Your Stats, Recent Activity and the
  Global Chat empty state ("Chat needs a connected world."). Works at
  1280–1920 wide with no horizontal overflow. Quick action buttons that belong
  to later screens answer with an honest notice.
- Browser preview: a dev-only Vite middleware (`/__engine`) runs the real
  `me-simctl ipc` binary against `out/dev-world`; Tauri uses the same engine
  through `dashboard` and `create_world` commands.
- Honest limits: the world clock does not advance yet (no tick pipeline, so
  events and income stay at creation values), the starter business purchase
  bypasses the rank gate by design of the creation package, and the other 40
  screens do not exist yet. The Tauri window could not be built on this Linux
  VM because GTK/glib-2.0 and WebKitGTK are missing; the screen was checked
  in the browser preview only.

Phase 4 adds the tick pipeline and the first two real actions:

- Tick pipeline (`crates/me-app/src/tick.rs`): every load catches the world up
  from its saved tick to the real clock, one 60s tick at a time, with the 8h
  offline cap (480 ticks). Per tick it applies: event end (`ends_tick <= tick`,
  removed with an activity entry), daily business income at each day boundary
  (posted through the ledger from `source:income` into a per-business holding
  account, plus a `business_ledger_daily` row), heat decay, cooldown expiry and
  jail release (activity and notification). The new tick and state hash are
  saved after the catch-up; a rollback guard leaves the save untouched. The
  load info reports advanced ticks, skipped ticks, the cap and a plain label
  ("... stopped at the 8 hour offline cap ..."). Tests prove 3h offline equals
  3h live (same save and hash across a midnight, event end, cooldown and jail
  release) and that the cap stops at 480 and the second call is a no-op.
- Save payload is now version 3 (job counter, cooldown map, job log, crime /
  failure / arrest counters, appended at the end of `WorldSave`); version 2
  saves still load, upgrade in place and keep their verified hash.
- Start a Job (`crates/me-app/src/jobs.rs`, `/crimes`): real crime catalogue
  from the content pack with district choices, risk from the rules engine, real
  payout range (heat-penalised), requirements, rank/cooldown gates; locked jobs
  are shown muted with the reason and no start button. Starting a job resolves
  it through the rules engine (rank, cooldown, seeded attempt roll, reward
  roll, arrest roll, jail term) and shows the outcome: success or arrest, the
  ledger posting, heat, XP, wallet change, jail term and a notification.
- Manage Business (`crates/me-app/src/businesses.rs`, `/businesses`): the
  player's businesses with real daily income, status pill, pending balance
  in the holding account and a Collect button that posts the pending income to
  the wallet (personal) or crew treasury (crew-owned) through the ledger.
  Owned properties are listed the same way (empty in the starter world; the
  income path exists but no seed property pays income). A collect on an empty
  balance returns a plain message and moves nothing.
- Dashboard: the Home tab shows a live tick chip ("Next tick in Ns") and the
  dashboard call refreshes every 5s; the cap banner appears after a capped
  catch-up; Start a Job, Manage Business, the business rows and the Crimes and
  Businesses tabs open the new screens.
- Honest limits: jobs resolve at once (no timed active operations), skills and
  crew helpers are not built (so Dock Shakedown and Wire Transfer Scam are
  locked and only Pickpocket can be started), property income is not reachable
  in the starter world, and the tick pipeline covers solo systems only (no AI
  orgs, police investigation or politics simulation yet). The Tauri shell was
  not compiled on this Linux VM; screens were checked in the browser preview.
  Screenshots (not committed, under `out/`): `dash-1440.png`, `dash-1280.png`,
  `jobs-1440.png`, `jobs-1280.png`, `jobs-outcome-success-1440.png`,
  `businesses-1440.png`, `businesses-1280.png`,
  `businesses-collected-1440.png`, `businesses-capped-1440.png`.

Phase 5 opens the second half of the game loop in a fresh world:

- Crew helpers and skills (`crates/me-app/src/crew.rs`, `/crew`): two helper
  types (Muscle with Intimidation, Lookout with Lockpicking). Hiring costs
  money through the ledger and adds a crew member. A helper's skill rank
  trains over time in the tick pipeline (+1 rank every 360 ticks / 6h of work)
  or at once with pay through the ledger. A helper can be assigned to a job
  that needs crew; assigned helpers count toward `min_crew` and add 1.5% crew
  bonus per skill rank to the job's success chance. Character skills train by
  paying through the ledger (rank cost $250 x rank); each rank adds 2.5% to
  the success chance of jobs that use it (the `me-core::crime` formula).
- Locked jobs say exactly what is missing and how to get it. Dock Shakedown
  opens by training Intimidation rank 1 ($250), hiring a Muscle helper
  ($1,500) and assigning them (rank Associate already held). Wire Transfer
  Scam opens by reaching Runner rank (900 XP from jobs) with $500 upfront.
  Tests prove both paths through real play and the real ledger.
- Properties (`crates/me-app/src/properties.rs`, `/properties`): the market
  lists the content pack properties with price, daily income, districts,
  class and requirements (rank, district type, cash). The seed pack gains one
  income property, Lantern Rentals ($12,000, $180/day, Nightlife/Residential/
  Suburb, Associate). Buying posts the price from the wallet to the city
  account through the ledger, records the property, and it appears on
  Properties, on Manage Business and in the dashboard property count. Daily
  income posts through the tick pipeline into the property holding account
  and collects through the ledger the same way as a business. Locked
  purchases return the same plain reason.
- Save payload is now version 4 (skills, helpers, helper counter, property
  counter, appended at the end); version 2 and 3 saves still load, upgrade
  and keep their verified legacy hash.
- New screens Crew and Properties use the same nav, resource strip, panels
  and crimson/gold tokens. The top nav now has Properties (replacing the
  placeholder My Empire tab) and Crew wired to the new screens. All numbers
  and labels come from the engine.
- Honest limits: only two helper types and two skills exist (the seed pack
  content); helpers do not draw daily wages; skill content bonus is the
  fixed rules-engine 2.5% per rank; the market has three properties, only one
  is open in the starter city; property classes that need Residential or
  Suburb districts cannot be bought until the content pack has such districts;
  helper assignments are one job per helper. The Tauri shell was not compiled
  on this Linux VM; screens were checked in the browser preview only.
  Phase 5 screenshots (not committed, under `out/`): `crew-fresh-1440.png`,
  `crew-fresh-1280.png`, `crew-after-1440.png`, `jobs-open-1440.png`,
  `properties-fresh-1440.png`, `properties-fresh-1280.png`,
  `properties-bought-1440.png`, `properties-bought-1280.png`,
  `businesses-with-property-1440.png`.

Phase 6 opens more of the market and gives crew and businesses a running cost:

- Content pack: two new districts in Vesper Bay, Maple Heights (Residential,
  36,000 people, opportunity 6,200 bps) and Cedar Grove (Suburb, 28,000
  people, opportunity 6,800 bps). Walk-up Apartment is now reachable, and
  Residential and Suburb join the district types for Lantern Rentals. New
  properties: Maple Heights Duplex (House, $18,000, $90/day, Residential /
  Suburb) and Old Town Lock-up (Safehouse, $9,000, no income, storage 24,
  garage 1, bunks 2, police 1,600, Docks / Industrial). New business: Sunset
  Laundromat ($8,000, Services, base 30,000 cents/day, upkeep 5,000, wage 500
  per staff, needs 2 staff, max 6, Nightlife / Downtown / Residential), so
  buying, staffing and upgrading can be tried in a fresh world. The fresh
  property market has five listings; four are open (Waterfront Safehouse still
  needs Runner). The territory summary now covers all four districts, two of
  which start unclaimed.
- Business ownership (`crates/me-app/src/businesses.rs`, `/businesses`): the
  screen now lists owned businesses with real staff counts, staff pills, tier,
  status detail, payroll and blocked reasons, plus a Business Market below the
  properties. Buying a business posts the price from the wallet (or crew
  treasury for a crew business) to the city account; the business opens with
  0 staff. Hiring staff posts a one-time signing fee of 5 x daily wage from the
  wallet or crew treasury to the sink account and adds one staff member up to
  the required staff count. Upgrading posts purchase price x next tier x 25%
  to the sink and raises the output tier (x1.00, x1.25, x1.55, x1.90, x2.30).
  Daily income still comes from the same tick pipeline: an understaffed
  business posts its scaled net income; a business with 0 staff or net at or
  below zero posts nothing. All effects show on the Businesses screen through
  the real screen refresh, with the ledger entry named in the notice.
- Helper wages (`crates/me-app/src/crew.rs`, `crates/me-app/src/tick.rs`,
  `/crew`): every helper takes a daily wage at each day boundary (00:00 UTC)
  through the ledger from the wallet to the sink account (Muscle $60/day,
  Lookout $45/day). If the wallet cannot cover the full wage, the helper is
  paid what is left and leaves the crew and organization. Dismiss helper
  (two-step confirm on the Crew screen) removes the helper and stops the wage;
  no ledger entry is posted. Crew overview shows daily wages, the helper card
  shows the wage line, and the recruit cards show the daily wage.
- Shared wording (`crates/me-app/src/wording.rs`): rank requirements, cost
  shortfalls and cost requirements now come from one module. Jobs, properties,
  businesses and crew all use the same words for a missing rank ("Rank: needs
  Runner — earn XP from jobs on the Start a Job screen (you are Associate)")
  and a missing cost ("Price: $12,000.00 — you have $5,950.00. Collect income
  or do jobs first").
- Save payload is now version 5 (business staff map and business counter,
  appended after the property counter). Version 2, 3 and 4 saves still load,
  upgrade and keep their verified legacy hash; a test covers all four legacy
  shapes, verifies the legacy hash before upgrade, rejects a wrong hash, and
  recomputes staffed net income on load.
- Honest limits: the seed pack still has three businesses and four districts;
  staffing is capped at the required staff count (max staff is shown but not
  used beyond it); staff are a single pooled count per business; there is no
  business sell or close yet; property sell and lease are still open; wages are
  charged once per helper per day and per-helper assignments stay one job each.
  The Tauri shell was not compiled on this Linux VM; screens were checked in
  the browser preview only.
  Phase 6 screenshots (not committed, under `out/`): `businesses-1440.png`,
  `businesses-1280.png`, `businesses-1440-market.png`,
  `businesses-1280-market.png`, `businesses-1440-after.png`,
  `properties-1440.png`, `properties-1280.png`,
  `properties-1440-owned.png`, `crew-1440-empty.png`,
  `crew-1440-hired.png`, `crew-1440-confirm.png`, `crew-1280.png`.

Phase 7 finishes the business and property loop with named staff roles, selling, closing and leases:

- Business roles (`crates/me-content/src/kinds.rs`, `crates/me-app/src/businesses.rs`,
  `crates/me-app/src/tick.rs`): staff are named roles instead of one pooled
  count. Each `BusinessRoleDef` has an id, name, description, daily wage, effect
  (Revenue or Upkeep, 1 to 2,500 bps per hire), and its own `max_staff` cap.
  The validator requires at least one role, unique role ids, valid ranges and
  role caps that add up to at least the business `max_staff`. Seed roles:
  Corner Bar Front of House ($18/day, +5% revenue, max 4), Muscle ($22/day, -6%
  upkeep, max 5), Driver ($20/day, +3% revenue, max 2); Chop Shop Driver
  ($30/day, +4% revenue, max 4), Muscle ($32/day, -8% upkeep, max 2); Sunset
  Laundromat Front of House ($5/day, +5% revenue, max 4), Driver ($6/day, -8%
  upkeep, max 2). Hiring posts a signing fee of 5 x daily wage from the wallet
  or crew treasury to the sink. `max_staff` caps all hiring before role caps;
  Corner Bar opens with 4 Front of House, so five Muscle plus one Driver reach
  10 of 10 and the second Driver is refused with "Corner Bar is at max staff
  (10 of 10)." even though the Driver role is 1 of 2.
- Income and payroll: at each day boundary the tick pipeline posts gross minus
  upkeep to the business holding account first, then takes role payroll from
  the wallet (personal) or crew treasury (crew) to the sink, before helper
  wages. Revenue roles raise gross; Upkeep roles cut upkeep, capped at 70%.
  The stored net is posted income minus wages. If the payer cannot cover a
  wage, the member is paid what is left and leaves the business; the role map
  and staff count update and an activity entry records it. Example: Corner Bar
  with 4 Front of House and 1 Muscle posts $898.80, pays $94.00 payroll and
  nets $804.80/day; with $0.50 in the wallet at midnight it pays $0.50, all
  five role members leave, and the bar shows 0 of 10 staff with no income.
- Business sell and close (`/businesses`): selling pays a fair value of 75% of
  the purchase price times the tier multiplier from the city account through
  the ledger to the owner, and first sweeps waiting income from the holding
  account to the owner (Corner Bar Tier 0: $37,500.00; Chop Shop: $22,500.00).
  Closing removes the business, sweeps waiting income to the owner first, and
  pays no sale value. Both use a two-step confirm that states the amount and
  whether there is a payout. The screen shows role rows with wage, cap, effect,
  signing fee and blocked reason, plus fair value and Sell/Close.
- Property sell and lease (`crates/me-app/src/properties.rs`, `/properties`):
  selling pays 75% of the purchase price from the city account through the
  ledger and sweeps waiting income first (Old Town Lock-up: $6,750.00). A
  lease runs 7 days; at each day boundary the tick pipeline posts rent to the
  property holding account instead of normal income, where rent is the larger
  of daily income or 1% of the purchase price (Old Town Lock-up: $90.00/day).
  Expired leases end at the day boundary. End lease stops rent early. Selling
  is refused while leased ("This property is leased. End the lease before you
  sell it."). Owned property cards show the lease, rent, waiting income,
  lease/sell controls and a confirm for sale.
- Shared wording (`crates/me-app/src/wording.rs`): new blocked actions use the
  same module as Phase 6. Role cap, role full, role slots, property leased for
  sale, property already leased and cost shortfall messages all come from
  `wording.rs`.
- Deterministic test clock: `me_app::set_engine_clock_ms` pins the engine clock,
  and `tests/crew_and_properties.rs` uses one fixed midday tick (day 20,000,
  tick 360) instead of the real clock. The previously flaky test
  `train_skill_hire_helper_and_assign_open_dock_shakedown` passed 25 runs in a
  loop. The job cooldown test now uses a fixed future tick too, so its RNG
  outcome is the same on Linux and Windows.
- Save payload is now version 6: role staff map, business hire counter and
  property leases are appended after the business counter. Version 2 to 5
  saves still load, upgrade and keep their verified legacy hash; the test
  covers all four legacy markers, checks the legacy hash, rejects a wrong hash
  and rebuilds role maps and net income on load.
- Honest limits: the seed pack still has three businesses and four districts;
  role effects are flat bps per hire and staff beyond the required count add
  only role effects and wages; leases are always 7 days with no negotiation;
  sale value is a fixed 75% of purchase (times tier), not a player market.
  The Tauri shell was not compiled on this Linux VM; screens were checked in
  the browser preview only.
  Phase 7 screenshots (not committed, under `out/`): `p7-businesses-1440.png`,
  `p7-businesses-sell-1440.png`, `p7-businesses-payroll-1440.png`,
  `p7-businesses-unpaid-left-1440.png`, `p7-businesses-unpaid-left-1280.png`,
  `p7-businesses-sell-confirm-1440.png`, `p7-business-close-confirm-1440.png`,
  `p7-properties-leased-1440.png`, `p7-properties-leased-1280.png`,
  `p7-properties-sell-confirm-1440.png`, `p7-crew-1440.png`,
  `p7-crew-1280.png`.

Phase 8 makes the content pack its own phase: the full catalogue is authored as data and validated.

- Business catalogue (`crates/me-content/src/catalogue.rs`, `kinds.rs`, `validate.rs`):
  32 businesses, 4 in each of 8 industries: Hospitality, Nightlife, Gambling,
  Logistics, Construction, Retail, Protection and Contraband. Each business has
  a name, industry, home district, purchase price, daily base income, unlock
  rank, 3 to 4 named roles with own wage, effect and cap, and exactly 3 upgrade
  tiers. Tier costs are 25%, 50% and 75% of the purchase price; revenue is
  multiplied by 1.25, 1.55 and 1.90 (`tier_bps` 12500, 15500, 19000, data-driven
  in `me-core`; max tier 3). Prices run from $8,000 (Sunset Laundromat,
  Associate) to $2,600,000 (Golden Mile Casino, Boss); roles and ranks cover
  Associate through Don. Starter ids Corner Bar and Chop Shop keep their stats.
- Districts: 12 districts covering all 12 `DistrictType` variants (Residential,
  Suburb, Old Town, Nightlife, Docks, Financial, Industrial, Downtown, Campus,
  Airport, Parklands, Undercity). Each has a flavour line, claim cost, city
  share (shares sum to 100.00%), base output, opportunity, symmetric borders and
  a controller. Claiming is not implemented in this phase; the district view
  shows the cost and share from data.
- Property market: 12 listings across all 9 `PropertyClass` values, including
  2 safehouses (Old Town Lock-up $9,000, Waterfront Safehouse $40,000 Runner)
  and 8 income properties. The cheapest listing is Old Town Lock-up at $9,000,
  affordable from the fresh $25,000 wallet after a few jobs; 5 of 12 listings
  are open to a fresh Associate.
- Content lint (`me_content::catalogue::catalogue_lint`, `tests/catalogue.rs`):
  fails the build on duplicate ids, missing role ids, bad role caps, wrong
  tier count or non-climbing tier cost/bps, districts that reference unknown
  types, borders or shares that do not sum to 100%, a missing district type,
  prices or income outside the industry band, businesses with no buyable
  district, or missing safehouse/income listings. Mutation tests break one
  entry at a time and assert each issue is reported.
- Reachability and progression (`tests/progression.rs`, `tests/catalogue.rs`):
  a fresh world plays the public engine loop without cheating: 2 pickpocket
  jobs per day, buy Harbor Watch ($18,000), staff 3 guards, collect income,
  buy Sunset Laundromat ($8,000), reach Runner rank through real XP, advance
  days, collect, and buy the mid-tier Backroom Card Room ($70,000, Runner
  unlock). The run passes in about 36 seconds and ends with a balanced ledger.
  The lint/reachability test also proves every business, role, upgrade tier
  and district is reachable at some rank and that all industries, ranks and
  district types are represented.
- Balance report (`tests/content_balance.rs`, run with `-- --nocapture`):
  starting cash $25,000.00; fresh market 4 of 32 businesses open (Sunset
  Laundromat $8,000 / $210.60 net per day at full staff / 38-day payback,
  Harbor Watch $18,000 / $430.00 / 42 days, Maple Corner Store $22,000 /
  $358.75 / 62 days, Dockside Cartage $25,000 / $313.62 / 80 days). Best
  full-staff net per day by rank: Associate Neon Arcade $758.40; Runner Chop
  Shop $1,900.00; Enforcer Harbor Smuggler's Den $3,620.00; Collector
  Ironworks Hauling $7,876.00; Capo Undercity Chem Lab $14,585.00; Lieutenant
  Vesper Riverboat $19,100.00; Underboss and Consigliere Golden Mile
  Developments $30,300.00; Boss Golden Casino $41,640.00; Don Vesper Arms
  Network $41,690.00. All 32 businesses pay back in 16 to 92 days at full
  staff; mid-tier Runner to Collector listings mostly take 44 to 92 days
  (fastest Backroom Card Room 44 days, slowest Harbor Freight Line 92 days,
  with Chop Shop an intentional 16-day early contraband outlier). The first
  pass showed three 100+ day paybacks (Cedar Grove Tea Room, Grand Vesper
  Hotel, Golden Mile Gallery), so content changed (Tea Room price $44,000 to
  $36,000, Hotel revenue $18,000 to $22,000, Gallery price $700,000 to
  $540,000) and all three now land at 80 to 83 days.
- Front end: Manage Business keeps its design and groups the market by
  industry in canonical order with filter chips (`All`, then each industry
  with counts) and a visible listing count; the market is 32 listings and
  scrolls in the existing panel. New Districts page at `/territory` (nav tab
  Territory, Dashboard "View Territory" and "View Map" links) shows the city
  summary and one card per district with type, flavour, controller and
  control share, claim cost, city share, base output, opportunity and borders.
  Existing pages and test fixtures were updated for the new `DistrictView`
  fields.
- Honest limits: district claiming is not implemented, so claim cost and city
  share are display-only data; role and upgrade balance is tuned against the
  current flat role bps and tier bps, not a long-player economy; the 12
  districts cover one city, not the 52-district target; the catalogue has 32
  businesses and 12 properties, while the full pack targets 110 crimes, 54
  properties, 110 items, 44 vehicles, 24 skills, 56 achievements and 120
  events. `me-simctl prove` still reports its own fixture content version
  0.0.1. Tauri was not compiled on this Linux VM; screens were checked in the
  browser preview only.
  Phase 8 screenshots (not committed, under `out/`): `p8-businesses-1440-top.png`,
  `p8-businesses-1440-bottom.png`, `p8-businesses-1440-retail.png`,
  `p8-businesses-1280-top.png`, `p8-businesses-1280-market.png`,
  `p8-businesses-1280-bottom.png`, `p8-properties-1440-top.png`,
  `p8-properties-1440-bottom.png`, `p8-properties-1280-top.png`,
  `p8-territory-1440-top.png`, `p8-territory-1440-bottom.png`,
  `p8-territory-1280-top.png`, `p8-territory-1280-bottom.png`.

Phase 9 adds the territory claim loop, adjacency effects and the City Map with district detail (dev milestone, no release step; Wars and Marketplace are untouched):

- Claim in the engine (`crates/me-app/src/territory.rs`, `claim_district`, IPC
  command `claim-district`, bridge `claim_district`): the claim pays the
  district claim cost from the player wallet to `city:vesper_bay` through the
  ledger (`district-claim-{tick}-{district_id}`, kind `district_claim`, memo
  `District claim: {name}`), sets the controller to the player org at 10,000
  bps control (100%), recomputes the city control share and per-district
  share, writes the `districts` row, logs a territory entry in the activity
  tick log, adds a notification, recalculates stored business net income for
  the new adjacency bonus and appends a control-history entry. Guard order and
  refusal reasons: unknown district (`Unknown district: {id}.`), district
  already held by the player (`Your crew already controls {name}.`), second
  claim on the same tick (`You can only claim one district per tick. Wait for
  the next tick.`), then cash (`{name} can not be claimed yet. Claim cost: $X
  — you have $Y. Collect income or do jobs first`). The result carries the
  refusal as a clear message and changes nothing.
- Save payload version 7: two appended fields, `district_history` (serde
  default, camelCase; district id, tick, from/to controller names and cost in
  cents) and `last_claim_tick`. The v2 to v6 migration strips the trailing
  `districtHistory` marker (v6; older markers unchanged) so existing saves
  stay loadable and upgraded worlds hash-equal fresh worlds. The round-trip,
  v6 upgrade and scripted claim tests live in `crates/me-app/tests/territory_claim.rs`
  and the updated migration test in `tests/business_and_upkeep.rs`.
- Adjacency effects: the numbers live in `crates/me-content/src/catalogue.rs`:
  `ADJACENCY_OPPORTUNITY_BONUS_BPS = 250` (+2.5% business opportunity per
  bordering district the player org controls at 5000 bps or more) and
  `ADJACENCY_OPPORTUNITY_BONUS_CAP_BPS = 1_000` (+10% cap). Effective
  opportunity is content base plus bonus and drives business net income and
  the district detail. The detail states the effect in plain words, for
  example `Your crew controls 1 bordering district (Lantern Quarter): +2.5%
  business opportunity.` or `Your crew controls no bordering district. No
  adjacency bonus.` In a fresh world Harbor Row has +2.5% from bordering
  Lantern Quarter (Chop Shop income includes it) and Lantern Quarter has no
  bonus; claiming The Undercity gives Lantern Quarter +2.5% (Corner Bar net
  80,880 to 84,480 cents/day) and raises Harbor Row and Old Town Row to +5%.
- City Map at `/territory` (nav tab Territory): near-black ground with crimson
  accents and gold highlights, dense briefing sidebar (`How Territory Works`,
  `Legend`, `Your Districts`, `Recent Territory Actions`), a header with the
  district counts and city share, and 12 district tiles with type, controller
  pill, description, controller name, control share bar, claim cost, city
  share, effective opportunity, adjacency badge, borders and links. Claimable
  tiles show a gold `Claim · $cost` button; blocked tiles show a disabled
  Claim button with the engine reason. The confirm dialog (`role="dialog"`,
  `aria-modal`) states the exact cost, who holds the district now, the ledger
  transfer to the city account, the one-claim-per-tick rule, the adjacency
  rule and the history note before the player confirms. The page updates from
  the claim result, shows the notice and surfaces engine refusals in the
  dialog. Loading, error and retry states are included.
- District detail at `/territory/:districtId` (opened by `District details →`
  on a tile or from `Your Districts`): overview with controller, control bar,
  control share, claim cost, city share, base output, base opportunity and
  effective opportunity; `Adjacency Effect` panel with base, bonus and total
  plus controlled borders; the district's allowed businesses (industry, min
  rank, price, `Owned here`) and properties (class, price, daily income,
  `Owned here`); `Control History` newest first with from → to, cost, tick and
  time; `District Brief`, `Claim Rules` and `Legend` sidebar; claim button,
  confirm dialog and live refresh after a claim; error and retry states.
- Tests: 5 new Rust tests cover claim success, ledger payment, tick log,
  history and save round-trip; each refusal (unknown, already owned, same
  tick, cash) with advance-one-tick unlock; adjacency maths, data constants and
  labels; district detail; and a scripted sequence (fund, claim The Undercity,
  +1 tick Emerald Park, +1 tick Maple Heights) under a fixed clock with pinned
  hash `06fdbfc6d0b1bf0de19bfd5b325743053d26ef6c4212fc75812e4c04a693af83`.
  `me-simctl run-script --seed 7` keeps hash `d4ab7a23...c88f2` (no claims).
  The pre-existing real-clock loop in `tick_and_actions.rs` was flaky when a
  failed pickpocket roll jailed the character before the loop saw both
  outcomes; the loop now clears jail each pinned tick while keeping all
  outcome assertions. Front-end tests: 55 across 10 files, including City Map
  tile/legend/claim/refusal/error and District detail render/claim/error.
- Look check (Linux VM + browser preview, dark only): a fresh dev world was
  loaded (v6 save auto-upgraded to payload version 7), the City Map was viewed
  at 1440x900 and 1280x800, and The Undercity was claimed through the real UI
  at $18,000.00. Before the claim: wallet $25,000.00, 1 of 12 districts,
  4.2% share. After: wallet $7,000.00, 2 of 12 districts, 12.5% share,
  The Undercity at 100% with +2.5% adjacency, Harbor Row and Old Town Row at
  +5%, recent territory action and toast shown, and the claim persisted after
  a page reload. District detail was opened from the tile, viewed at both
  sizes (top and bottom), and showed the adjacency panel, businesses,
  properties and `Unclaimed → Vito Moretti Family`, `Claim paid $18,000.00`;
  after reload the same history entry was present. No horizontal overflow and
  no browser console messages at either size. Payload version 7 was confirmed
  in the saved world (`out/dev-world/worlds/solo.db`).
- Honest limits: this is a dev milestone with no release step. Claims are a
  player action only; rivals do not claim districts yet. Adjacency applies to
  districts bordered by player-controlled districts; trade and other
  long-term adjacency effects wait for later phases. History stores claims
  only. The map is a responsive tile grid, not map polygons, and covers the
  one city (12 districts) in the content pack. Tauri was not compiled on this
  Linux VM; screens were checked in the browser preview only.
  Phase 9 screenshots (not committed, under `out/`): `phase9-map-1440.png`,
  `phase9-map-1280.png`, `phase9-claim-dialog-1440.png`,
  `phase9-map-claimed-top-1440.png`, `phase9-detail-1440.png`,
  `phase9-detail-1280.png`, `phase9-detail-bottom-1440.png`,
  `phase9-detail-bottom-1280.png`.

Phase 10 turns the map into a contest with rival organizations that claim and hold territory (dev milestone, no release step; Marketplace is untouched):

- Rival model (`crates/me-core/src/rivals.rs`, `crates/me-content/src/fixture.rs`): five authored rival crews with a name, crest colour, temperament (`aggressive`, `cautious`, `commercial`, `territorial`), starting cash pool, preferred district type and preferred industries: Vesper Dockers (cautious, `#b22234`, Docks, $180,000), Crimson Court (aggressive, `#d2a548`, Old Town, $200,000), Ironworks Combine (commercial, `#c26a3a`, Industrial, $220,000), Civic Charter Group (territorial, `#4a78b8`, Financial, $240,000) and Greenbelt Ring (cautious, `#3f8f5f`, Parklands, $160,000). Each starts with one matching district at 65% control and one preferred-industry business; the player keeps Lantern Quarter and six districts start unclaimed. `me-content` validates crest colours.
- Daily rival decision (`crates/me-app/src/rivals.rs`, called at the day boundary from `tick.rs`): at most one rival claim per in-game day. Rivals score targets from preferred district type, districts bordering their own holdings, temperament and seeded jitter (`RngDomain::Rival = 7`, keyed by world seed, tick, rival and district). Aggressive and territorial crews check each day; cautious and commercial crews check every other day, and a pressed rival checks every day. The chosen rival pays the same claim cost from `org:{rival}` to `city:vesper_bay` through the ledger (`rival-claim-{tick}-{district_id}`, kind `district_claim`), takes control at 10,000 bps, updates the map, shares and holdings, and writes a tick-log activity entry (`Rival district claimed`) plus a notification (`Rival claim: {name}`). No rival may take the player's last district; if every rival is short of cash, nothing moves.
- Save payload version 8: appended trailing fields `rival_states` (crest, preferred type, owned district ids, recent player claim ticks, pressed-until tick and stance) and `last_rival_claim_tick`, both serde default. A v7 save strips the trailing `rivalStates` marker; older markers stay unchanged, and `upgrade_rivals` rebuilds missing rival state from existing AI organizations, districts and templates so old saves hash-equal fresh worlds. Schema migration `0003_rival_temperament.sql` maps old `greedy` to `commercial` and `political` to `territorial` and enforces the four temperaments (schema version 3).
- Stances and player response: each rival has a short stance from recent player claims (neutral, wary after one recent claim against or bordering its holdings, hostile after two or after being pressed). Claiming a rival district records the grievance and updates holdings. The `Wars` screen at `/wars` (nav tab Wars) lists all rivals with crest colour, temperament, preferred district type, holdings, treasury and stance. One action, `Press rival`, makes that rival hostile and raises it to a daily claim rate for 3 days; the confirm dialog states the risk in plain words: for 3 days the rival claims every day if it can afford to, targets the player's districts first, still can never take the player's last district, and pressing costs no cash and takes no district by itself. Pressing an already-pressed or unknown rival is refused with a plain message; no cash moves and the state is unchanged.
- Screens: City Map tiles show the controlling rival's crest colour, temperament, stance and pressed state in addition to controller and share, and the sidebar gains a compact `Rivals` panel with an `Open Wars` link. District detail shows the controlling rival and stance in the overview and `District Brief` and adds the same `Rivals` panel with the current holder highlighted. Loading, error, retry, claim and press dialog states are included.
- Tests: 8 new Rust tests in `crates/me-app/tests/rival_territory.rs` cover the five-rival content roster, rival claim success with ledger city payment, map/share/history/tick-log/notification updates, refusals (broke rivals, last-district rule, one-claim-per-day cap), determinism across a same-seed copy for a four-day run with two rivals claiming, save round-trip at payload version 8, press hostility/cadence/refusals/expiry, and stances plus district detail holder. Existing tests were updated for the new starting map, payload version 8, schema version 3 and the new scripted claim hash `b408d736a2c52274250f95dcd83151e31c672dac5017942a756d9c2d44fbd34b`. `me-simctl run-script --seed 7` keeps hash `d4ab7a23...c88f2` (stable across two runs). Front-end tests: 59 across 11 files, including a new `WarsPage` suite and rival coverage in City Map and District detail. One pre-existing cooldown test now pins the world seed so an arrest roll cannot make the cooldown check flaky.
- Look check (Linux VM + browser preview, dark only): a fresh dev world was advanced 4 simulated days, then The Undercity was claimed and Vesper Dockers was pressed through the engine; the City Map, Harbor Row district detail, Wars page and press confirm dialog were viewed at 1440x900 and 1280x800. After the browser load caught up, the map showed 1 player district, 7 rival-held and 4 unclaimed, with Vesper Dockers pressed/hostile, Crimson Court wary and the other three neutral; the Rivals panel and tile crest/stance labels rendered, the Harbor Row detail showed its controlling rival, stance and Rivals panel, and the press dialog stated all four risk points. No horizontal overflow and no browser console messages at either size. Payload version 8 was confirmed in the saved world (`out/dev-world/worlds/solo.db`).
- Honest limits: rivals only claim districts; they do not start battles, negotiate, ally or trade, and a rival whose treasury reaches $0 stops claiming until it has income (there is no rival income source yet, so richer crews spend down over time). `Press rival` only raises hostility and claim rate; it does not itself take a district. The map is still a responsive tile grid, not map polygons, and covers one city. Tauri was not compiled on this Linux VM; screens were checked in the browser preview only.
  Phase 10 screenshots (not committed, under `out/`): `phase10-map-1440.png`, `phase10-map-1280.png`, `phase10-map-1280-lower.png`, `phase10-detail-1440.png`, `phase10-detail-1440-rivals.png`, `phase10-detail-1280.png`, `phase10-detail-1280-rivals.png`, `phase10-wars-1440.png`, `phase10-wars-1280.png`, `phase10-wars-1280-lower.png`, `phase10-wars-press-dialog-1440.png`.

Phase 11 gives rivals an economy and teeth, and gives the player guard posts to answer them (dev milestone, no release step; Marketplace is untouched):

- Rival economy (`crates/me-app/src/rivals.rs`, `world.rs`, `tick.rs`): each rival starts with one seeded AI-owned business in `save.businesses` (`biz-ai-1` to `biz-ai-5`) and staff map, so old version 8 saves get the missing businesses on load before payroll is upgraded. At every day boundary `post_rival_income` posts each rival business gross income from the `INCOME_SOURCE` account to `org:{rival}` (kind `business_income`), then charges its role payroll from that pool to the `SINK_ACCOUNT` (kind `business_payroll`) and records `business_ledger_daily`; the rival pool therefore grows by the same net figure shown as the business net. Rivals also upgrade a business when they have spare cash. The daily rival step (still one seeded claim per day) chooses between claiming and upgrading: a pressed rival forces a claim when it can afford one and otherwise upgrades; an unpressed rival upgrades when the upgrade score beats the claim score, and upgrades run before the claim. Rival starting cash in `crates/me-content/src/fixture.rs` was tuned down to Dockers $75,000, Crimson Court $65,000, Ironworks Combine $90,000, Civic Charter Group $80,000 and Greenbelt Ring $60,000 so rivals build slowly instead of buying the map on day one.
- Raids: only a rival in the `hostile` stance may raid, at most one raid per day across all rivals, and never the player's last district. The deterministic raid plan uses the world seed and picks the rival and player district with the highest attack minus defence (pressed rivals get +20 pressure) in roster order on ties. Attack inputs: temperament aggression (`aggressive` 85, `cautious` 30, `commercial` 55, `territorial` 35), the rival's business count x10, its upgrade tiers x5 and a seeded 0–19 roll. Defence inputs: crew muscle in the home district only (5 + strength/2 + intimidation x3 + helper x4 + member x2; fresh Lantern Quarter crew = 10), the player's businesses x9, upgrade tiers x6, guard posts x25 and a seeded 0–9 roll. Outcomes use the pure `me_core::rivals::raid_outcome(attack, defence, 12, 12)`: `Repelled` when defence >= attack + 12, `Held` (held with damage) when defence + 12 >= attack, otherwise `Lost`. Held reduces control by 1,000 bps down to a floor of 5,000 and writes activity plus a notification; Repelled writes activity; Lost clears the district's guard posts, transfers control to the rival, updates city and district shares, holdings and business nets, appends history at $0 cost (shown as `Taken by raid`), writes a tick-log activity entry and a notification, and records the reason in the Wars screen (`Last raid: ...`). Every outcome sets the daily raid tick, so two hostile rivals still produce only one raid per day.
- Guards: `guard_district` (IPC command `guard_district`, CLI `me-simctl ipc guard-district --request '{"districtId":"..."}'`, Tauri command `guard_district`) stations one guard in a player-controlled district up to 3 per district, costs nothing up front and adds +25 raid defence per guard. Each guard costs $90.00/day (9,000 cents) per guard, paid from the player wallet at the day boundary; when the wallet is short the unpaid guard leaves with a `Guard post left` activity entry, and the read model reports the wage, cap, defence score, defence breakdown, risk label and plain risk detail. The City Map tile shows `Guards n/3`, risk and defence with a `Guard · $90.00/day` action (or `Guards full`); District detail adds a `Guards & Raid Defence` panel with the same numbers and a `Station guard · $90.00/day` action on player districts, and read-only guidance on rival districts.
- Wars and Rivals screens: the Rivals panel and Wars page show each rival's cash (`Cash $X`), business summary with tier, holdings, stance and last raid with outcome, district and time. The Wars page adds `Your Exposure`, ranking the player's districts by risk score (strongest rival attack minus district defence) with guard count, defence, risk label and top threat, plus `Press rival` kept as the only rival action. No fake buttons.
- Save payload version 9: three appended trailing fields `guard_posts` (district id to guard count), `raid_history` (rival id, district id, tick, outcome, attack, defence and reason) and `last_rival_raid_tick`, all serde default. A version 8 save strips the trailing `guardPosts` marker before parsing; older markers stay unchanged. `parse_saved_world` calls `upgrade_rivals` before staff/net upgrade so an upgraded version 8 save has the missing AI businesses and staff before payroll runs.
- Balance and honesty: the 60-day passive test starts from seed 7 with the player holding five districts, never acts, and pins the report and hash. Result: player districts 5 → 3 (2 losses to rival claims, 0 raid losses, 0 raids, 14 rival claims); final holders are Vito Moretti Family 3, Ironworks Combine 3 (Ironworks, University Heights, The Undercity), Vesper Dockers 2 (Harbor Row, Old Town Row), Greenbelt Ring 2 (Maple Heights, Emerald Park), Civic Charter Group 1 (Golden Mile), Crimson Court 0 and 1 unclaimed. Rival growth: Ironworks cash $55,000 → $4,796.04 and Tier 0 → Tier 2 net $707.50 → $1,245.13/day; Dockers $50,000 → $15,317.54 and Tier 0 → Tier 2 net $349.27 → $631.45/day with 2 districts; Civic $72,000 → $15,179.66 and business Tier 0 → Tier 3 net $205.65 → $444.74/day; Greenbelt $32,000 → $2,237.24 and 2 districts; Crimson $5,000 → $3,185.00 and 0 districts. A sleeping player keeps 3 districts and is never wiped out. Raids are 0 in this run because all rivals start neutral and a passive player never presses or claims against them, so no rival becomes hostile; raids start once the player presses a rival or takes two recent districts from/bordering it.
- Tests: 7 new Rust tests in `crates/me-app/tests/rival_economy.rs` cover rival income through the ledger into the pool (net equals business net), claim-vs-upgrade choice, hostile raid takeover with reason/tick log/notification/map/share/history and last-district refusal, guard cap/wage/defence and unpaid guards leaving, guarded districts being hard but not impossible plus one raid per day with two hostile rivals, version 9 round-trip, and the deterministic 60-day passive report (seed 7 hash `8ef053831d3a2bc092fbb0ddc7007dfcee15583511d7e5d8d0476eb7e8cbc9c2`, player 5 → 3). Existing tests were updated for payload version 9, new rival starting cash, new stances/claims and the new scripted claim hash `b3f634f3f6d98f419a2c2ebb1ef8ece534d52d7295be7db725d8cbbf416f6fa6`. `me-simctl run-script --seed 7` keeps hash `d4ab7a23...c88f2` (stable across two runs). Front-end tests: 62 across 11 files, with new guard actions on City Map tiles and District detail, guard defence maths, raid history label, rival cash/business/last-raid text and the Exposure list.
- Look check (Linux VM + browser preview, dark only): a fresh dev world was set up at seed 7 with the player holding five districts, 3 guards on Lantern Quarter, 3 on The Undercity and 1 on Maple Heights, then Crimson Court was pressed and the world crossed one day boundary. Crimson raided and took Cedar Grove (last raid shown with reason and 5m ago), claimed Old Town Row, and the player kept 4 districts. City Map, Maple Heights district detail and Wars were viewed at 1440x900 and 1280x800. The map showed guards and risk on Lantern (`Guards 3/3`, `Some risk`, `Defence 94`, `Guards full`), The Undercity and Maple (`Guards 1/3`), Cedar Grove held by Crimson, and rival cash, business and last raid in the Rivals panel; Maple detail showed `Guards & Raid Defence`, `1 of 3`, `$90.00/day per guard`, defence 25, risk and `Station guard · $90.00/day`; Wars showed the ranked `Your Exposure` list (Civic Plaza and Maple Heights high, The Undercity high, Lantern Quarter some risk) and kept Press. No horizontal overflow and no browser console errors at either size. Payload version 9 was used by the dev world.
- Honest limits: raids need a hostile rival, so a wholly passive player only faces claim losses and sees no raids until they press a rival or claim against one; rival upgrades use business net income heuristics and do not yet pick businesses by district strategy; held raids only reduce control share (no business damage or closures yet); guards are a simple per-district count with a fixed wage and no training or named guards; there are no battles, alliances, trade or diplomacy; Tauri was not compiled on this Linux VM, and screens were checked in the browser preview only.
  Phase 11 screenshots (not committed, under `out/`): `phase11-map-1440.png`, `phase11-map-1280.png`, `phase11-detail-1440.png`, `phase11-detail-1280.png`, `phase11-wars-1440.png`, `phase11-wars-1280.png`.

Phase 12 adds wars between the player and the rival crews, named guard officers and peace offers (dev milestone, no release step; Marketplace is untouched):

- War declarations and attacks (`crates/me-app/src/rivals.rs`, `world.rs`, `territory.rs`): `declare_war` (IPC/Tauri/CLI `declare-war`) sets the rival hostile, pays `$5,000.00` (500,000 cents) from the wallet to the sink through the ledger, writes activity, notification and a war record, and unlocks attacks on that rival's districts. `attack_district` (`attack-district`) requires a declared war, no active truce, no attack already made today (`last_player_raid_tick`, one player attack per day across all rivals) and `$2,500.00` (250,000 cents) from the wallet. Attack strength is `10 + home crew muscle + home guard tier bonuses + player businesses x9 + upgrade tiers x6 + seeded 0-19 roll`; rival defence is `20 + temperament defence bonus + rival businesses x8 + rival tiers x5 + rival districts x6 + target district control bonus + seeded 0-9 roll`. The pure `war_outcome(attack, defence, 12, 12)` gives `Repelled` when defence >= attack + 12, `Softened` when defence + 12 >= attack, else `Taken`. Softened drops the rival's district control by 1,500 bps down to a 3,500 floor and applies `income_penalty_until_tick` for 3 days: `post_rival_income` skims 10% of that rival's daily gross to the sink while active. Taken transfers the district like a claim (controller, control 100%, shares, holdings, business nets, history at `$0` cost shown as `Taken by raid`, tick log, notification, reason). The reason string states the exact attack and defence components, totals and rolls.
- Last-district rules and rebuild: a rival at zero districts is not deleted; its stance becomes `broken`, it keeps its cash, businesses and income, it cannot make or accept a truce, and it can rebuild by claiming one unclaimed district for `$0` on its next claim turn (recorded as `rebuilt by claiming ... as a zero-district crew`); after that normal claim costs apply. A takeover marks only the attacked rival's claim ticks and does not drag neutral bystanders into war by adjacency. An attack on a rival-held district also updates its history and the Wars war record.
- Counter-raids and war record: hostile rivals still raid with the Phase 11 daily plan and one-raid-per-day-per-side cap; a raid against a rival at war records a `counter_raid` entry, and a raid before a declared war records `raid`. `war_history` (cap 40) feeds `TerritoryView.warLog` newest first, with attacker (player or rival), kind, district, time, scores, outcome, cost and the plain reason. A truce skips rival raids and player attacks for that rival while it holds.
- Peace: `offer_truce` (`offer-truce`) offers a `$3,000.00` (300,000 cents) gift to a hostile, non-broken rival with no active truce and no cooldown. Acceptance is deterministic from a score: base 45, temperament (Cautious +25, Commercial +15, Territorial +5, Aggressive -20), relative strength difference (>= 20 +30, >= 0 +15, >= -20 0, else -25) and rival cash versus the gift (< 2x gift +15, > 5x gift -10); score >= 50 accepts. The gift is paid only on acceptance; any offer sets a 10-day cooldown; an accepted truce stops raids and attacks for 15 days (`WAR_TRUCE_DAYS`) while the war stays declared. `demand_tribute` (`demand-tribute`) demands `$2,500.00` (250,000 cents) from a rival with cash; a rival below `$2,500.00` always refuses. Acceptance score: base 40, temperament (Cautious +20, Commercial +25, Territorial 0, Aggressive -30), strength difference (>= 25 +35, >= 10 +20, >= 0 +5, else -35) and treasury >= 4x the demand (+15); score >= 50 accepts and moves the cash from the rival pool to the player wallet through the ledger. Any demand sets a 7-day cooldown; refusal is a normal result with a plain reason, no cash moved and a war record entry.
- Named guard officers: guard posts are now a roster of named officers (`GuardOfficerSave`: id, district, name, tier, hired tick) with three training tiers: Rookie (+25 defence, `$500.00` hire, `$90.00/day` wage), Veteran (+40, `$1,200.00`, `$150.00/day`) and Elite (+60, `$2,500.00`, `$240.00/day`), cap 3 per district. Names come deterministically from `GUARD_OFFICER_NAMES` by a saved counter. `hire_guard` (`hire-guard`, request `districtId`, optional `tier`, default 1) charges the hire cost from the wallet to the sink through the ledger; `dismiss_guard` (`dismiss-guard`, request `guardId`) removes one officer with no refund. Daily wages are the sum of the district's officer wages, paid from the wallet at the day boundary; when the wallet is short the unpaid officers leave with a `Guard post left` activity entry (the Phase 11 unpaid-leave rule). The `guard_posts` map remains as a count mirror for old saves and views. DistrictView gains `guardOptions`, DistrictDetailView gains `guardOfficers` and `guardRosterSummary`, and the district `guardWageDisplay`/`guardWageCents` now report the district's real daily payroll (for example `$420.00/day` for two Rookies and one Elite) instead of a per-post base wage.
- Save payload version 10: appended trailing fields `guard_officers`, `guard_counter`, `war_states`, `war_history` and `last_player_raid_tick`, all serde default. A version 9 save is detected by the trailing `,"guardOfficers":` marker (older markers unchanged); `upgrade_wars` fills default war state per rival and converts legacy `guard_posts` counts into named tier-1 officers using the counter, then keeps the `guard_posts` mirror. `me-simctl prove` still passes on schema version 3: no SQL schema migration was needed.
- Front end: `districts` and `RivalsPanel` show war state pill, stance, pressed state, income-penalty label, their last raid and your last attack (outcome, district, time, cost), plus the engine `nextAction`; every action button is disabled with its plain reason when blocked. `WarsPage` gains `Declare war` (confirm lists `$5,000.00` cost, hostile consequence, attack unlock and last-district rule), `Offer truce` (gift `$3,000.00`, 15-day pause, 10-day cooldown), `Demand tribute` (`$2,500.00`, refusal rule, 7-day cooldown) and keeps `Press rival`; each opens a confirm dialog and a `War result` dialog with the engine title and message. A `War Record` panel lists the newest 40 events with attacker, kind, district, time, scores, outcome, cost and reason. `DistrictDetailPage` shows the named `Guard roster` (name, tier, defence, wage, hired time, `Dismiss` button), tier hire buttons with real hire cost, defence and wage, and a `War Room` panel on rival-held districts with `Declare war` or `Attack district · $2,500.00` (disabled by active truce with the reason) and confirm dialogs. `TerritoryPage` tile quick hire is now `Hire Rookie · $500.00` (tier 1, real cost). No dead buttons.
- Balance reports (seed 7, 60 days, deterministic two-run hashes): the passive report now pins hash `f55d606cc61609e537570fa47d957ad17ce294ede5545a60f0d42519d3e67b31`: player 5 -> 3 districts (2 claim losses, 0 raid losses, 0 raids, 15 rival claims), all five rivals alive with cash and land. The new aggressive-player report starts from a fresh seed 7 world (player 1 district, `$25,000.00`), hires 3 Rookie guards at Lantern Quarter, declares war on up to five rivals in roster order, attacks lone rival holdings one per day, offers truce when affordable and collects business income; it pins hash `6811a3232a98ec987cb64b0ef57af7071af4d066617fd296bc1cd65e4a2a17ef` and reports: player districts 1 -> 8, wallet `$9,979.20`, net income 278,080 cents/day, wars declared 3, attacks 10, districts taken 10, rival raids 0, 25 war history entries; final rivals all alive with cash and businesses: Vesper Dockers 0 districts (cash `$56,386.06`, business net 85,621 cents/day), Crimson Court 0 districts (`$42,155.00`, 63,300 cents/day), Ironworks Combine 1 district (`$9,796.04`, 124,513 cents/day), Civic Charter Group 2 districts (`$16,354.62`, 36,455 cents/day) and Greenbelt Ring 1 district (`$2,739.94`, 29,703 cents/day); the ledger balances at 0. So one aggressive player can win ground without breaking the economy or deleting a rival.
- Replay and save hashes: `me-simctl run-script --seed 7` keeps hash `d4ab7a23...c88f2` (stable across two runs) because the scripted 30-day replay uses its own world state and never creates guard officers or war state, so the new default fields do not change it. The pinned canonical save hash in `tests/territory_claim.rs` moved from `b3f634f3...f6fa6` to `8b7b933cb138a5a4a7da928b432f21f89c8359dd1328dd0c1009cb17e1063a5c`, the passive 60-day report hash moved from `8ef05383...cbc9c2` to `f55d606c...67b31`, and a fresh world hash changes for the same reason: payload version 10 appends the guard officers, guard counter, war states, war history and last player raid tick to the canonical save JSON, so every canonical save hash necessarily moves even when gameplay state is equal.
- Tests: 7 new Rust tests in `crates/me-app/tests/war_and_peace.rs` cover war declaration cost/hostile/daily attack cap, deterministic repelled and softened outcomes plus a copied-world taken transfer with history/log/notification, zero-district rival rebuild and broken stance, rival counter-raids and the war record, guard tiers/hire costs/roster/wages/dismiss/cap/unpaid leave, truce acceptance/refusal/cooldown/15-day raid pause and tribute payment/refusal/cooldown, and v9 -> v10 migration plus round-trip. `rival_economy.rs` adds the aggressive 60-day report and updates guard and payload expectations; `rival_territory.rs`, `business_and_upkeep.rs` and `territory_claim.rs` were updated for payload 10, named guards and the broken stance. Full workspace: 321 Rust tests. Front end: 67 tests in 11 files, with new WarsPage tests for war state/last raids/next action/war record, declare-war confirm/result, truce refusal and tribute refusal, and a District detail test for the War Room declare-then-attack flow plus named roster hiring.
- Look check (Linux VM + browser preview, dark only): a fresh dev world at fixed tick day 20 was set up with two Rookie officers and one Elite on Lantern Quarter (`$420.00/day` payroll), war declared on Crimson Court and Vesper Dockers, Old Town Row and Harbor Row taken, and two day ticks advanced so Crimson counter-raided and retook Old Town Row and holds Maple Heights while Vesper sits broken at 0 districts with `$44,448.54` cash. Wars, Old Town Row detail (`War Room`) and Lantern Quarter detail (`Guard roster`) were viewed at 1440x900 and 1280x800, plus the scrolled War Record at both sizes. Wars showed 5 rivals, 2 at war, 0 truces, 12.5% city share, Crimson `HOSTILE`/`AT WAR` with last raid `District lost · Old Town Row`, last attack `Taken · Old Town Row`, Vesper `BROKEN`/`BROKEN · NO DISTRICTS` with cash and `Next: ... can rebuild`, and a 5-entry War Record with exact scores, costs and reasons; Old Town Row showed the War Room (holder, stance, war state, `Next: At war...`, `Attack district · $2,500.00`) fully above the fold after moving it above District Brief; Lantern Quarter showed `3 of 3`, `Daily payroll $420.00/day`, `Raid defence 129`, the named roster (`Marco Bellini` Rookie, `Nico Varela` Rookie, `Sal Moretti` Elite, each with `+25`/`+60 defence`, real wage, hired time and `Dismiss`) and three tier hire buttons (`Rookie · $500.00`, `Veteran · $1,200.00`, `Elite · $2,500.00`) with real defence and wage. No horizontal overflow (document scroll width equals viewport) and no browser console messages at either size. The first capture showed a stale `Daily wage $90.00/day per guard` with mixed tiers and the War Room below the fold; both were fixed before the final capture (real daily payroll, War Room moved up). At 1280x800 the Lantern Quarter hire buttons need a short scroll below the roster; nothing clips or overflows.
- Honest limits: the war history keeps the newest 40 events and the view shows all of them (no paging yet); a truce is bought only with the fixed `$3,000.00` gift and does not end the declared war; tribute is a fixed `$2,500.00` demand; rivals do not yet ask the player for peace or tribute; softened districts do not lose businesses or upgrade tiers, only control share and 10% of daily gross for 3 days; guard officers have no experience or promotion, only tiers, and dismissal refunds nothing; the District detail history labels every `$0` cost takeover `Taken by raid`, which also covers zero-district rebuild claims and player attacks in the history list (the War Record distinguishes them); Tauri was not compiled on this Linux VM and screens were checked in the browser preview only.
  Phase 12 screenshots (not committed, under `out/`): `phase12-wars-1440.png`, `phase12-wars-1280.png`, `phase12-wars-record-1440.png`, `phase12-wars-record-1280.png`, `phase12-war-room-1440.png`, `phase12-war-room-1280.png`, `phase12-guards-1440.png`, `phase12-guards-1280.png`.

Phase 13 makes police and heat a real loop (dev milestone, no release step; Marketplace is untouched):

- District heat (`crates/me-app/src/police.rs`, `world.rs`, `jobs.rs`, `rivals.rs`): every district tracks heat 0..1000 with plain labels `Quiet` (<150), `Watched` (150), `Hot` (300) and `Crackdown` (600). Crimes add `heat_gain x 10` to their district; war declaration adds 30 to the home district, a player attack 80 to the target, a district taken 120, a rival raid 60 and a guard shootout 50. Heat decays 25/day (150/day extra while laying low and 200 immediate on lay low). The map tile and District detail show the heat label and value with no decimals, plus the next action; the map legend now includes Watched, Hot and Crackdown. District heat is part of save payload 11.
- Investigations and answers: reaching 300 heat in a district with no live case opens an investigation that runs Patrols (2 days) -> Warrants (2 days) -> Raid squad (1 day) -> raid, with a visible stage pipeline, exact countdown and next action. The player can answer it in three ways: bribe the named official on the case (Mara Voss, Patrol Captain, rank index 1+, base `$1,500.00`; Ellis Crane, Duty Magistrate, rank 2+, `$3,000.00`; Anton Rourke, Precinct Chief, rank 3+, `$5,000.00`; price = base + heat x 300 + rank x 60,000 + notoriety x 8,000 cents, 5-day cooldown, clears the case and cuts heat 250); lay low for 3 days (5-day cooldown, blocks crimes, war declaration, attacks and rival raids, pauses investigation deadlines 3 days and cuts heat 200 now plus 150/day extra decay); or put a lawyer on retainer up front (200,000 + rank x 40,000 + notoriety x 8,000 cents, lasts 5 days, 5-day cooldown, halves jail days (rounded up) and cash seizure). Each action has a real cost, cooldown and plain result.
- Police raids (`run_police_day`, `execute_raid`): an ignored countdown runs a deterministic roll keyed `"police-raid:{district_id}"` (0-99): 0-29 business shutdown (2-4 days, lost income, 3 days shown in the reckless report), 30-54 cash seized (10% + heat/50 capped 30%, half with a lawyer), 55-74 a named guard officer arrested, 75-99 the player arrested (2-12 days of jail from evidence, arrests and notoriety, half with a lawyer). The roll falls back to an available outcome and finally to player arrest. Each raid writes a story entry in `police_log` and the Police screen: who came, what they found and what it cost. A raid cuts heat 250 and removes the investigation.
- Jail as gameplay: while jailed the player cannot start crimes, declare war or attack, and player businesses pay 0% unless the crew is ordered to keep them running at 50%. Four real actions: jail lawyer (`$1,200.00` + remaining days x `$500.00` + rank x `$200.00` + notoriety x `$50.00`, once per day, cuts the case by one day, releases on the last day); fixer (`$2,000.00` + remaining days x `$1,000.00` + notoriety x `$100.00`, 3-day cooldown, immediate release); order the crew (`$500.00`, businesses run at 50% until release); serve one jail day (advances the world to the next day). The Police screen shows release day, days left and every action's exact price.
- Notoriety: 0..100, fed by heat, arrests and wars, shown on the Empire dashboard stat strip and on the Police screen with a tier phrase; it gates tier 3 crimes (needs 8) and raises bribe, lawyer, jail lawyer and fixer prices.
- Police screen (`/police`, `PolicePage.tsx`): dark page with wanted level and character heat, notoriety, criminal rank, live investigations, lay low / lawyer status, one `Next action` line, live investigation cards with stage pipeline, countdown, story and official bribe, district heat grid, legal and cover actions, jail panel with release day and costs, and a police log (newest first). Actions confirm in a dialog, call the engine and show the engine's refusal or result; no dead buttons.
- Save payload version 11: appended trailing fields `district_heat`, `investigations`, `police_log`, `notoriety`, `lay_low_until_tick`, `last_lay_low_tick`, `last_bribe_tick`, `lawyer_until_tick`, `last_lawyer_tick`, `business_shutdowns`, `crew_running_until_tick`, `last_case_lawyer_tick` and `last_fixer_tick`, all serde default; a version 10 save is detected by the trailing `,"districtHeat":` marker and migrated on load. No SQL schema migration was needed; `me-simctl prove` passes on schema version 3. Existing content tests were updated to payload 11, the `crew_and_properties` progression loop sets notoriety 8 for its tier 3 crime, and the pinned canonical hash in `tests/territory_claim.rs` moved from `8b7b933c...63a5c` to `7f3d8b7b...487b84` because payload 11 appends the police fields to the canonical save JSON.
- Balance reports (seed 7, 60 days, real numbers; `police_heat.rs` prints both; Phase 14 retune applied): reckless player (same corner-bar owner, commits tier 1/2 crimes, ignores investigations) hash `a84714b35fc71bd9ab30175bcaac8799be8bc05f288a7995393ba9c733c1aa15`: wallet `$25,000.00` -> `$71,893.92`, collected income `$45,801.60`, spent `$0`, 29 crimes done / 26 failed, 1 arrest, 5 charged jail days, 2 raids (1 business shutdown, 1 player arrest), 3 shutdown days, `$2,426.40` police losses, notoriety 65, 2 businesses still owned and active; solvent and not wiped out. Careful player (keeps a lawyer on retainer, bribes cases, takes quiet crimes only under 300 heat) hash `32faf1d68005f0a5b6c611e4ad21192ae19a44001be223bfe74ec1a2300a56c1`: wallet `$25,000.00` -> `$41,328.43`, collected income `$51,967.20`, spent `$33,825.00` (bribes `$11,925.00`, lawyers `$21,900.00`, jail `$0`), 0 arrests, 0 jail days, 0 raids, 0 live investigations, 2 bribes, 12 lawyer retainers, 34 crimes done / 26 failed, notoriety 60, heat end 220, 2 businesses still owned and active; clean and profitable. Phase 14 retuned the retainer to base `$1,000.00` + rank x `$200.00` + notoriety x `$30.00` and the jail lawyer to base `$600.00` + day x `$250.00` + rank x `$100.00` + notoriety x `$20.00` (fixer and bribe unchanged). Lawyers now cost `$21,900.00` against `$51,967.20` collected income, and total cover spend (`$33,825.00`) is below income; the careful player stays profitable but ends thinner than the reckless player when the reckless run succeeds (`$41,328.43` vs `$71,893.92`).
- Tests: 21 new Rust tests in `crates/me-app/tests/police_heat.rs` cover heat gain from crimes, wars and raids, daily decay and lay-low decay, investigation stages and countdown, bribe pricing (heat/rank/notoriety) and cooldown, lay-low blocks and pause, all four raid outcomes plus fallback and story log, named guard arrest, lawyer halving of jail and seizure, jail lawyer release, fixer release, crew order income, serve day, notoriety gates on tier 3 crime and Police/Empire display, v10 -> v11 migration, save round-trip and the two 60-day reports. Existing payload tests were updated to 11. Front end: 71 tests in 12 files, including 4 new `PolicePage` tests for the screen, action confirmation, refusal and jail actions.
- Look check (Linux VM + browser preview, dark only): a fixed dev world at tick day 20 was viewed at 1440x900 and 1280x800 in three states: Police screen with a live Lantern Quarter investigation in Warrants, and the same world with the player jailed. Screenshots under `out/` (not committed): `phase13-police-screen-1440.png`, `phase13-police-screen-1280.png`, `phase13-police-investigation-1440.png`, `phase13-police-investigation-1280.png`, `phase13-police-jail-1440.png`, `phase13-police-jail-1280.png`. The Police screen shows 5 stat cards, Next action, Live investigations with Patrols/Warrants/Raid squad pipeline and `22h 0m left`, named official bribe, responsive district heat grid with plain labels (3 columns at 1440, 2 at 1280), Legal & cover, Jail actions with release day, and Police log; no horizontal overflow (document scroll width equals viewport) and no browser console errors. The first capture showed a wrong light background (`bg-ink` is a text token), truncated district names at 1280 in a 3-column grid and overflowing cards; fixed to `bg-void`, a responsive heat grid (3 columns at 1440, 2 at 1280 via `auto-fit minmax(250px, 1fr)`) and tighter rows, then re-captured all three states. At 1280x800 the lower investigation rows, heat rows and police log need a short vertical scroll; nothing is clipped horizontally and district names are fully readable. Tauri was not compiled on this Linux VM.
- Honest limits: the reckless and careful scripts are fixed strategies, not an exhaustive strategy search; police only open cases on district heat (no city-wide wanted task force yet); jail has one sentence per arrest and no trial; the crew order is a flat `$500.00`; look-check screenshots were not committed; the Police screen relies on the existing refresh cadence rather than live push.
  Phase 13 screenshots (not committed, under `out/`): `phase13-police-screen-1440.png`, `phase13-police-screen-1280.png`, `phase13-police-investigation-1440.png`, `phase13-police-investigation-1280.png`, `phase13-police-jail-1440.png`, `phase13-police-jail-1280.png`.


Phase 14 gives the game real stakes and a finish line (dev milestone, no release step; Marketplace is untouched):

- Boss of the City and the stretch goal (`crates/me-app/src/run.rs`, `tick.rs`, `world.rs`, `rivals.rs`, `police.rs`): holding 70.0% of city district control for 10 days in a row earns the **Boss of the City** milestone. It pays `$100,000.00` and +25 reputation once, shows a full-screen dark crimson and gold card (`src/app/dashboard/MilestoneCard.tsx`), and **play continues**. Acknowledging the card calls the new `acknowledge_celebration` engine command (checked in the browser preview, and wired for the Vite bridge and Tauri). After Boss of the City is earned, rivals stop giving the player claim immunity and come back for their districts by claiming as normal. The **federal task force** opens at the same moment: it keeps a federal case running on a player-owned district even when heat is low, and federal raids seize more cash (`15% + heat/4`, cap 50%, against local `10% + heat/5`, cap 30%), shut businesses for 2 extra days (up to 6), add 4 jail days before lawyer softening (cap 16) and name the "Federal Task Force" in the raid story. The higher stretch goal is **City Sovereign**: hold 90.0% of city control for 20 days in a row. It pays `$250,000.00` and +50 reputation, shows its own card in the same style, and also lets play continue. The Empire screen shows two live lines: `City control 75.0% / 70.0%, hold 4/10 days` for Boss of the City and `City control 75.0% / 90.0%, hold 0/20 days` for the stretch goal, on the City Campaign panel and next to Territory Control, with the losing warnings and federal task force status.
- Only real losses end a run: a rival crew holding 70.0% of city control for 10 days (the rival race names the closest rival, its share and hold days, warns at 65% or any active hold, and lists the top three); collapse after 10 days in a row with no businesses, no districts and under `$1,000.00` cash; or serving 30 days in jail inside one run. Losses are checked before milestones. A finished loss freezes ticks and stops offline catch-up. The City Campaign panel states both losing conditions plainly with streak counts. Before Boss of the City is earned, an unpressed rival at or above the player's 70% share skips player districts by claim so the ten-day hold is reachable; a pressed rival or a raid/war can still break the hold.
- Campaign milestones: 10 ordered real-state checks, each paying once: first business (+1 reputation), first district (+1 reputation), first `$1,000,000` (`$25,000.00` and +5 reputation), win a war and take a district (+4 reputation), 30 days clean (`$2,000.00` and +2 reputation), survive a crackdown (`$3,000.00` and +2 reputation), sign a truce (+2 reputation), reach 40% city control (`$5,000.00` and +5 reputation), Boss of the City (`$100,000.00` and +25 reputation), City Sovereign stretch goal (`$250,000.00` and +50 reputation). The next two appear on Empire with detail and reward; `Full list` opens the complete ordered list with done days and checkmarks. Milestones are evaluated at day boundaries so live and offline catch-up reach one hash. Milestone cash is paid from the ledger income source so large rewards never overdraw the city account.
- Loss end screen (`src/app/dashboard/EndScreen.tsx`): the end screen, score, rank, legacy and New game apply to losses only. It is a full-screen dark crimson and gold result with Defeat, title, one short narrative paragraph, score, rank, score breakdown and 7 key numbers. Score = cash cents / 10,000 + districts x 400 + businesses x 150 + notoriety x 15 + days survived x 10 - arrests x 40 + wars won x 300 (distinct rivals with a taken district in the war record), clamped at 0. Ranks: City Legend (8,000+), Crime Lord (5,000+), Boss (3,000+), Made Man (1,500+), Street Runner. `New game · same seed` and `New game · new seed` call the `new_game` engine command; both start a fresh world and keep the legacy record.
- Legacy: finished losses append to a capped list of 20 on the save with seed, result, days, score, rank and date; the profile's Legacy panel shows the best loss record (highest score, then most days) and recent records. Starting a new game carries the legacy list over and replaces the old world only after the new one is created. Boss of the City and City Sovereign do not add a legacy row because the run is still live.
- Retune: the Phase 13 careful report above is updated in place for the new lawyer and retainer prices.
- Save version 12 and hashes: payload version 12 appends `run_end`, `player_hold_days`, `rival_hold_days`, `collapse_days`, `jail_days_served`, `clean_days`, `milestones`, `legacy_runs`, `peak_city_control_bps`, `stretch_hold_days` and `pending_celebrations` to canonical save JSON. A v11 save migrates with defaults and clamped streaks (tested). The Phase 13 canonical claim hash in `tests/territory_claim.rs` moved from `7f3d8b7b...487b84` to `f0049d9bfd9f9c2f6f75264822815e908b554da5b006ddaed081456ae35a6871` because payload 12 adds the run fields and milestone checks and rewards change wallet, reputation and the city account; existing payload assertions moved from 11 to 12. The Phase 13 police hashes moved for the same reasons and because milestone rewards now come from the ledger income source: reckless `a84714b3...c1aa15` and careful `32faf1d6...0a56c1`. The passive 60-day report hash moved from `f55d606c...67b31` to `9983d7559becc37a243f271c95c0fc3a2eab11df2e9c0e86c3dc796462a4cf5a`, and the aggressive 60-day report hash moved from `6811a323...17ef` to `03a8fbe5a315590661de97724416727179e64f832f9b4033b8d9775d2e68353e` (same 1 -> 8 districts, wallet `$16,979.20` with milestone rewards and payload 12). `me-simctl run-script --seed 7` keeps its behaviour and hash `d4ab7a2346730701d24b51c856e8e51b947fd9beb1fe8dd8d5d8f60f858c88f2` (43,200 ticks, 236 commands, `investigations_advanced: 17`, ledger total 0) because the 30-day scripted replay runs on the separate sim state, not the app save payload.
- Three 60-day scripted balance runs (`tests/run_lifecycle.rs`, seed 7, each repeated twice to the same hash and state): **aggressive** hash `3b23773a6e52bedcb3e0f572e8d6700b823541623c5916bafe5e6ed4fa2c55c6` - fresh world, hires 3 Rookie guards, collects both owned businesses, demands tribute, claims affordable unclaimed land, declares war and attacks while keeping truces. It hits **Boss of the City on day 39 after the start (world label day 20040), then keeps going for 21 more days to day 60**. It is still live at day 60 (`run_end` is none, no legacy row), wallet `$136,095.20`, 10 districts (one lost back to a rival after Boss), 2 owned businesses, notoriety 100, 2 arrests, 12 district war takes, 5 federal task force cases opened. **Slow careful** hash `32faf1d68005f0a5b6c611e4ad21192ae19a44001be223bfe74ec1a2300a56c1` - lawyers and bribes, quiet crimes only; does not win or reach Boss in 60 days, stays alive with 0 arrests and 0 raids, collected income `$51,967.20`, lawyers `$21,900.00`, bribes `$11,925.00`, wallet `$25,000.00` -> `$41,328.43`; profitable and clean. **Losing run** hash `54d6dfdcef4afb23a2cad38d7af1b2c7a4b85914a59763f719580acb93d33f08` - runaway Vesper Dockers already holds 9 districts while the player idles; rival victory on **day 15** (a rival claim briefly contested the runaway, so the hold completed on day 15), wallet `$36,251.20`, 1 district, 2 owned businesses, notoriety 0, 0 arrests, **score 1,212, rank Street Runner**, one legacy row. Milestone rewards move the old police and rival report hashes; the retune is the cause of the new reckless/careful wallet and spend numbers.
- Tests: 13 Rust tests in `crates/me-app/tests/run_lifecycle.rs` cover Boss of the City milestone and continuing play, the full-screen card and acknowledgement, rivals resuming claims after Boss, stretch goal 90%/20 days, hold-streak reset, rival victory and ahead-of-time visibility, collapse and reset, 30-day jail loss, milestone checks and one-time rewards, loss-only score/rank, legacy persistence and new game same/new seed, v11 -> v12 migration and round-trip, and the three balance reports run twice. Front end: 74 tests in 12 files, including 3 new `DashboardPage` tests for Boss progress/stretch/rival race/next milestones/full list/legacy, the Boss of the City card with Continue building, and the loss end screen with new-seed new game.
- Look check (Linux VM + browser preview, dark only): a fixed dev world was viewed at 1440x900 and 1280x800 in three states: the Boss of the City full-screen card (world day 20011, 75.0%, hold 10/10, `$100,000.00` and +25 reputation reward, federal task force line); the Empire screen right after pressing Continue building (Boss earned, federal task force open, stretch progress 0/20, next two milestones, rival race and losing warnings); and the loss end screen (day 15 rival victory, score 1,499, Street Runner). Screenshots under `out/` (not committed): `phase14-boss-card-1440.png`, `phase14-boss-card-1280.png`, `phase14-empire-after-1440.png`, `phase14-empire-after-1280.png`, `phase14-end-loss-1440.png`, `phase14-end-loss-1280.png`. No horizontal overflow (document scroll width equals viewport) and no browser console errors. The Continue building click went through the real engine bridge and acknowledged the card without ending the run. Two text issues seen in the captures were fixed: the score detail said "15 15 days survived" and the loss narrative said "0 war wins"; both now read cleanly. The center column still needs a short vertical scroll to reach the lower Economy panels at both sizes; the City Campaign panel and its milestones are fully visible without scrolling. Earlier Phase 14 layout fixes (Legacy moved to its own panel, City Campaign above Territory Control in two columns, wrapping milestone titles) still hold. Tauri was not compiled on this Linux VM.
- Honest limits: the aggressive run relies on daily tribute and the pre-Boss claim immunity, so a player who never presses rivals can hold 70% without claiming every district; after Boss, rivals contest normally and took one district back in the balance run. The aggressive run opens five federal cases but no federal raid hit it in the sample, so federal raid severity is covered by logic and unit checks rather than a full 60-day raid report. The aggressive run does not reach the 90%/20-day stretch goal; that goal is covered by its own test. The careful script is one fixed cautious strategy, not a proof that every cautious strategy profits. The losing script is rival victory, not collapse; collapse and jail losses have their own tests. Legacy is a capped local list of 20 losses with no cross-run statistics, and the end screen has no replay timeline. Milestone rewards pay once per run and scale nothing.

| Check | Result on 2026-12-23 (Linux cloud workspace) |
| --- | --- |
| `cargo fmt --all --check` | Pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | Pass |
| `cargo test --workspace` | Pass: 355 tests (me-core 162, me-content 44, me-store 31, me-net 9, me-sim 9, me-app 100, incl. 13 run lifecycle and 60-day balance tests, 21 police heat tests, 8 rival economy/raid/guard/60-day tests, 7 war and peace tests, 8 rival territory tests, 5 territory claim tests, 11 business/upkeep tests, 5 crew/property tests, catalogue lint/reachability tests, progression proof and balance report) |
| `me-simctl prove` | Pass: schema version 3, save round-trip and integrity OK |
| `me-simctl run-script --seed 7` | Pass: 43,200 ticks, hash `d4ab7a23...c88f2`, ledger total 0, 236 commands, `investigations_advanced: 17`, unchanged in Phase 13 and stable across two runs; scripted claim sequence hash `f0049d9b...e35a6871` pinned in `tests/territory_claim.rs` (moved because payload version 12 adds run fields and milestone rewards/checks change saved state) |
| `npm run typecheck` (tsc strict) | Pass |
| `npm run lint` (ESLint 10 + typescript-eslint + react-hooks) | Pass |
| `npm run test` (Vitest) | Pass: 74 tests in 12 files (dashboard and police page 20, jobs 5, businesses 8, crew 6, properties 6, territory 5, district detail 6, wars 8, system 3, format 5, ipc 2) |
| `npm run build` (Vite production) | Pass |
| Windows CI run, Windows installer, Tauri window | The repo is pushed to GitHub (`main` and the work branch). Phase 5 run 51245226745 on `main` at `0d0751b` passed. Phase 6 run 51252073942 on `main` at `d9288dc` passed all steps: fmt, clippy, the 274 Rust tests, front-end typecheck, lint, 45 tests and build, the Tauri 2 Windows bundle and artifact upload. Phase 7 run 51262870728 on `main` at `6c38c40` passed all steps: fmt, clippy, the 280 Rust tests, front-end typecheck, lint, 47 tests and build, the Tauri 2 Windows bundle and artifact upload. The first Phase 7 run 51261627502 failed on one real-clock cooldown test; the fix (a fixed future tick) is in `6c38c40`. The Tauri crate does not build on this Linux VM (`glib-2.0` / GTK / WebKitGTK missing), so the Windows run is its compile check. Phase 8 run 51271997782 on `main` at `76e911b` passed all steps: fmt, clippy, the 285 Rust tests, front-end typecheck, lint, 50 tests and build, the Tauri 2 Windows bundle and artifact upload. Phase 9 run 51278346771 on `main` at `369afa8` passed all steps: fmt, clippy, the 290 Rust tests, front-end typecheck, lint, 55 tests and build, the Tauri 2 Windows bundle and artifact upload. Phase 10 run 51287182444 on `main` at `3daee61` passed all steps: fmt, clippy, the 302 Rust tests, front-end typecheck, lint, 59 tests and build, the Tauri 2 Windows bundle and artifact upload. Phase 11 run 51301837028 on `main` at `3c4feff` passed all steps: fmt, clippy, the 311 Rust tests, front-end typecheck, lint, 62 tests and build, the Tauri 2 Windows bundle and artifact upload. The first Phase 11 run 51299718483 failed only when compiling the Tauri shell (`guard_district` was registered without its command macro and used an undefined `AppState`); the fix is in `3c4feff`. Phase 12 run 51319676603 on branch `phase12-wars` at `a6703d7` (merged to `main` as `d2bdf57`) passed all steps: fmt, clippy, the 321 Rust tests, front-end typecheck, lint, 67 tests and build, the Tauri 2 Windows bundle and artifact upload. Phase 13 run 51335631742 on branch `phase13-police` at `abc57dc` (merged to `main` as `2de343b`) passed all steps: fmt, clippy, the 342 Rust tests, front-end typecheck, lint, 71 tests and build, the Tauri 2 Windows bundle and artifact upload |

## Commands

```
# Rust workspace (any OS; needs rustup, toolchain pinned by rust-toolchain.toml)
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
# PR CI skips the slow 60-day balance test; the Nightly Balance workflow runs it on a schedule and on manual dispatch.
cargo run -p me-app --bin me-simctl -- prove --data-dir ./data
cargo run -p me-app --bin me-simctl -- version
cargo run -p me-app --bin me-simctl -- run-script --seed 7

# Front end (Node 22+; npm)
npm install
npm run typecheck
npm run lint
npm run test
npm run build

# Desktop shell (Windows 10/11 with WebView2; Rust + Tauri CLI)
npm run tauri:dev
npm run package:win
```

## What the game is

| Area | Decision |
| --- | --- |
| Platform | Windows 10 and 11 x64 desktop |
| Shell | Tauri 2 |
| Front end | React + TypeScript, Vite, Tailwind CSS with a custom design system |
| Back end | Rust (rules, simulation, storage, networking, application service) |
| Storage | SQLite per world, versioned migrations, double-entry ledger |
| Network | Rust libp2p over QUIC: Kademlia discovery, GossipSub, direct streams, hole punching, relay |
| Cost | No paid infrastructure. No central servers, accounts, auth, database or game state |
| Modes | Solo (offline), Friends/Private (invite, password, host-authoritative), Public Community |
| Time | UTC inside the engine, local time on screen |
| Controls | Mouse only. No 3D world, no character movement |

## Repository layout

```
.
├─ README.md                      This file
├─ AGENTS.md                      Ownership and work rules for the two coding agents
├─ docs/
│  ├─ AUDIT.md                    Stage 1 repository and environment audit
│  ├─ ARCHITECTURE.md             System structure, crates, decisions (ADR log)
│  ├─ GAME_DESIGN_DOCUMENT.md     Player experience, rules and content targets
│  ├─ ECONOMY_DESIGN.md           Money, ledger, sinks, faucets, markets
│  ├─ NETWORKING.md               P2P protocol, sync, discovery, host migration
│  ├─ SECURITY.md                 Threat model and honest limits of P2P trust
│  ├─ DATABASE_SCHEMA.md          SQLite schema, migrations, snapshots
│  ├─ UI_DESIGN_SYSTEM.md         Visual language, tokens, components, 42 screens
│  ├─ TESTING.md                  Test strategy and the real two-instance rule
│  ├─ ROADMAP.md                  Ordered phases, each with acceptance checks
│  ├─ RISK_REGISTER.md            Technical risk register and mitigations
│  ├─ IMPLEMENTATION_CHECKLIST.md Living checklist of systems and 42 screens
│  └─ DESIGN_REFERENCE.md         Notes on the owner's visual reference image
├─ src/                           (Phase 0) React + TypeScript front end
├─ src-tauri/                     (Phase 0) Tauri 2 shell and IPC commands
└─ crates/                        (Phase 0) Rust workspace crates
```

`crates/me-core` holds the pure rules core and `crates/me-content` the content
schemas, validator and seed pack. The full content catalogue lives in
`me-content` from Phase 6, extended with business roles in Phase 7.

## Read these first

1. [docs/AUDIT.md](docs/AUDIT.md) — what exists today and what the environment can do.
2. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — how the pieces fit and why.
3. [docs/NETWORKING.md](docs/NETWORKING.md) and [docs/SECURITY.md](docs/SECURITY.md) — what P2P can and cannot guarantee.
4. [docs/ROADMAP.md](docs/ROADMAP.md) — the order of work.
5. [AGENTS.md](AGENTS.md) — who edits what.

## Honest limits, stated up front

- P2P replication is not cheat-proof consensus. A host (and a modified client)
  can still cheat. [SECURITY.md](docs/SECURITY.md) explains exactly how.
- A world does not simulate while every host is offline.
- Public discovery and NAT traversal need at least one reachable node (bootstrap
  and relay). These are self-hosted or community-hosted. There is no paid
  infrastructure behind them.
- The build target is Windows. The current cloud workspace is Linux and has no
  Rust toolchain or Windows. Windows installers and desktop end-to-end tests
  need a Windows machine or Windows CI.
- The official visual reference image ("Neon Mafia Empire Command Center.png")
  was received on 2026-12-23 and applied to the design tokens and shell. See
  [docs/DESIGN_REFERENCE.md](docs/DESIGN_REFERENCE.md).
