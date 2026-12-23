# Testing Strategy

Status: Stage 1 baseline. No tests exist yet. No test result is claimed until
it was run and observed.

## 1. Rules

1. **Real behavior only.** No test pretends a feature works. No mocked engine
   in an integration test. No two app instances sharing one SQLite file or one
   data directory to pretend multiplayer works.
2. **Report what ran, where.** Every checklist item notes the command and the
   environment (Linux VM, Windows runner, real network). If it did not run, it
   is not checked.
3. **A fixed bug gets a regression test** that failed before the fix.
4. **Tests run from a clean data directory.** Every test uses its own temp
   directory (`tempfile`), its own world ID and, for network tests, an
   ephemeral port. No test writes into `%APPDATA%`.
5. **No flaky sleeps as synchronization.** Tests wait on conditions or
   events with timeouts. Network tests use a bounded helper that polls a
   condition or fails with diagnostics.
6. **Deterministic tests.** Simulation tests seed everything. Time-dependent
   engine code takes a clock value as input; tests pass explicit values.
7. **Windows-only checks are marked [Windows].** They are verified on a
   Windows 10/11 runner, not from the Linux VM.

## 2. Test layers

### 2.1 Rust unit tests (in-crate `#[cfg(test)]`)

Pure rules, fast, no I/O. Required areas from the brief, mapped to crates:

| Area | Crate | Examples |
| --- | --- | --- |
| Economy | `me-core` | Price math with bps rounding, transfer tax, loan interest, negative-balance rejection |
| Crime | `me-core` | Success chance formula, modifiers, failure consequences, cooldowns, discoveries, group ops |
| Progression | `me-core` | XP curves, level-up, attribute caps, skill point spend, 11 ranks thresholds |
| Rank permissions | `me-core` | Full permission matrix: every rank × every action, allowed/denied |
| Revenue | `me-core` | Business interval income, staff scaling, upkeep and wages, understaffing, property income, district output |
| Ownership | `me-core` | Transfer rules, escrow lock, org vs personal, seizure move, war capture |
| Combat | `me-core` | Battle resolution determinism, role values, modifiers, losses, victory conditions |
| Ledger | `me-core` | Debit/credit balance per transaction, conservation, account normal balances |
| Time | `me-core` | Tick conversion, cooldown boundaries, day/week/season boundaries, UTC handling |
| Simulation | `me-sim` | AI goals, economy drift, event triggers, policy effects, invariants |
| Content | `me-content` | Loader, validator errors, ID uniqueness, reference integrity, count targets |
| Storage | `me-store` | Ledger repo invariant, migration helpers, snapshot encode/decode, integrity checks |
| Net | `me-net` | Envelope encode/decode, size caps, nonce window, dedup window, rate limiter, handover validation, visibility filter |

### 2.2 Rust integration tests

Real SQLite files in temp directories, real sockets on loopback, real
processes where stated.

| Suite | Crate | What it proves |
| --- | --- | --- |
| Persistence: save → load → save hash equality, restart continuity | `me-store` | A world survives restart unchanged |
| Migrations: every `NNNN` from previous version with fixture, `user_version`, `foreign_key_check`, ledger conservation | `me-store` | Old saves upgrade safely |
| Snapshots: create, verify, corrupt one byte → detected, restore from backup | `me-store` | Recovery works and detects tampering |
| Ledger rebuild: balances rebuilt from entries equal caches | `me-store` | No hidden money |
| Transactions / trading: buy, bid, outbid refund, auction extension, reserve, trade atomicity, double-spend attempt | `me-app` + `me-store` | Atomic and idempotent |
| Orgs: create, ranks, permissions, treasury limits, succession, invite/kick | `me-app` + `me-store` | Permission rules hold in real state |
| Combat: plan → assign → tick resolve → report → control change | `me-app` + `me-store` | War loop works end to end in Solo |
| Time and offline catch-up: 10 h → 8 h cap, rollback → 0, tick boundaries | `me-app` + `me-store` | Time rules hold on real saves |
| Determinism replay: same script twice and through snapshot/restore → identical state hash | `me-app` | Replay is stable |
| P2P connect: two `me-net` nodes on loopback, handshake, wrong version, wrong content hash, bad signature | `me-net` | The wire contract is enforced |
| Discovery: mDNS and direct multiaddr dial on loopback/LAN | `me-net` | Peers find each other |
| Sync: join, snapshot transfer, live commits, backfill, reconnect | `me-net` + `me-app` | Client replica equals host view for visible data |
| Host disconnect and recovery: kill host, elect new host, resume from head hash, lagging peer refused, no split brain, pause when no replica at head | `me-net` + `me-app` | Host migration works and fails safe |
| Replay and rate limits: replayed intent, nonce reuse, duplicate intent_id, burst over limit | `me-net` | Abuse is rejected |
| Two-process multi-peer: `me-simctl node` processes with separate data dirs over real UDP (loopback or LAN) perform join, crime, trade, chat | `me-app` binary `me-simctl` | Real independent processes play one world |

### 2.3 Contract tests

- `me-app` test `export_bindings` regenerates `src/bindings/`. CI fails if the
  generated files differ from what is committed (types drift = broken contract).
- Every Tauri command has a test that calls `me-app` with valid and invalid
  input and asserts typed error codes.
- A test asserts each error code has a UI message entry in `src/lib/errors.ts`.

### 2.4 Front-end tests (Vitest + Testing Library)

- Design system primitives: variants, focus, disabled tooltips, keyboard Esc.
- One smoke test per screen: mount against a seeded fake IPC layer that
  returns real-shaped DTOs, assert title, primary action, empty state, error
  state, and that the primary action calls the expected command. The fake IPC
  layer lives only in tests; it never ships and never backs a real screen.
