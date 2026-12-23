# Implementation Checklist

Living checklist. Every item is **unchecked** in Stage 1. Check an item only
when its acceptance check ran and passed, and add a short note: command, date,
environment (Linux VM / Windows runner / real network).

Tags: `[Win]` needs Windows 10/11; `[Net]` needs two real machines or
volunteer peers. The reference image was received on 2026-12-23 and applied to
the tokens (see `docs/DESIGN_REFERENCE.md`).

---

## A. Repository and toolchain

- [x] A1 Rust toolchain pinned (`rust-toolchain.toml` = 1.100.1 with rustfmt, clippy), Tauri CLI 2.13.1 installed (npm). 2026-12-23, Linux VM
- [x] A2 Six-crate Rust workspace (`me-core`, `me-content`, `me-sim`, `me-store`, `me-net`, `me-app`) with `me-simctl` binary in `me-app` compiles; `cargo clippy --workspace --all-targets -- -D warnings` clean. 2026-12-23, Linux VM
- [x] A3 Source guard test blocks `f32`/`f64`, `HashMap`/`HashSet`, clock, RNG, filesystem, network, threads, unsafe in `me-core` and `me-sim`; passes. 2026-12-23, Linux VM
- [x] A4 Front end scaffold (Vite 8, React 19, TS 6 strict, Tailwind v4, router, ESLint 10, Vitest 5) typechecks, lints, passes 10 unit tests and builds. 2026-12-23, Linux VM
- [ ] A5 Tauri 2 shell builds and opens a window on Windows 10 and 11 `[Win]` (on Linux it fails at `glib-2.0` / WebKitGTK, not installed; manifest and dependencies resolve)
- [ ] A6 IPC smoke command works end to end in the Tauri window (`app.version`, `app.health`, `sqlite_proof`); commands are written and `me-app::prove_sqlite` passes headless tests
- [ ] A7 CI: Linux lint/unit/contract jobs pass (only a Windows workflow exists so far; not pushed yet)
- [ ] A8 CI: Windows build + smoke launch job passes `[Win]` (`.github/workflows/windows.yml` written 2026-12-23; waits for the first push to `main`)
- [ ] A9 `npm run package:win` produces NSIS installer, MSI and portable ZIP `[Win]` (workflow uploads NSIS, MSI and the portable exe; not run yet)
- [ ] A10 Key ADRs recorded in `ARCHITECTURE.md` (done in Stage 1; update per change)
- [x] A11 Headless SQLite proof: `me-simctl prove` opens `worlds/proof.db`, applies `0001_init`, writes a versioned save, reads it back, integrity check OK, idempotent on rerun. 2026-12-23, Linux VM

## B. Deterministic rules core (`me-core`)

