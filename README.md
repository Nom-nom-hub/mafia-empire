# MAFIA EMPIRE

A Windows desktop, peer-to-peer mafia strategy MMORPG. You do not walk a
character. You run a criminal operation through a strategic, mouse-driven
interface: crime, businesses, property, territory, crew, organizations,
warfare, politics, police and a player marketplace.

Owner: Teck.

## Current status: Phase 1 — deterministic rules core and content schema

Phase 0 delivered the documents, the six-crate workspace, the SQLite storage
proof, the Tauri 2 shell and the React front end (commit `8050077`).

Phase 1 adds the pure rules core and the content system, with no UI work:

- `me-core` (pure, no I/O, no clock, no threads, no floats; enforced by the
  source guard test):
  - `ranks`: 11 criminal ranks, XP thresholds and the permission matrix.
  - `character`: 9 attributes, 5 backgrounds, attribute point spend, XP curve
    and levels (1..=100), skill and attribute points.
  - `crime`: crime tiers 1..=5 with rank gates, integer success-chance formula
    clamped to 5%..95%, seeded roll, bounded reward roll.
  - `rng`: ChaCha8 streams keyed by BLAKE3 of (world seed, tick, domain,
    entity id).
  - `business`: tier multipliers, staffing, demand, upkeep, wages, net income
    (can be negative), understaffed/raided/closed/for-sale status.
  - `property`: 9 classes, daily upkeep, valuation, ownership (personal,
    organization, lease, city), transfer/lease/seize rules.
  - `territory`: influence gain cut by security, contest shift by force
    ratio, controller rule (50% and a strict lead), district output.
  - `combat`: battle scores with role, intelligence and district bonuses,
    seeded swings, tie goes to the defender, bounded loss shares.
  - `ledger`: double-entry ledger over integer cents, idempotency keys,
    credit limits, atomic failure, zero-sum balances.
  - `time`: `WorldClock` with 60-second ticks, 8-hour offline cap, dropped
    time reported and never credited later, clock rollback freeze.
- `me-content`: typed, field-checked schemas for cities, districts, crimes,
  businesses, properties, items, vehicles, skills, achievements, events,
  organization rank templates and AI organization templates; a validator that
  reports every issue with its field path; brief count targets and category
  coverage checks; a small seed pack (`fixture::seed_pack`) for tests. The
  full catalogue is Phase 6.
- `.github/workflows/windows.yml`: one `windows-latest` job (Rust 1.100.1 MSVC,
  Node 24, fmt, clippy, tests, front-end checks, Tauri bundle, installer and
  portable exe artifacts, cargo and npm caches). It has not run yet.

| Check | Result on 2026-12-23 (Linux cloud workspace) |
| --- | --- |
| `cargo fmt --all --check` | Pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | Pass |
| `cargo test --workspace` | Pass: 167 tests (me-core 97, me-content 40, me-store 12, me-net 9, me-sim 5, me-app 4) |
| `me-simctl prove` | Pass: SQLite migrated, save round-trip and integrity OK |
| `npm run typecheck` (tsc strict) | Pass (front end unchanged in Phase 1) |
| `npm run lint` (ESLint 10 + typescript-eslint + react-hooks) | Pass |
| `npm run test` (Vitest) | Pass: 10 tests |
| `npm run build` (Vite production) | Pass |
| Windows CI run, Windows installer, Tauri window | Not run yet: the workflow waits for the first push to `main` |

Phase 1 still has open items from the roadmap before Phase 2: politics,
police heat, organization ranks/treasury rules, war rules beyond the combat
core, achievement triggers, cooldown and day/week helpers, and the
`me-simctl run-script` replay hash. The checklist in
[docs/IMPLEMENTATION_CHECKLIST.md](docs/IMPLEMENTATION_CHECKLIST.md) shows what
is done and what is open.

## Commands

```
# Rust workspace (any OS; needs rustup, toolchain pinned by rust-toolchain.toml)
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p me-app --bin me-simctl -- prove --data-dir ./data
cargo run -p me-app --bin me-simctl -- version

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