- Store tests: event → store patch, no polling timers.
- Formatting tests: money cents → display, local time, relative time, UTC
  day boundaries.
- `tsc --strict` and `eslint` are part of the check.

### 2.5 Desktop end-to-end tests [Windows]

Real app binaries, real WebView2, real network. Framework: `tauri-driver` with
WebdriverIO (or Playwright against the Tauri webview where supported; decided
in Phase 0 and recorded in the ADR log).

Harness requirements:
- Each app instance launches with a unique data directory through an env var
  (`MAFIA_EMPIRE_DATA_DIR`) and a unique profile name. Two instances never
  share a SQLite file, a world DB or an identity.
- Instances run as separate OS processes on the same Windows machine for LAN
  tests, or on two Windows machines for cross-network tests.
- Tests drive the UI with real mouse clicks and text input. Engine state is
  read from the UI and from the instance's own diagnostic command, never from
  another instance's database.
- Every test starts from a clean data dir and deletes it at the end.

Suites:
1. **Solo:** first run, create character, run a crime, collect income, buy a
   business, restart app, offline catch-up shown, every screen opens and its
   primary action works.
2. **Friends world (two instances):** host creates a private world; guest
   joins by invite code with password; both see each other; guest runs a
   crime and both replicas agree; guest lists an item, host buys it; chat
   message appears on both; host closes the app → guest shows "paused" →
   host reopens → world resumes.
3. **Host migration (three instances):** host is killed; a new host is elected;
   all remaining instances follow the handover chain; the world continues from
   the same commit.
4. **Public world:** host advertises; second instance finds it in the browser
   (with a bootstrap node or direct announcement exchange), joins, plays.
5. **Security paths:** wrong password, content mismatch, banned peer, blocked
   peer, oversized message, rate limit notice.

### 2.6 Fuzz and property tests

- Decoders: `Hello`, intent, commit, digest, RPC request/response, snapshot
  chunk, chat message, world announcement, content files. Each runs 60 s in
  CI with no panic (cargo-fuzz, nightly toolchain in the fuzz job only).
- Properties: ledger conservation under random valid transaction sequences;
  snapshot encode/decode round trip; canonical hash stability; handover
  majority logic; rate limiter never exceeds its limit.

### 2.7 Performance tests [Windows benchmark]

| Budget | Target |
| --- | --- |
| Cold start to interactive Dashboard | < 3 s on a mid-range SSD laptop |
| Idle CPU with a live Solo world | < 1% average over 5 min |
| Memory after 1 h of play | bounded, no growth beyond 10% after warm-up |
| Full world tick (max players + all AI orgs) | < 50 ms |
| Screen switch (cached read model) | < 100 ms to paint |
| List scroll with 5,000 rows (virtualized) | 60 fps |

## 3. Determinism harness

`me-simctl` is the single harness for reproducible runs:

```
me-simctl run-script --content <dir> --seed 42 --script scripts/two-weeks.txt
me-simctl run-script --same --db /tmp/w.db          # through SQLite
me-simctl hash --world /tmp/w.db                    # canonical state hash
me-simctl node --data-dir /tmp/n1 --listen /ip4/127.0.0.1/udp/0/quic-v1
```

The script format is a line-oriented list of commands and ticks (`tick 1440`,
`char.create ...`, `crime.start ...`). The harness prints the state hash after
each line when asked. Golden hashes are stored in tests only after they are
reviewed; a hash change is a design change and needs a note.

## 4. CI layout

| Job | Runner | Runs |
| --- | --- | --- |
| `lint-and-unit` | Ubuntu (cloud VM or GitHub hosted) | `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace`, `npm run typecheck`, `npm run test`, `npm run build` |
| `contract` | Ubuntu | bindings export + diff check, error-code coverage |
| `fuzz` | Ubuntu, nightly | 60 s per decoder (nightly and on security-touching changes) |
| `windows-build` | Windows 10/11 | `npm run package:win`, artifact upload, smoke launch |
| `windows-e2e` | Windows 11 + Windows 10 | desktop E2E suites, two-instance network tests |
| `real-network` | manual, two machines | NAT traversal matrix, public world discovery |

Free public CI covers standard runners. Private repository minutes are
limited; Teck's Windows PC is the fallback runner for E2E and packaging.

## 5. What this environment cannot test

- Windows installers, WebView2 rendering, SmartScreen behavior.
- Real desktop E2E, real multi-process LAN with the app binary.
- Real NAT traversal (needs two networks) and public discovery.
- These are verified in Phases 0, 4, 5, 8, 9, 10, 11 on the Windows runner and
  with volunteer machines. Until then the corresponding checklist items stay
  unchecked.

## 6. Regression policy

- Every bug report gets a failing test before the fix when the bug is in testable
  logic, then the fix, then the test passes.
- The regression test name starts with `regression_` and references the issue
  or a short description.
- Bugs fixed on Windows that cannot run in the Linux VM get a Windows E2E test
  marked `[Windows]`.

## 7. Manual QA checklist (each release) [Windows]

- Install on a clean Windows 10 and a clean Windows 11 machine.
- First run without WebView2 installed (installer offers the Evergreen
  bootstrapper or explains it).
- All 42 screens open from the nav within two clicks; no dead button.
- Mouse-only play: complete Character Creation, one crime, one business
  purchase, one market sale, one auction bid, one battle plan, one election
  vote without touching the keyboard (except typing names and passwords).
- Audio sliders work and persist; reduced motion works; 125% text scale does
  not clip.
- Two PCs on the same LAN: host, join, play, host closes, guest sees paused,
  host reopens, resume.
- Windows display scaling at 100%, 125% and 150%.
- Uninstall leaves no services or scheduled tasks; user data prompt works.