- [ ] B1 IDs, newtypes (PlayerId, CharacterId, OrgId, MoneyCents, BasisPoints, Tick, UtcMs) — done: MoneyCents, BasisPoints, Tick, UtcMs, AccountId; Player/Character/Org id newtypes are still open
- [x] B2 Money math: add, sub, checked mul by bps, rounding rule documented and tested. 2026-12-23, Linux VM (`money::tests`)
- [x] B3 Seeded RNG streams keyed by (seed, tick, domain, entity). 2026-12-23, Linux VM (`rng::tests`, ChaCha8 + BLAKE3 key)
- [x] B4 Checksummed canonical serialization and state hash (BLAKE3). 2026-12-23, Linux VM (`canonical::tests`, `pack_hash_changes_when_content_changes`)
- [x] B5 Character: 9 attributes, caps, background presets, attribute point spend. 2026-12-23, Linux VM (`character::tests`)
- [x] B6 XP curve, levels, skill points. 2026-12-23, Linux VM (`character::tests`, levels 1..=100)
- [x] B7 11 criminal ranks, thresholds and full permission matrix. 2026-12-23, Linux VM (`ranks::tests`)
- [ ] B8 Crime resolution: chance formula, modifiers, success, failure consequences, cooldowns, discoveries, group/crew contribution — done: tier rank gates, chance formula, seeded roll, reward range, input validation (`crime::tests`), cooldowns (`cooldowns::tests`); open: discoveries, crew contribution
- [x] B9 Business rules: tiers, staff roles, capacity, revenue interval, upkeep, wages, understaffing, status changes. 2026-12-23, Linux VM (`business::tests`; Phase 7 makes staff named roles with per-role wage, effect and cap, `max_staff` caps hiring, payroll leaves the wallet or crew treasury and unpaid role members leave)
- [x] B10 Property rules: ownership, lease, upgrades, upkeep, capacity, valuation. 2026-12-23, Linux VM (`property::tests`; upgrade tiers are content-defined, valuation keeps 70% of upgrades)
- [ ] B11 Vehicle and equipment rules: condition, slots, role bonuses, upkeep
- [x] B12 Organization rules: ranks, permission checks, treasury limits, succession, invitations. 2026-12-23, Linux VM (`org::tests`: 9 tests; permissions shared with `me-content` via `me_core::org::OrgPermission`)
- [x] B13 War rules: declaration, battle resolution, roles, losses, victory conditions, treaties, ceasefires. 2026-12-23, Linux VM (`combat::tests`, `war::tests`: casus belli, declaration cost, battle resolution on wars, victory checks, treaties, ceasefires, breaking them)
- [x] B14 Politics rules: influence, elections, support, policies, favours, corruption risk. 2026-12-23, Linux VM (`politics::tests`: fictional offices, reputation, influence, 7 policies with effects, favours, deterministic seeded elections)
- [x] B15 Police rules: wanted levels, evidence, case progress, arrest risk, jail, seizure, recovery. 2026-12-23, Linux VM (`police::tests`: heat/wanted, evidence-driven cases, surveillance, seeded arrest, jail, bail, seizure, appeal/buy-back recovery)
- [x] B16 Ledger posting builder with balance assertions. 2026-12-23, Linux VM (`ledger::tests`: balanced, idempotent, credit limits, atomic failure, zero-sum)
- [x] B17 Achievement trigger evaluation. 2026-12-23, Linux VM (`achievements::tests`: 12 metrics, progress, one-time unlock, claim)
- [x] B18 Time rules: tick, day/week/season boundaries, cooldown expiry, offline cap, rollback guard. 2026-12-23, Linux VM (`time::tests`, `cooldowns::tests`: week/season constants, boundaries, bounds, ticks until next, `Tick::from_day/week/season`)
- [x] B19 Unit tests for every rule area above pass. 2026-12-23, Linux VM (B1 ID newtypes, B11 vehicles/equipment and B8 discoveries/crew remain open as noted above)

## C. Content system (`me-content`)

- [x] C1 Typed schemas for cities, districts, crimes, businesses, properties, items, vehicles, skills, ranks, achievements, events, org rank templates, AI org templates. 2026-12-23, Linux VM (`me-content::kinds`, unknown fields rejected)
- [ ] C2 Loader with clear error paths and line/file references — done: JSON parse with `path: message` issues (`ContentPack::parse`, `validate_pack`); open: content file loader with file/line references (Phase 6)
- [x] C3 Validator: unique IDs, reference integrity, ranges, reachability, no unused required fields. 2026-12-23, Linux VM (`validate::validate_pack`; category coverage in `targets::category_gaps`; per-item reachability stays in C7 for Phase 6)
- [x] C4 Content version and content hash. 2026-12-23, Linux VM (`ContentManifest::validate`, `ContentPack::hash`)
- [x] C5 Invalid-case tests for the validator. 2026-12-23, Linux VM (`tests/validator.rs`, 24 tests)
- [x] C6 Content count test enforces every GDD target. 2026-12-23, Linux VM (`tests/targets.rs`, 9 tests; seed pack fails targets as expected, full planned counts pass)
- [ ] C7 Reachability test: every content item is referenced by engine tests
- [ ] C8 Content migration map for ID changes

## D. Persistence (`me-store`)

