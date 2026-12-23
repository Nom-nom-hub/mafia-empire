# Architecture

Status: Stage 1 baseline. This document is the contract for how MAFIA EMPIRE is
built. Changes need a new entry in the ADR log at the bottom.

## 1. Goals and constraints

| Goal | Consequence |
| --- | --- |
| Windows 10/11 desktop, Tauri 2, React + TS, Rust, SQLite, libp2p QUIC | One app binary; no server tier |
| No paid infrastructure, no central account, auth, database or game state | The engine is authority in Solo, the host peer is authority in multiplayer |
| Peer-to-peer from the start | Game rules never assume a central coordinator or global wall clock |
| Deterministic simulation where practical | Pure rules core, seeded RNG, integer money, UTC time, ordered collections |
| One codebase, three world modes | Solo, Friends/Private and Public Community share one rules engine and one state model |
| 42 real screens, no dead UI | Every screen calls the application service; the UI keeps no game rules |
| Honest security | Host trust and modified-client limits are documented, not hidden |
| Two coding agents | Clean crate and folder ownership, typed IPC contract, no shared files |

Non-goals: a 3D world, character movement, real-time twitch combat, global
anticheat guarantees, paid hosting, auto-update servers.

## 2. System context

```
+---------------------------------------------------------------+
|  Mafia Empire desktop app (Tauri 2, Windows 10/11)            |
|                                                               |
|  React + TS UI  --(Tauri IPC, typed DTOs)-->  Tauri shell     |
|  src/                                         src-tauri/      |
|                                                   |           |
|                                  +----------------v--------+  |
|                                  |  me-app application svc |  |
|                                  +----+------+------+------+  |
|                                       |      |      |         |
|                       +---------------+      |      +------+  |
|                       v                      v             v  |
|                  +---------+           +-----------+   +--------+
|                  | me-core |           |  me-sim   |   | me-net |
|                  | me-     |           | world sim |   | libp2p |
|                  | content |           +-----+-----+   +---+----+
|                  +----+----+                 |             |
|                       |                      v             v  |
|                       +---------------> +---------+   other peers
|                                         | me-store|
|                                         | SQLite  |
|                                         +---------+
+---------------------------------------------------------------+
```

`me-app` is the only crate the Tauri shell calls. It owns no game rules of its
own: it sequences calls to `me-core`, `me-content`, `me-sim`, `me-store` and
`me-net`, holds the current session, and returns DTOs to the UI.

## 3. Workspace crates

| Crate | Responsibility | I/O | Owned by |
| --- | --- | --- | --- |
| `crates/me-core` | Pure domain: IDs, time, money, PRNG, character, attributes, ranks and permissions, crime resolution, business and property rules, org rules, combat resolution, ledger math, policy rules | None (no files, DB, net, clock, threads) | Agent 1 |
| `crates/me-content` | Data-driven content: typed definitions for crimes, businesses, properties, items, vehicles, skills, ranks, achievements, events, cities, districts, org rank templates; loader and validator | Files only (read) | Agent 1 |
| `crates/me-sim` | Deterministic world simulation: tick loop, AI organizations, politics, police, rivalries, world events, war resolution | None (pure over `WorldState`) | Agent 1 |
| `crates/me-store` | SQLite persistence: migrations, repositories, double-entry ledger, snapshots, backups, integrity checks | SQLite files | Agent 1 |
| `crates/me-net` | libp2p node: identity, transports, discovery, relay, direct streams, GossipSub, sync protocol, host election, replay and rate limits | Network, identity store | Agent 1 |
| `crates/me-app` | Session and use cases: create/load world, run command, advance time, join world, send intent, read models, subscriptions/events to UI | Through the crates above | Agent 1 |
| `me-app` binary `me-simctl` | Developer-only headless harness (one binary target in `me-app`, no extra crate). Runs scripted sessions, prints state hashes, drives two-process network tests. Not shipped in the installer | Yes | Agent 1 |
| `src-tauri` | Tauri 2 app: window, capabilities, IPC command wrappers, event bridge, app data paths, plugins | Yes | Agent 2 |
| `src` | React + TypeScript UI: design system, shell, 42 screens, state stores, IPC client | IPC only | Agent 2 |

Dependency direction is strictly downward:

