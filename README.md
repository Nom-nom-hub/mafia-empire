# MAFIA EMPIRE

A Windows desktop, peer-to-peer mafia strategy MMORPG. You do not walk a
character. You run a criminal operation through a strategic, mouse-driven
interface: crime, businesses, property, territory, crew, organizations,
warfare, politics, police and a player marketplace.

Owner: Teck.

## Current status: Phase 1 rules complete, Phase 2 storage done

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

| Check | Result on 2026-12-23 (Linux cloud workspace) |
| --- | --- |
| `cargo fmt --all --check` | Pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | Pass |
| `cargo test --workspace` | Pass: 247 tests (me-core 154, me-content 40, me-store 31, me-net 9, me-sim 9, me-app 4) |
| `me-simctl prove` | Pass: schema version 2, save round-trip and integrity OK |
| `me-simctl run-script --seed 7` | Pass: 43,200 ticks, hash `d4ab7a23...c88f2`, ledger total 0, stable on rerun |
| `npm run typecheck` (tsc strict) | Pass (front end unchanged) |
| `npm run lint` (ESLint 10 + typescript-eslint + react-hooks) | Pass |
| `npm run test` (Vitest) | Pass: 10 tests |
| `npm run build` (Vite production) | Pass |
| Windows CI run, Windows installer, Tauri window | Not run yet: the workflow waits for the first push to `main` |

## Commands

```
# Rust workspace (any OS; needs rustup, toolchain pinned by rust-toolchain.toml)
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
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
`me-content` from Phase 6.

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