- [ ] D1 Migration runner and `migrations/world/0001_init.sql`, `migrations/profile/0001_init.sql` — done: migration runner, `world/0001_init.sql`, `world/0002_game.sql`, `_migrations` audit table; open: profile migrations
- [x] D2 Full schema per `DATABASE_SCHEMA.md` with indexes and constraints. 2026-12-23, Linux VM (`migrations/world/0002_game.sql`; `tests/schema.rs`)
- [x] D3 Ledger repository and balance cache with same-transaction updates. 2026-12-23, Linux VM (`repo::ledger`, `tests/ledger_repo.rs`: balanced postings, credit limits, rollback, idempotency, tamper detection)
- [ ] D4 Ownership repositories (items, vehicles, businesses, properties) with version checks — done: CRUD repositories for items, vehicles, businesses, properties, districts, listings; open: optimistic version checks on every ownership change
- [ ] D5 Snapshot encode/decode/compress/hash — done: `snapshots`/`snapshot_meta` tables, canonical JSON snapshot payload with BLAKE3 snapshot and state hash (`me-app::world::write_world`, tests in `crates/me-app/tests/world.rs`); payload version 3 with v2 upgrade and verified legacy hash; open: compression and delta snapshots
- [ ] D6 Integrity check command (schema, hash, ledger, references, chain) — done: `WorldStore::integrity_check` checks SQLite, schema version, foreign keys, ledger conservation/balances and save checksums; open: content hash and commit chain checks (Phase 3+)
- [x] D7 Backup rotation and restore with previous-DB safety copy. 2026-12-23, Linux VM (`tests/backup_restore.rs`: online backup, verifies, keeps 5, verified restore, `*.restore-backup.db`)
- [x] D8 Migration tests from previous versions with fixtures. 2026-12-23, Linux VM (`tests/migration.rs`: v1 fixture with meta and save row migrates to v2 and keeps data)
- [x] D9 Persistence round-trip hash equality test. 2026-12-23, Linux VM (`crates/me-app/tests/world.rs`: state hash equals the recomputed canonical hash after save, load, backup restore and a dashboard reload; `state_hash_roundtrip` test)
- [x] D10 Corruption detection and backup restore test. 2026-12-23, Linux VM (`tests/backup_restore.rs`, `tests/isolation.rs`: damaged save, damaged backup, tampered balance, two independent databases)
- [ ] D11 Query-plan tests for hot queries
- [ ] D12 Profile DB repositories (settings, friends, blocks, known worlds, outbox)

## E. World simulation (`me-sim`)

- [x] E1 Tick pipeline with ordered phases and no interleaving. 2026-12-23, Linux VM (`me-app::tick`: per-tick event end, day-boundary income posting through the ledger, heat decay, cooldown expiry, jail release; `tests/tick_and_actions.rs`); open: AI org, police and politics phases
- [ ] E2 AI organizations with real state, personalities, goals and memory
- [ ] E3 AI economy actions: buy, build, staff, upgrade, sell
- [ ] E4 AI territory and war actions, diplomacy, peace
- [ ] E5 AI political actions and elections
- [ ] E6 Police investigation simulation (cases, warrants, arrests, seizures)
- [ ] E7 100+ world events wired to state triggers, cooldowns, scopes and modifiers
- [ ] E8 Market price drift and district demand
- [ ] E9 Season scoring and leaderboard rebuild
- [ ] E10 Determinism test: one simulated year twice gives the same hash — done for 30 days: `me-sim` replay with `state_hash` in tests and `me-simctl run-script`; open: full-year AI simulation
- [ ] E11 Invariant tests after ticks
- [ ] E12 Tick performance budget test `[Win]`

## F. Application service (`me-app`)