```
me-core  <-  me-content  <-  me-sim  <-  me-app  <-  src-tauri
me-core  <-  me-store   <-  me-app
me-core  <-  me-net     <-  me-app
```

`me-core` depends on no other workspace crate. `me-content`, `me-store` and
`me-net` never depend on each other or on `me-sim`/`me-app`. `me-sim` does not
depend on `me-store` or `me-net`. The UI never talks to any crate other than
through `src-tauri` IPC.

### Third-party crates (planned, pinned at Phase 0)

| Crate | Why |
| --- | --- |
| `serde`, `serde_json` | Versioned, validated serialization |
| `thiserror` | Typed errors |
| `rusqlite` (bundled SQLite) | Embedded storage, no system SQLite needed |
| `rand_chacha` | Seeded, portable deterministic PRNG |
| `ed25519-dalek` | Signatures for player and host identities |
| `libp2p` (with `tokio`, `quic`, `kad`, `gossipsub`, `identify`, `ping`, `relay`, `dcutr`, `mdns`, `request-response`, `macros`) | P2P transport, discovery, messaging |
| `tokio` | Async runtime for networking and background tasks |
| `blake3` | State hashes, content hashes, snapshot integrity |
| `ts-rs` | Generate TypeScript DTO bindings from Rust types |
| `keyring` | Store the private identity key in Windows Credential Manager |
| `tracing`, `tracing-subscriber` | Structured logs |

Front end: `react`, `react-dom`, `react-router`, `typescript`, `vite`,
`tailwindcss`, `zustand` (small client state), `@tanstack/react-virtual`
(virtualized lists), `lucide-react` (icons), `vitest`, `@testing-library/react`.
No chart library at first: charts are simple SVG components. Fonts are bundled
through `@fontsource/*` so the app never loads a font from a CDN.

New dependencies need a reason, a maintained release within the last 12 months
and a note in the ADR log. No dependency for a problem the standard library or
the crates above solve.

## 4. Authority and world model

A **world** is a self-contained game universe with its own state, seed,
content version, rules version and database file. A player profile can own
several local worlds and join remote worlds.

| Mode | Authority | Persistence | Offline behavior |
| --- | --- | --- | --- |
| Solo | Local app process | Local SQLite file for that world | Simulation stops when the app closes. On the next launch, bounded offline catch-up runs (see GDD time rules) |
| Friends / Private | Host peer | Host SQLite file (host-persistent), replicas hold signed snapshots on clients | World pauses when every host is offline. A new host resumes from the last confirmed snapshot if one exists |
| Public Community | Community-operated host peer | Community host storage, replicas hold signed snapshots | Same as Friends. A world that nobody hosts is offline and says so |

Rules that hold in all modes:

1. The authoritative state changes only by applying a `GameCommand` (a player
   intent) or a scheduled simulation step to the current `WorldState` at a
   specific world tick.
2. Clients never compute authoritative results. In Solo the UI process is the
   authority; in multiplayer the host is.
3. Replication is an append-only, hash-chained, host-signed log of commits.
4. A world that pauses stays paused until a host resumes it. The UI always shows
   which of these the world is in: live, paused (no host), reconnecting,
   resuming.

### WorldState and commands

```
WorldState {
  world_id, seed, rules_version, content_version,
  tick: u64,                 // 1 tick = 1 minute of world time (see GDD)
  now_ms: u64,               // UTC ms at the current tick
  characters, organizations, businesses, properties,
  districts, markets, vehicles, politics, police, ...
  rng_counter: u64,
}
```

`me-core::apply(state, command, &content, ctx) -> Result<Transition, RuleError>`

A `Transition` is `{ events: Vec<GameEvent>, effects: Vec<StateEffect> }`, where
effects are the only way state mutates. A transition must be a pure function of
(state, command, content, tick). It must not read the clock, the OS, or an
unseeded RNG. This is enforced by `me-core` and `me-sim` having no access to
`std::time::SystemTime::now`, `std::time::Instant`, `rand::thread_rng` or the
filesystem; a CI check greps the crate sources for those calls.

## 5. Time model

- All persisted and computed times are UTC milliseconds since the Unix epoch
  (`u64`). Local time exists only in the UI formatter.
