# Roadmap

Each phase ends in something runnable and verifiable. A phase starts only when
the acceptance checks of the previous phase pass. Check items off in
[IMPLEMENTATION_CHECKLIST.md](IMPLEMENTATION_CHECKLIST.md).

Environment note: the cloud workspace is Linux with no Rust or Windows. Rust
core crates and front-end checks run there. Items marked **[Windows]** need a
Windows 10/11 machine (Teck's PC or a Windows CI runner).

Runnable legend: `solo` = playable locally; `ui` = a window with real
function; `net` = two or more real app processes; `pkg` = installable artifact.

---

## Phase 0 — Repository scaffold and verified toolchain

**Goal.** A clean, building skeleton with the agreed crate and folder layout,
empty but compiling, plus a runnable "design tokens" window.

**Work.**
- Git hygiene: branch protection notes, `.gitignore` already in place, pre-commit
  checklist in AGENTS.md.
- Install Rust (rustup, stable, pinned `rust-toolchain.toml`), Tauri CLI.
- Create the six-crate Rust workspace: `me-core`, `me-content`, `me-sim`,
  `me-store`, `me-net`, `me-app`. The headless harness is the `me-simctl`
  binary target inside `me-app` (no seventh crate). `src-tauri` stays outside
  the root workspace so the Linux crates build without WebKitGTK.
- Create `src-tauri` (Tauri 2, identifier, CSP, capabilities, minimal commands
  `app.version`, `app.health`) and `src` (Vite + React + TS strict + Tailwind
  v4 with token file, router, empty Shell, a design tokens page).
- Pin dependencies, commit lockfiles, add `npm run` scripts: `dev`, `build`,
  `typecheck`, `lint`, `test`, `tauri:dev`, `package:win`.
- CI recipe: Linux job (Rust workspace test, front-end typecheck, unit tests),
  Windows job (tauri build, smoke launch).

**Acceptance checks.**
| Check | Where |
| --- | --- |
| `cargo fmt --check` and `cargo test --workspace` pass (smoke test per crate) | Linux VM |
| `cargo clippy --workspace -- -D warnings` passes | Linux VM |
| Source guard test rejects `f32`/`f64`, `HashMap`, clock and rng calls in `me-core`, `me-sim` | Linux VM |
| `npm run typecheck`, `npm run build`, `npm run test` pass | Linux VM |
| `npm run tauri:dev` opens a Mafia Empire window showing the tokens page | **[Windows]** |
| `npm run package:win` produces the installer and portable ZIP | **[Windows]** |

**Runnable:** `ui` — a Windows window with the design tokens page; on Linux
(no WebKitGTK) the same proof runs headless through `me-simctl prove`.

---

## Phase 1 — Deterministic rules core and content schema

**Goal.** The game rules exist as pure, tested logic, driven by validated data,
exercised by a headless harness.

**Work.**
- `me-core`: IDs, time, money (cents, basis points), seeded RNG, characters and
  9 attributes, XP and levels, 11 criminal ranks with permissions, crime
  resolution, business production, property rules, org ranks/permissions,
  war resolution, politics, police, ledger postings, achievement triggers.
- `me-content`: typed schemas + validator + error reporting for all content
  kinds; a small seed set (enough to test rules, not the final catalogue).
- `me-simctl`: `run-script` command that applies a scripted list of commands
  and ticks to a fresh world and prints the canonical state hash.

**Acceptance checks.**
| Check | Where |
| --- | --- |
| Unit tests for: money math, ledger postings, rank permission matrix, crime success/failure, XP/level, business revenue over intervals, property ownership/upkeep, combat resolution, politics, police heat, time/cooldowns | Linux VM |
| Replay test: same script twice → identical state hash | Linux VM |
| Content validator rejects every documented invalid case; accepts seed content | Linux VM |
| `me-simctl run-script` runs a 30-day scripted world and prints a stable hash | Linux VM |

**Runnable:** `me-simctl` headless session.

---

## Phase 2 — Persistence, ledger and saves

**Goal.** World state survives restart with integrity checks and migrations.

**Work.**
- `me-store`: migration runner (`user_version`), schema v1 per
  DATABASE_SCHEMA.md, repositories, double-entry ledger, snapshot table,
  backup rotation and restore.
- Repository round-trip: `WorldState` ↔ SQLite with hash equality.

**Acceptance checks.**
| Check | Where |
| --- | --- |
| Migration test from empty DB to latest and from a stored fixture of v1 | Linux VM |
| Ledger invariant test: every transaction balanced; balances rebuild from entries equals cached balances; full conservation check | Linux VM |
| Save → load → save produces identical state hash | Linux VM |
| Corrupt snapshot or tampered row is detected by integrity check; restore from backup succeeds | Linux VM |
| Query plan check: no full table scan on hot queries (market, ledger, roster) | Linux VM |

**Runnable:** `me-simctl run-script --db <file>` then `me-simctl inspect`.

---

## Phase 3 — Solo game service and offline progression

**Goal.** A complete headless Solo session through the same service the UI will use.

**Work.**
- `me-app` session actor: create character, start/finish crime ops, buy and
  upgrade businesses and properties, collect income, move money between wallet,
  bank and treasury, market listing/bid/auction/trade, garage, politics, police,
  org creation and management, war planning, tick catch-up, clock rollback guard.
- Read models for every screen domain (DTOs with `ts-rs` bindings).
- Event stream to the shell.

**Acceptance checks.**
| Check | Where |
| --- | --- |
| Service integration tests cover each use case in the checklist | Linux VM |
| Offline catch-up: 10 h offline credits 8 h; 2 h credits 2 h; rollback credits 0 | Linux VM |
| `me-simctl play` runs a full multi-week Solo session with no error and stable hash | Linux VM |
| Generated `src/bindings/` compiles under `tsc --strict` | Linux VM |

**Runnable:** `solo` headless through `me-simctl`; DTO contract frozen for UI.

---

## Phase 4 — Desktop shell, design system and Dashboard

**Goal.** The real app window runs the Solo engine through IPC and the design
system is in place.

**Work.**
- Tauri shell: window config, capabilities, app data paths, command wrappers
  for `session.*` and `world.*`, event bridge.
- Design system per UI_DESIGN_SYSTEM.md: tokens, typography, primitives,
  charts, icons, states.
- Shell layout: top nav, resource bar, left sidebar, right sidebar, content.
- Screens: Character Creation, Dashboard (live from Solo engine), Settings
  (data path, audio, accessibility).

**Acceptance checks.**
| Check | Where |
| --- | --- |
| Fresh profile → create character → Dashboard shows live solo state | **[Windows]** |
| Close and reopen app → same world resumes with catch-up applied | **[Windows]** |
| Every shell slot shows real session data; no hardcoded demo values | Linux code review + **[Windows]** |
| Tokens match Teck's reference image, or DESIGN_REFERENCE.md still states it is pending | Owner review |
| `npm run typecheck`, `npm run test`, Rust tests pass | Linux VM |

**Runnable:** `solo` + `ui` — a playable loop on Windows (create, crime, money, restart).

---

## Phase 5 — Screen waves (all 42 screens in Solo)

**Goal.** Every screen exists, is connected to the engine, and is usable with
the mouse. No placeholders, no dead navigation.

**Work (waves, each its own review):**
- 5A Economy and character: Profile, Inventory, Skills, Criminal Career, Crime
  Catalogue, Crime Details, Active Ops, Banking, Financial History, Garage,
  Achievements, Leaderboards.
- 5B Empire and world: Businesses, Properties, City Map, District, Territory,
  Organization, Roster, Member, Recruitment, Warfare, Battle Planning, Reports,
  Diplomacy, Politics, Police, World Events, Marketplace, Auction, Trade.
- 5C Social and settings: Notifications, Friends, Messages, Global Chat
  (Solo/local view), Player Profile, Multiplayer Browser (local worlds),
  World Creation, World Administration, Settings (full).

**Acceptance checks.**
| Check | Where |
| --- | --- |
| Checklist rows for all 42 screens are checked with acceptance notes | checklist |
| Each screen has an empty state, loading state and error state | **[Windows]** |
| UI smoke test per screen: mount against a seeded Solo session, no console error, primary action calls an engine command | Linux VM (Vitest) |
| No screen contains hardcoded game numbers; code review confirms | review |
| Mouse-only navigation reaches every screen from the top nav or a visible control | **[Windows]** |

**Runnable:** `solo` + `ui` — the full single-player game on Windows.

---

## Phase 6 — Full content pack

**Goal.** All content targets reached with real, validated, reachable content.

**Work.**
- 5 cities, 52 districts, 110 crimes in 10 categories, 32 businesses across 8
  industries, 54 properties, 110 equipment items, 44 vehicles, 24 skills, 56
  achievements, 120 world events, org rank templates (10+ ranks), AI orgs and
  industry definitions.
- Balance pass with `me-simctl` statistics: income curves, crime risk/reward,
  progression time from Civilian to Don.

**Acceptance checks.**
| Check | Where |
| --- | --- |
| Content count test asserts every target minimum | Linux VM |
| Every crime, business, property, item, vehicle, skill, achievement and event
  has a test that references it through the engine (no unreachable content) | Linux VM |
| Content validator passes with zero warnings | Linux VM |
| Economy report: no negative-balance exploit, no unbounded faucet, profit
  ranges within design bands | Linux VM |

**Runnable:** `solo` + `ui` with the full catalogue.

---

## Phase 7 — World simulation and AI organizations

**Goal.** The world lives: AI orgs act with state and goals, politics, police
and events produce consequences.

**Work.**
- `me-sim`: tick pipeline, AI organizations (territory, businesses, wars,
  diplomacy, goals), political cycles and policies, police investigations and
  raids, rivalries, event scheduler, market price drift.
- Background tick task in `me-app` off the UI thread.

**Acceptance checks.**
| Check | Where |
| --- | --- |
| Determinism: 1 simulated year twice → identical hash | Linux VM |
| AI org behavior tests: expands, defends, goes to war, makes peace, goes
  bankrupt under stated conditions | Linux VM |
| Invariant tests after every tick: conservation of money, valid ownership, no
  negative stock, no orphan references | Linux VM |
| Tick budget: full world under 50 ms on a mid-range PC | **[Windows]** benchmark |
| World events fire across the whole catalogue in long simulation | Linux VM |

**Runnable:** `solo` + `ui` with a living world.

---

## Phase 8 — P2P core and Friends worlds

**Goal.** Two independent app instances play one host-authoritative world over
real libp2p connections.

**Work.**
- `me-net`: identity from Credential Manager, QUIC transport, protocol
  handshake with version check, direct request/response streams, GossipSub
  world topic for chat and announcements.
- Host: world hosting, invite code/multiaddr + password, signed intents,
  commit chain, state snapshots to clients.
- Client: join, verify commits, apply replica, send intents, chat, reconnect.
- UI: Multiplayer Browser (Friends tab), World Creation, World Administration,
  hosting/joining states; chat, friends, messages screens go live.

**Acceptance checks.**
| Check | Where |
| --- | --- |
| Two `me-simctl node` processes with separate data dirs: join, run crime, trade, chat, verify identical state hash | Linux VM |
| Two real app instances with separate data directories over LAN: same flow | **[Windows]** two PCs |
| Tampered signature, replayed intent, wrong protocol version, oversized
  message are all rejected and logged | Linux VM |
| Client with edited intent payload (negative price, foreign character) is
  rejected by the host | Linux VM |
| Host disconnect shows `paused`, reconnect resumes | **[Windows]** |

**Runnable:** `net` — Friends world with real peers.

---

## Phase 9 — Discovery, NAT traversal and Public Community worlds

**Goal.** Public worlds can be found and joined across the internet without
paid infrastructure.

**Work.**
- Kademlia DHT + mDNS, AutoRelay, DCUtR hole punching, circuit relay v2 client
  and server mode, self-hosted node mode (`me-node` or a host-node toggle).
- World directory: signed world announcements on the directory topic with
  expiry, join info, player count (as reported by host, marked as unverified).
- Multiplayer Browser (Public tab): search, filter (mode, region, language,
  version), join.
- Reputation: per-world player reputation earned from completed play.

**Acceptance checks.**
| Check | Where |
| --- | --- |
| mDNS discovers a LAN host with no bootstrap node | Linux VM + **[Windows]** LAN |
| Two machines on different home networks connect directly (DCUtR) or via a
  self-hosted relay; both paths logged and shown in UI | real networks |
| Public world appears in the browser from a second machine; expired
  announcement disappears | real networks |
| Node binary/headless host mode runs and relays for a world | Linux VM |
| NAT matrix documented with measured results; CGNAT case stated honestly | report |

**Runnable:** `net` — public community world across the internet.

---

## Phase 10 — Host migration, recovery and security hardening

**Goal.** Worlds survive host loss and hostile peers, within honest limits.

**Work.**
- Replica snapshots, checkpoint cadence, handover records and majority
  co-signing, epoch handling, paused-world rules, rollback prompt and report.
- Backups, restore, snapshot integrity, versioned migrations on old worlds.
- Rate limits, connection limits, fuzz/property tests on all wire decoders and
  on the content loader, secret-handling audit, SECURITY.md accuracy pass.

**Acceptance checks.**
| Check | Where |
| --- | --- |
| Kill the host process mid-session: a new host takes over from the last
  confirmed hash; clients verify; no split brain in a partition test | Linux VM + **[Windows]** |
| Only one host exists after election; lagging peers cannot be elected; a
  world with no replica at head pauses and says so | Linux VM |
| Fuzz targets run 60 s each with no panic (content loader, intent decoder,
  commit decoder, snapshot decoder) | Linux VM |
| Clean room check: private keys never appear in logs, world DB, snapshots,
  crash output or network payloads | review + test |
| Every claim in SECURITY.md checked against tests or marked as a limit | review |

**Runnable:** `net` — resilient Friends/Public worlds.

---

## Phase 11 — Windows packaging and release

**Goal.** Installable, portable, documented release candidate for Windows 10/11.

**Work.**
- NSIS installer (per-user install, no admin required) and MSI; portable ZIP
  with `MafiaEmpire.exe` + WebView2 bootstrapper note; app icon and version info.
- First-run experience, uninstall cleanliness (keeps optional user data with a
  prompt), release notes and checksums.
- Performance pass: cold start, idle CPU, memory, list virtualization, image
  loading, tick cost.
- Full E2E run on clean Windows 10 and Windows 11 machines.

**Acceptance checks.**
| Check | Where |
| --- | --- |
| Install, launch, play, uninstall on clean Windows 10 and Windows 11 | **[Windows]** |
| Portable ZIP runs from a USB folder without install | **[Windows]** |
| Two-instance desktop E2E suite passes: solo, Friends, public join, chat,
  trade, host migration (separate data dirs, separate processes) | **[Windows]** |
| Cold start < 3 s to interactive Dashboard; idle CPU < 1%; memory bounded in a
  1 h soak test; no polling traffic when idle | **[Windows]** measurement |
| Release artifacts have SHA-256 checksums and release notes state the unsigned
  SmartScreen warning | release manifest |

**Runnable:** `pkg` — Mafia Empire on Windows 10/11.

---

## After Phase 11

Post-release work stays on the same rule: each phase runnable and verified.
Candidates: balance and content expansions, additional languages, community
node tooling, accessibility improvements, more world events. No phase is
scheduled here until the release candidate exists.