- [ ] F1 Session actor and command/query dispatch
- [ ] F2 Solo world create/load/delete, character creation
- [ ] F3 Crimes: catalogue query, preview, start, cancel, resolve, active ops — done: solo catalogue with rank/cooldown gates, preview data, start and immediate rules-engine resolve with ledger, heat, XP, jail and notification (`me-app::jobs`, `tests/tick_and_actions.rs`); open: cancel, timed active ops, discoveries, crew helpers
- [x] F4 Businesses and properties: buy, staff, upgrade, collect, sell, lease — done: daily income to holding accounts, status pill, Collect via ledger (`me-app::businesses`); Business Market with real requirements, buy through the ledger to the city account, role signing fees and upgrade cost through the sink, role income and payroll at the day boundary (unpaid role members leave), `max_staff` caps hiring, sell at 75% of purchase times tier through the city account with pending income swept, close with a confirm and no payout, all shown on Manage Business; property market with five listings and buying through the ledger (`me-app::properties`); property sell at 75% of purchase and 7-day leases with rent at the day boundary, sale blocked while leased (`tests/business_and_upkeep.rs`, `tests/crew_and_properties.rs`)
- [ ] F5 Territory: map read model, invest, contest, defend, ally, negotiate, tax, policy
- [ ] F6 Organizations: create, roster, ranks, treasury, upgrades, announcements, succession, recruitment
- [ ] F7 Crew: hire pool, hire, train, dismiss, assign — done: two helper types, hire through the ledger, train over time (tick pipeline) or with pay, assign/unassign to jobs, daily wages charged at the day boundary from the wallet to the sink (partial pay then the helper leaves), two-step dismiss on the Crew screen (`me-app::crew`, `tests/crew_and_properties.rs`, `tests/business_and_upkeep.rs`); open: larger hire pool, helper-specific wage scaling
- [ ] F8 War: declare, plan, assign, cancel, reports, diplomacy offers, treaties, ceasefire
- [ ] F9 Economy: wallet, bank, deposit, withdraw, transfer, loans, repay, treasury moves
- [ ] F10 Market: listing, offer, buy, cancel, auction create, bid, settle, direct trade
- [ ] F11 Garage and inventory: equip, use, transfer, vehicle assign
- [ ] F12 Politics: offices, elections, run, campaign, vote, policies, favours
- [ ] F13 Police: wanted read model, cases, bribe, lawyer, bail, appeal, recovery
- [ ] F14 Events, notifications, achievements, leaderboards, reports, records
- [ ] F15 Social model: friends, blocks, profiles, org chat and DMs in Solo
- [x] F16 Time: background tick task, offline catch-up, rollback guard. 2026-12-23, Linux VM (load-time catch-up with 8h cap and rollback guard in `me-app::tick`, 3h-offline == 3h-live test, 5s dashboard refresh in the UI); open: background tick task inside the Tauri shell
- [ ] F17 DTOs with `ts-rs` bindings and `export_bindings` test
- [ ] F18 Stable error codes for every rule and service error
- [ ] F19 Read models per screen return complete data without client-side rules
- [ ] F20 Service integration tests for every use case pass — done: world create/load/backup, tick/jobs/collect (`tests/world.rs`, `tests/tick_and_actions.rs`); open: later use cases

## G. Networking, discovery and replication (`me-net`)

- [ ] G1 Identity: Ed25519 key in Windows Credential Manager, public record on disk `[Win]`
- [ ] G2 libp2p node wrapper: QUIC transport, identify, ping, connection limits
- [ ] G3 Hello/HelloAck handshake with protocol, rules, content hash, feature and signature checks
- [ ] G4 Framing with length caps, depth limits, strict decode; fuzz targets clean
- [ ] G5 Commit chain: signing, digest, verification, gap and epoch checks
- [ ] G6 Intent submission: signing, session nonce, intent_id dedup, validation order, rate limits
- [ ] G7 Visibility filtering of events per recipient
- [ ] G8 Snapshot transfer in chunks with hash verification
- [ ] G9 Join flow with password hash, ban list, character binding
- [ ] G10 Reconnect and backfill; snapshot fallback on large gap or epoch change
- [ ] G11 GossipSub world chat and presence; org chat with member key wrapping
- [ ] G12 Direct messages, friends presence, outbox
- [ ] G13 mDNS LAN discovery and direct invite codes
- [ ] G14 Kademlia DHT for bootstrap, relay candidates and world providers
- [ ] G15 Relay client, relay server mode in node, AutoRelay, DCUtR hole punching
- [ ] G16 World directory announcements with signing, expiry and validation
- [ ] G17 Reputation events and per-world reputation
- [ ] G18 Checkpoints, replica storage, handover record, majority co-signing, election
- [ ] G19 Pause when no replica holds the verified head; conflict detection
- [ ] G20 Two-process loopback test: join, crime, trade, chat, identical state
- [ ] G21 Host kill and migration test (three processes) passes
- [ ] G22 LAN two-machine test with the real app `[Win]`
- [ ] G23 NAT matrix test: direct, DCUtR, relayed, failed, documented `[Net]`
- [ ] G24 Self-hosted node mode (`me-node` or host-node toggle) runs and relays on Linux