- World time advances in **world ticks of 60 seconds**. A tick processes due
  operations, income intervals, cooldowns, recovery, investigations, AI
  organizations, politics and events.
- The simulation runs on a background thread. When the app wakes after a pause
  it does not replay every missed tick one by one. It runs a bounded
  **catch-up**: at most `OFFLINE_CAP` of world time (default 8 hours = 480
  ticks) is credited, using closed-form or chunked catch-up. Anything older is
  skipped and reported to the player. The cap is a content constant and the
  same in all modes.
- Hosts derive tick times from the host clock but never trust a client clock.
  Clients send a monotonic per-session `intent_nonce`, not a timestamp that
  decides game outcomes.
- In Solo, the store keeps `max_seen_utc_ms`. If the system clock is behind that
  value, the app enters **clock-rollback mode**: no offline progress, no
  cooldown reduction, and cooldowns use the high-water mark until real time
  passes it. Moving the clock forward cannot grant more than `OFFLINE_CAP` of
  catch-up per real elapsed interval, tracked by the high-water mark.

## 6. Threading model

```
UI thread (Tauri/WebView)      Tauri async runtime          Blocking pool
-------------------------      ---------------------        -------------
React render  <-- event ------- src-tauri command wrapper
                                     |
                                     v
                              me-app Session (actor, one owner)
                               |          |           |
                               v          v           v
                         me-net rt   sim task    me-store writer
                         (tokio)     (spawn_blocking, one at a time)
```

- One `Session` actor owns the loaded world. Commands and reads go through its
  channel. This removes data races and makes ordering explicit.
- SQLite is used from one writer task at a time (WAL mode, `busy_timeout`).
  Read models needed by the UI are cached in memory in the session and
  invalidated per domain on each commit.
- Simulation ticks run on a timer task and send their transitions through the
  same actor, so a player command and a tick never interleave inconsistently.
- UI updates are pushed as domain events (`world://committed`,
  `world://status`, `session://notification`, `net://status`). The UI subscribes
  and refetches or patches. No polling loops.

## 7. Persistence model

- One SQLite file per world: `<app_data>/worlds/<world_id>.db`.
- One profile file: `<app_data>/profile.db` (settings, local character list,
  friends, blocks, UI preferences, known worlds).
- Identity keys live in Windows Credential Manager through `keyring`; only the
  public identity and key ID are on disk.
- Schema version is `PRAGMA user_version`. Migrations are numbered SQL files
  applied in a transaction, forward-only in normal use, and each has a test
  from the previous schema version with sample data.
- Every money movement goes through the double-entry ledger. Balances are a
  cache that can be rebuilt from the ledger and checked.
- Snapshots (full canonical state + hash) are written at host checkpoints and
  on clean shutdown, kept in a ring (last 5) plus the never-deleted "genesis
  import" backup. Restore is a first-class command.
- See [DATABASE_SCHEMA.md](DATABASE_SCHEMA.md).

## 8. IPC contract between the two agents

- DTOs live in `me-app::dto` and derive `serde` + `ts-rs::TS`.
- A test in `me-app` regenerates bindings into `src/bindings/`. Agent 2 imports
  only from `src/bindings/` and `src/lib/ipc.ts`.
- Commands are namespaced: `session.*`, `world.*`, `character.*`, `crime.*`,
  `business.*`, `property.*`, `territory.*`, `org.*`, `war.*`, `market.*`,
  `bank.*`, `vehicle.*`, `politics.*`, `police.*`, `social.*`, `net.*`,
  `settings.*`, `admin.*`.
- Every command returns a typed `Result`: on error, `{ code, message, details? }`
  with a stable `code`. The UI maps codes to text; it never parses message strings.
- Errors are never silently dropped. The Tauri layer logs them and surfaces a
  toast or a field error.
- Contract changes are additive where possible. A breaking change bumps the
  contract version and both agents update in the same phase.
- Wire messages (`me-net`) are versioned separately with a semantic protocol
  version and are not the same types as IPC DTOs.

## 9. Front-end architecture

