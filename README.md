# MAFIA EMPIRE

A Windows desktop, peer-to-peer mafia strategy MMORPG. You do not walk a
character. You run a criminal operation through a strategic, mouse-driven
interface: crime, businesses, property, territory, crew, organizations,
warfare, politics, police and a player marketplace.

Owner: Teck.

## Current status: Phase 0 — repository scaffold and verified toolchain

Stage 1 delivered the documents. The reference image ("Neon Mafia Empire
Command Center.png") was then received and applied to the design tokens and the
shell. Phase 0 is built and verified on the Linux cloud workspace:

- Six-crate Rust workspace (`me-core`, `me-content`, `me-sim`, `me-store`,
  `me-net`, `me-app`) with the `me-simctl` dev binary in `me-app`.
- `me-store`: SQLite via `rusqlite`, migration runner and `0001_init.sql`,
  versioned save envelope with a BLAKE3 checksum, integrity check.
- `me-app` + `me-simctl prove`: opens `<dir>/worlds/proof.db`, applies the
  migration, writes a versioned save, reads it back and checks integrity.
- Tauri 2 shell in `src-tauri/` (outside the root workspace) with the commands
  `app_version`, `app_health`, `sqlite_proof`; a React + TypeScript + Tailwind
  front end in `src/` whose first screen is the System check page.

| Check | Result on 2026-12-23 (Linux cloud workspace) |
| --- | --- |
| `cargo fmt --all --check` | Pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | Pass |
| `cargo test --workspace` | Pass: 53 tests |
| `me-simctl prove` | Pass: SQLite migrated, save round-trip and integrity OK |
| `npm run typecheck` (tsc strict) | Pass |
| `npm run lint` (ESLint 10 + typescript-eslint + react-hooks) | Pass |
| `npm run test` (Vitest) | Pass: 10 tests |
| `npm run build` (Vite production) | Pass |
| Tauri shell `cargo check` (Linux) | Fails: `glib-2.0` / WebKitGTK dev libraries are not installed in this VM |
| Tauri window, Windows installer, desktop E2E | Not run: needs a Windows 10/11 machine |

Game features do not exist yet. The checklist in
[docs/IMPLEMENTATION_CHECKLIST.md](docs/IMPLEMENTATION_CHECKLIST.md) shows what is
done. The next stage is Phase 1 in [docs/ROADMAP.md](docs/ROADMAP.md): the
deterministic rules core.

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

Directories under `src/`, `src-tauri/` and `crates/` do not exist yet. Phase 0
creates them with a verified build.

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