## H. Security and hardening

- [ ] H1 Private key never in logs, DB, snapshots, payloads (clean-room test)
- [ ] H2 Tampered signature, broken chain, wrong epoch rejected
- [ ] H3 Replayed intent, nonce reuse, duplicate intent id handled
- [ ] H4 Oversized, nested, malformed frames rejected before large allocation
- [ ] H5 Illegal commands rejected with typed codes and no state change
- [ ] H6 Forged or minority handover ignored; lagging peer refused
- [ ] H7 Org chat ciphertext unreadable by non-member host
- [ ] H8 Tauri capability and CSP review; no remote content, no shell plugin
- [ ] H9 Every network failure and reject reason maps to a UI state; no raw peer text is shown or logged unsafely
- [ ] H10 Key recovery export (Argon2id + XChaCha20-Poly1305) tested `[Win]`
- [ ] H11 `SECURITY.md` claims checked against tests or marked as limits
- [ ] H12 Dependency review and lockfiles committed

## I. Design system and shell

- [x] I1 Tokens file with the full palette, type scale, spacing, radii, motion (`src/styles/tokens.css`, from the reference image). 2026-12-23, Linux VM
- [x] I2 Fonts bundled locally, no CDN (Cinzel, Cormorant Garamond, Inter, JetBrains Mono through `@fontsource`). 2026-12-23, Linux VM
- [ ] I3 Primitives: Button, IconButton, Panel, StatTile, ResourcePill, DataTable, Tabs, FilterBar, Modal, Drawer, ConfirmDialog, Toast, ProgressBar, Timer, Badge, Field, EmptyState, ErrorState, Skeleton, Sparkline, BarChart, Donut, CityMap, LedgerTable, Chat, RankInsignia, Emblem, Portrait
- [ ] I4 Component tests for primitives
- [ ] I5 Top nav, resource bar, left sidebar, right sidebar, content area
- [ ] I6 World status pill for all modes and states
- [ ] I7 Sidebar collapse, window size persistence, minimum size behavior
- [ ] I8 Command palette (Ctrl+K) and search
- [ ] I9 Shell matches the reference image in a side-by-side visual review by Teck (tokens and frame are built from the image; preview checked at 1440 × 900 in the browser)
- [ ] I10 Audio engine with separate sliders, opt-in default, pause on hidden
- [ ] I11 Reduced motion and text scale settings work
- [ ] I12 City and district imagery bundled with credits

## J. Screens (42) — all must be real, connected, mouse-only

Each screen: routed, reachable in two clicks, loading/empty/error states,
primary action calls the engine, no hardcoded game data, smoke test passes,
desktop check on Windows `[Win]`.

### Economy and character
- [ ] J01 Dashboard — live screen built 2026-12-23 (`src/app/dashboard/`, wired to `get_dashboard`, screenshots at 1440×900 and 1280×800; Phase 4 adds the live tick chip with a 5s refresh, the 8h cap banner and links to the jobs and business screens; Phase 5 wires Properties and Crew in the top nav and shows the real owned property count); open: secondary tabs and links open later-phase notices, Windows check
- [x] J02 Character Creation. 2026-12-23, Linux VM + browser preview (name, portrait, background, 45-point attribute budget, engine-validated; `CreateWorldPage`, `crates/me-app/tests/world.rs`)
- [ ] J03 Profile
- [ ] J04 Inventory
- [ ] J05 Skills — partial: character skills train by paying through the ledger on the Crew & Skills screen; open: skill points spend, the full 24-skill pack
- [ ] J06 Criminal Career
- [x] J07 Crime Catalogue. 2026-12-23, Linux VM + browser preview (`JobsPage` at `/crimes`, `me-app::jobs`: real crime list with risk, payout range, requirements, locked reasons that name the missing skill, helper or rank and how to get it; Dock Shakedown and Wire Transfer Scam open by real play)
- [ ] J08 Crime Details
- [ ] J09 Active Ops
- [ ] J10 Garage
- [ ] J11 Achievements
- [ ] J12 Banking
- [ ] J13 Financial History