```
src/
  app/            router, providers, error boundary, session bootstrap
  design-system/  tokens, primitives (Button, Panel, Table, ...), charts, map
  layout/         TopNav, ResourceBar, LeftSidebar, RightSidebar, Shell
  screens/<screen>/  one folder per screen (component + hooks + tests)
  bindings/       generated TS DTO types (do not edit by hand)
  lib/ipc.ts      typed command client + event subscriptions
  stores/         zustand stores: session, world snapshot, notifications, ui
  styles/         tailwind.css, tokens.css
```

- Server (engine) state is fetched through `me-app` queries and cached in
  stores. Stores contain no game rules: no client-side "calculate profit".
  Calculations the UI needs arrive as DTO fields.
- A query returns complete read models per screen, so a screen makes at most a
  few calls on mount and patches on subscription events.
- Long lists (market listings, crimes, ledger, chat, roster) use virtualization.
- Images (city photography, portraits, emblems) are bundled local assets, lazy
  loaded, with explicit sizes to avoid layout shift.

## 10. Error handling and observability

- Domain errors are typed enums (`RuleError`, `StoreError`, `NetError`). No
  `unwrap` on paths reachable from user or peer input.
- Peer input is parsed into bounded DTOs first; unknown or invalid data is
  rejected with a counted reason.
- Local rolling logs (`tracing`) in `<app_data>/logs/`, size-capped, no private
  keys or chat contents at info level.
- A diagnostics screen section (under Settings) shows content version, rules
  version, world status, peers, last commit, snapshot age.

## 11. ADR log (decisions made in Stage 1)

| ID | Decision | Reason | Alternative rejected |
| --- | --- | --- | --- |
| ADR-001 | Single Rust workspace with six domain crates plus the Tauri shell | Clean ownership, fast tests, platform-neutral core | One monolith crate; Node backend |
| ADR-002 | Money as `i64` cents, all movements through a double-entry ledger | Auditability, exact arithmetic, invariant checks | Floating point; mutable balances only |
| ADR-003 | World tick = 60 s; UTC ms stored; 8 h offline catch-up cap | One unit for ops, income, cooldowns; bounded offline progress | Real-time timers; unbounded offline progress |
| ADR-004 | Deterministic seeded ChaCha RNG keyed by (seed, tick, domain, entity); no floats in rules | Reproducible outcomes and replay hashes | OS RNG in rules |
| ADR-005 | Host runs the single SQLite world DB; clients hold signed snapshots and a replica cache | Host authority is simple to reason about; migration is snapshot handover | Lockstep consensus; leaderless CRDT game state |
| ADR-006 | Host-signed, hash-chained commits with epoch numbers | Clients can verify continuity and detect tampering; enables host migration | Unsigned state broadcasts |
| ADR-007 | Content as versioned data files validated at load, not code | Content targets are large; data can be validated and tested | Hardcoded content |
| ADR-008 | Player and host identities are Ed25519 keys (libp2p keypair); private key in Windows Credential Manager | Same key for transport auth and signatures; no accounts | App-level passwords; central accounts |
| ADR-009 | `rusqlite` with bundled SQLite, one file per world | No system dependency, simple backups, portable | A remote DB; an async ORM |
| ADR-010 | `ts-rs` generated bindings as the single IPC contract | Prevents agent drift; compile-time checked DTOs | Hand-written duplicate types |
| ADR-011 | Solo simulation stops with the app; bounded catch-up on launch | Honest time model with no background daemon | Always-on local daemon |
| ADR-012 | Public worlds are advertised as signed announcements on a GossipSub directory topic, with Kademlia for peer discovery | No paid index server; announcements are verifiable | Central world list server |
| ADR-013 | UI uses `zustand` and direct IPC; no client-side rules engine | One source of truth | Duplicated client rules |
| ADR-014 | Unsigned Windows releases with checksums | No certificate cost | Paid code signing |
| ADR-015 | A world emits `paused` and stops when no host is online | Never fake a live world | Background cloud simulation |

## 12. Honest limits of this architecture

- The host is trusted for game fairness. A malicious host can censor or
  manipulate transactions. Signed logs make tampering detectable after the fact
  and by replicas, not preventable in real time.
- Determinism covers the shipped engine on one content and rules version.
  Cross-version replay is not a goal; snapshots store their versions and
  migration handles upgrades.
- No global anticheat exists for a modified client or a modified host. This is
  a social-trust P2P game. See [SECURITY.md](SECURITY.md).