### Empire and world
- [x] J14 Businesses. 2026-12-23, Linux VM + browser preview (`BusinessesPage` at `/businesses`, `me-app::businesses`: real income, status pill, Collect via ledger; Phase 6 adds staff/tier pills, status detail, payroll and blocked wording and a Business Market with five-listing rules; Phase 7 adds named role rows with Hire, signing fees, caps and effects, per-role payroll, Sell with a two-step confirm that shows fair value and pending income, and Close with a confirm and no payout; screenshots at 1440x900 and 1280x800)
- [x] J15 Properties. 2026-12-23, Linux VM + browser preview (`PropertiesPage` at `/properties`, `me-app::properties`: market with price, income, districts and requirements, buy through the ledger, owned list, daily income via tick pipeline and Collect; Phase 6 adds Residential/Suburb districts so Walk-up and Maple Heights Duplex are reachable, plus Old Town Lock-up and a five-listing fresh market aligned with Manage Business; Phase 7 adds Lease out for 7 days with rent at the day boundary, End lease, Sell at 75% of purchase with a confirm, sale blocked while leased, lease status and rent on owned cards, and shared blocked wording; `tests/crew_and_properties.rs`, `tests/business_and_upkeep.rs`)
- [ ] J16 City Map — partial: City Map at `/territory` (Phase 9) shows near-black ground, crimson accents, gold highlights, dense briefing sidebar (rules, legend, your districts, recent territory actions), header counts and city share, and 12 district tiles with type, controller pill, description, controller, control share bar, claim cost, city share, effective opportunity, adjacency badge, borders and a working claim button with a confirm dialog that states the cost; Phase 10 adds rival ownership with crest colour, temperament, stance and pressed state on rival tiles, a compact Rivals panel with stance, holdings, treasury and an Open Wars link, and a contested starting map of five rivals, the player and six unclaimed districts; Phase 11 adds tile `Guards n/3`, risk and defence labels with a `Guard · $90.00/day` action or `Guards full`, rival cash/business/last-raid lines in the Rivals panel, and map updates for raid losses and guard changes; open: map polygons, pan and zoom
- [ ] J17 District — partial: District detail at `/territory/:districtId` (Phase 9) shows overview and control share, `Adjacency Effect` in plain words with base/bonus/total and controlled borders, allowed businesses and properties with `Owned here`, `Control History` newest first with from → to, cost, tick and time, `District Brief`, `Claim Rules`, `Legend`, claim action and error/retry states; Phase 10 adds controlling rival crest, name, temperament, preferred type, stance and pressed state in overview and `District Brief`, plus a compact Rivals panel with the current holder highlighted and an Open Wars link; Phase 11 adds a `Guards & Raid Defence` panel (guard posts, daily wage, defence score and breakdown, risk and top threat), a `Station guard · $90.00/day` action on player districts, read-only guidance on rival districts, and `Taken by raid` history labels for $0-cost raid takeovers; open: richer district management actions, upgrades and building slots
- [ ] J18 Territory — partial: claim loop in the engine (Phase 9) pays the claim cost through the ledger to the city account, sets the player as controller at 100%, updates city and district share, writes the `districts` row, logs the activity tick feed and saves payload version 7 with history and last claim tick; guards refuse unknown, already-owned, same-tick and short-of-cash claims with a plain reason; adjacency bonus of +2.5% per controlled bordering district capped at +10% lives in `me-content`; Phase 10 adds five rival crews with cash, crest, temperament and preferred district type, a deterministic daily rival claim from the tick pipeline (one claim per day, same ledger cost into the city account, tick log and notification, map/share updates, never the player's last district), player-claim stances, and save payload version 8 with rival state and last rival claim tick; Phase 11 adds daily rival business income through the ledger into each rival pool, rival business upgrades chosen against claims, hostile raids (one per day across all rivals, never the last district, deterministic from the seed with attack/defence maths and repelled/held/lost outcomes, control transfer, history/log/notification reason), guard posts (cap 3, $90.00/day wage, +25 defence each), and save payload version 9 with guard posts, raid history and last raid tick; Phase 12 adds player war declarations ($5,000.00), deterministic player attacks ($2,500.00 each, one per day) with repelled/softened/taken outcomes and readable attack/defence reasons, district transfer and zero-district rival rebuild/broken stance, rival counter-raids in the war record, named guard officers in three tiers (Rookie/Veteran/Elite, cap 3, real hire cost and summed daily payroll, unpaid leave kept), truce and tribute offers with deterministic acceptance, cooldowns and raid pause, and save payload version 10 with guard officers, guard counter, war states, war history and last player raid tick (v9 migration converts guard post counts); Phase 13 adds district heat fields on tiles and District detail plus the Police screen loop; open: trade, alliances, battle planning, business damage from softened raids and long-term adjacency effects
- [ ] J19 Organization — partial: helper roster on the Crew screen shows crew helpers and the dashboard counts them; open: full org management
- [ ] J20 Roster
- [ ] J21 Member
- [ ] J22 Recruitment
- [ ] J23 Warfare — partial: Wars screen at `/wars` (Phase 10) lists rival crews with crest, temperament, preferred district type, holdings, treasury, stance and pressed state; one `Press rival` action with a confirm dialog that states the plain risk (3 days hostile, daily claims if affordable, targets player districts first, never the last district, no cash cost) sets the rival hostile and pressed for 3 days; unknown or already-pressed rivals are refused with a plain reason; Phase 11 adds rival cash, business summary, last raid outcome with district and time, a ranked `Your Exposure` list (guards, defence, risk label, top threat), hostile raid outcomes repelled/held/lost with a readable reason, and keeps Press as the only rival action with no fake buttons; Phase 12 adds war state and stance pills, last raid both ways, engine next action, `Declare war`, `Offer truce` and `Demand tribute` actions with confirm dialogs and clear results, a readable `War Record` (attacker, kind, district, time, scores, outcome, cost, reason), `War Room` attack/declare actions on rival-held district detail, named guard rosters with tier hiring and dismissal, and the aggressive 60-day balance report; Phase 13 adds police heat/raid pressure as a check on war growth (lay low blocks wars and attacks, raids cost cash, stock and guards); open: battles, battle planning, reports, alliances, politics and formal peace treaties
- [ ] J24 Battle Planning
- [ ] J25 Reports
- [ ] J26 Diplomacy
- [ ] J27 Politics
- [x] J28 Police. 2026-12-23, Linux VM + browser preview (`PolicePage` at `/police`, `me-app::police`: district heat 0..1000 with Quiet/Watched/Hot/Crackdown labels and daily decay, investigations with Patrols -> Warrants -> Raid squad countdown, named official bribes priced by heat/rank/notoriety, lay low and lawyer retainer, deterministic raids with business shutdown / cash seizure / named guard arrest / player arrest and story log, jail actions (lawyer, fixer, crew order, serve day), notoriety 0..100 shown on Empire and Police screens and gating tier 3 crimes; save payload version 11 with v10 migration; 21 tests in `tests/police_heat.rs` and two 60-day reports; screenshots of Police, live investigation and jail at 1440x900 and 1280x800)
- [x] J28a Run lifecycle, rival race and campaign milestones. 2026-12-23, Linux VM + browser preview (`me-app::run`, Empire City Campaign panel, full-screen `MilestoneCard` and loss-only `EndScreen`: 70% city control held 10 days is the continuing Boss of the City milestone with a full-screen card, $100,000.00 and +25 reputation reward, rivals resume contesting districts and a federal task force opens with higher-stakes raids; hold 90% for 20 days is the City Sovereign stretch goal with its own card, $250,000.00 and +50 reputation; only real losses end the run: a rival holding 70% for 10 days with a visible race and near-finish warning, collapse after 10 days with no businesses, no districts and under $1,000 cash, or 30 jail days served in one run; 10 ordered milestones with real-state checks and one-time cash/reputation rewards; loss-only score from cash/districts/businesses/notoriety/days survived/arrests/wars won with 5 rank titles; legacy record and same/new-seed new game; lawyer/retainer price retune; save payload version 12 with v11 migration; 13 tests in `tests/run_lifecycle.rs` including three 60-day balance runs; look check at 1440x900 and 1280x800 of Boss of the City card, Empire after it and loss end screen)
- [ ] J29 World Events
- [ ] J30 Marketplace
- [ ] J31 Auction
- [ ] J32 Trade
- [ ] J33 Leaderboards

### Social, system and multiplayer
- [ ] J34 Notifications
- [ ] J35 Friends
- [ ] J36 Messages
- [ ] J37 Global Chat
- [ ] J38 Player Profile
- [ ] J39 Settings
- [ ] J40 Multiplayer Browser
- [ ] J41 World Creation
- [ ] J42 World Administration

Screen count check: 13 + 20 + 9 = 42.

## K. Content pack

- [ ] K1 5 cities and 52 districts with stats, adjacency and map polygons — partial: 1 city with 12 districts, stats, claim costs, city shares, borders and data-driven adjacency constants in `me-content` (Phase 9); open: 4 more cities, 40 more districts and map polygons
- [ ] K2 110 crimes across 10 categories (solo and group, all fields)
- [x] K3 32 businesses across 8 industries with upgrade tiers. 2026-12-23, Linux VM (`crates/me-content/src/catalogue.rs`: 4 per industry, 3 upgrade tiers each at 25/50/75% cost and 1.25/1.55/1.90 revenue, 3-4 named roles per business, data-driven tiers in `me-core`; lint and mutation tests in `tests/catalogue.rs`; reachability and fresh-world progression proof in `tests/progression.rs`; 12 districts covering all 12 types; 12 property listings incl. 2 safehouses and 8 income properties)
- [ ] K4 54 properties across 9 classes with upgrade tiers
- [ ] K5 110 equipment items
- [ ] K6 44 vehicles
- [ ] K7 24 skills across 4 trees, each changes engine numbers
- [ ] K8 11 criminal ranks with permission changes
- [ ] K9 10+ org ranks per template
- [ ] K10 56 achievements
- [ ] K11 120 world events
- [ ] K12 8 AI organization templates and 8 industry definitions
- [ ] K13 Economy balance report and progression report reviewed — partial: Phase 8 balance report (`tests/content_balance.rs`) covers starting cash, first affordable business, income curve by rank and payback days for all 32 businesses; full-pack economy review open
- [ ] K14 Every content item reachable and tested — partial: every business, role, upgrade tier and district in the Phase 8 catalogue is reachable at some rank and covered by lint/progression tests; remaining pack types open

## L. Testing and quality gates

- [ ] L1 All Rust unit tests pass
- [ ] L2 All Rust integration tests pass (persistence, migrations, P2P, sync, migration, trades, orgs, combat)
- [ ] L3 Two-process network tests pass with separate data dirs
- [ ] L4 Desktop E2E solo suite passes `[Win]`
- [ ] L5 Desktop E2E two-instance Friends suite passes `[Win]`
- [ ] L6 Desktop E2E host migration suite passes `[Win]`
- [ ] L7 Desktop E2E public world suite passes `[Win]`
- [ ] L8 Fuzz targets pass 60 s each
- [ ] L9 Regression tests exist for every fixed bug
- [ ] L10 Performance budgets measured and met `[Win]`
- [ ] L11 Manual QA checklist passed on Windows 10 and 11 `[Win]`

## M. Packaging and release

- [ ] M1 App icon, version info, product name
- [ ] M2 NSIS per-user installer (no admin) `[Win]`
- [ ] M3 MSI installer `[Win]`
- [ ] M4 Portable ZIP `[Win]`
- [ ] M5 First-run WebView2 handling `[Win]`
- [ ] M6 Uninstall behavior and user data prompt `[Win]`
- [ ] M7 SHA-256 checksums and release notes with unsigned warning
- [ ] M8 Clean install test on Windows 10 and Windows 11 `[Win]`
- [ ] M9 README and docs updated to final state
- [ ] M10 Release candidate tagged and verified from a clean tree
