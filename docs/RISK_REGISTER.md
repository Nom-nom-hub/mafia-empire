# Technical Risk Register

Scoring: likelihood (L) and impact (I) are 1 (low) to 5 (high). Score = L × I.
Owner is the agent who drives the mitigation unless noted.

| ID | Risk | L | I | Score |
| --- | --- | --- | --- | --- |
| R-01 | libp2p QUIC discovery: Kademlia over QUIC is hard to get right and crate APIs churn | 4 | 4 | 16 |
| R-02 | NAT traversal fails for symmetric NAT and carrier-grade NAT users | 4 | 4 | 16 |
| R-03 | Host migration: split brain, lost commits, or a world that cannot resume | 3 | 5 | 15 |
| R-04 | Deterministic simulation drift between host and client or between replays | 3 | 4 | 12 |
| R-05 | Clock cheating in Solo (and client clock trust in multiplayer) | 4 | 3 | 12 |
| R-06 | Zero-cost bootstrap and relay capacity does not exist by default | 5 | 3 | 15 |
| R-07 | Windows build, installer and desktop E2E cannot run in the Linux cloud workspace | 4 | 3 | 12 |
| R-08 | P2P abuse: spam, oversized or hostile input, Sybil peers | 4 | 3 | 12 |
| R-09 | Scope: 42 screens and large content targets take longer than planned | 4 | 4 | 16 |
| R-10 | SQLite contention or slow ticks under a large world | 2 | 3 | 6 |
| R-11 | Unsigned Windows builds trigger SmartScreen and reduce trust | 4 | 2 | 8 |
| R-12 | Content schema churn breaks saved worlds | 3 | 3 | 9 |
| R-13 | Third-party crate breakage or abandonment | 2 | 3 | 6 |
| R-14 | Chat and social abuse (harassment, illegal content) on public worlds | 4 | 3 | 12 |

---

## R-01 — libp2p QUIC discovery

**What is hard.** Discovery uses Kademlia DHT over QUIC, with GossipSub for
topics, `identify` for protocol and address exchange, and `relay`/`dcutr` for
NAT traversal. The pieces interact in non-obvious ways: Kademlia must only
store dialable QUIC multiaddrs; peers behind NAT advertise relayed addresses
until a direct connection exists; `identify` protocol versions must be checked
before any sync stream; the Rust libp2p API changes between minor releases.

**Mitigation.**
- Pin one libp2p version per release, upgrade deliberately, and wrap all
  libp2p types in `me-net` so the rest of the code never sees them.
- Build in layers that are each testable: (1) QUIC direct dial, (2) mDNS LAN
  discovery, (3) identify + protocol handshake, (4) Kademlia, (5) relay/DCUtR.
  Each layer has a loopback integration test with real UDP sockets.
- Do not depend on DHT for correctness. Friends mode works with a pasted
  invite multiaddr. DHT only helps find public worlds and bootstrap peers.
- Keep a fallback path: if QUIC is blocked on a network, the world can still be
  joined through a relayed QUIC circuit (relay is QUIC-based, so a network that
  blocks all UDP blocks both; that limit is documented in the UI).
- Acceptance test in Phase 9 with two real machines on different networks.

## R-02 — NAT traversal (hole punching)

**What is hard.** DCUtR hole punching succeeds on many home routers but fails
with symmetric NAT and carrier-grade NAT. Some networks block UDP completely.
There is no free universal solution; a relay is always needed as a fallback.

**Mitigation.**
- Always attempt direct QUIC first (inbound, then DCUtR hole punch).
- Fall back to circuit relay v2 through a reachable peer. Prefer a relay
  elected among the world's members that has a public address, then
  community relay nodes.
- Set clear timeouts and show honest connection state in the UI: `direct`,
  `relayed (slower)`, `cannot connect`.
- Friends mode offers the LAN path (mDNS or manual local address), which
  always works on the same network.
- Test matrix: same machine (loopback), same LAN, home NAT to home NAT, and
  document CGNAT failure cases as known limits rather than pretending.

## R-03 — Host migration

**What is hard.** The host is the only writer. If the host disappears, peers
must agree on the last confirmed commit and elect exactly one new host without
two peers continuing different histories. A peer that is behind must not take
over. A malicious peer must not forge a takeover.

**Mitigation.**
- The host produces a signed commit for every transition:
  `{epoch, seq, prev_hash, events, state_hash, host_sig}`. Clients keep the
  chain head and verify each commit before applying.
- Replicas store `(snapshot, chain_head)` at checkpoints (default every 30
  commits and on clean shutdown), verified against `state_hash`.
- Host election is deterministic among connected peers that hold the verified
  head at the highest `seq`: a co-signed **handover record** (new epoch, new
  host key, head hash) needs a majority of the connected members of that head.
  Two competing handovers at the same epoch are resolved by the higher
  co-signature count, then lowest peer ID. A peer that sees a valid handover
  with a higher epoch for the same head follows it.
- If no online peer holds the verified head, the world **pauses**. It does not
  resume from an older snapshot unless the members accept a documented rollback
  (explicit prompt, shown in the report log).
- Tests: kill the host process at a known commit and verify the new host
  continues from that exact hash; partition test with two candidate hosts; a
  lagging peer is refused the host role.

## R-04 — Deterministic simulation

**What is hard.** Small differences (hash map iteration order, floating point,
locale, threading, clock reads) make replays diverge, which breaks verification
and debugging.

**Mitigation.**
- Rules and simulation crates are pure: input `(WorldState, Command|Tick, Content)`,
  output `Transition`. No clock, filesystem, network, threads, or unseeded RNG.
- No floating point in `me-core` or `me-sim`. CI check rejects `f32`/`f64`.
- Money is `i64` cents; percentages are basis points applied with integer math.
- Ordered collections only (`BTreeMap`, `Vec`) in state and rules. A CI check
  rejects `HashMap`/`HashSet` in `me-core` and `me-sim` state paths.
- RNG: `ChaCha8` seeded from `(world.seed, tick, domain_id, entity_id)` so the
  same draw is independent of call order.
- Every simulation test asserts a hash of the canonical serialized state after
  a fixed script. Multiplayer replay tests run the same script through the
  host path and the client verify path and compare hashes.
- Known boundary: determinism is guaranteed on the same rules/content version
  and the same app build, across supported x86-64 platforms.

## R-05 — Clock cheating

**What is hard.** In Solo, the player controls the machine and can move the
system clock. In multiplayer, a client clock can be wrong or hostile. The
danger is rewarding players for moving the clock.

**Mitigation.**
- Multiplayer: the host clock is the only clock that decides tick time. Client
  timestamps are never used for outcomes. Rate limits use host-side counters.
- Solo: the store keeps `max_seen_utc_ms`. Offline catch-up is capped at
  `OFFLINE_CAP` (8 h) and the amount credited is bounded by the real time that
  passed between ticks as observed by the app's monotonic timer while running.
- Clock rollback (`now < max_seen_utc_ms`) blocks offline progress, blocks
  cooldown expiry and shows a notice. Nothing is granted until real time catches up.
- Time-gated rewards are designed so that extra time gives at most the capped
  offline rate; there is no daily-login jackpot that rewards clock jumps.
- Honest limit: a Solo player who edits their own save only cheats their own
  game. The save carries a checksum to detect casual edits, and we do not claim
  it is anticheat.

## R-06 — Zero-cost bootstrap and relay

**What is hard.** P2P discovery needs at least one reachable node, and relay
needs bandwidth. "Zero cost" means nobody pays for a hosted fleet, so the
default install has no guaranteed bootstrap or relay.

**Mitigation.**
- Ship a self-hostable headless node mode (later: `me-node` binary or a
  "Host node" option in the app) that any player or community can run on a
  spare PC, a home server or a Raspberry Pi.
- The app ships with an empty-by-default bootstrap list plus a curated list of
  volunteer community nodes, editable in Settings. A world is joinable by
  direct invite without any bootstrap node.
- LAN discovery (mDNS) works with no infrastructure.
- Relays are elected from members of the world when one has a reachable
  address; community relay nodes are opt-in.
- Public world browser shows only worlds whose announcements were seen on the
  directory topic; it is best-effort and says "search incomplete" when only a
  few peers are reachable.
- Honest limit: no community nodes = no public discovery across the internet.
  Solo, LAN and direct-invite Friends worlds still work fully. This is stated
  in the README and the Multiplayer screen.

## R-07 — Windows build and E2E in a Linux workspace

**What is hard.** The cloud VM is Linux, has no Rust, no WebKitGTK and no
Windows. Installers and real two-instance desktop tests cannot run there.

**Mitigation.**
- Platform-neutral Rust crates hold the engine and network; they are built and
  tested in the VM. Tauri shell stays thin.
- Phase 0 sets up a Windows runner: Teck's Windows PC (preferred for real
  desktop behavior) and/or a Windows CI job for builds and tests. Public
  repository CI is free; private repository minutes are limited.
- Packaging is scripted (`npm run package:win`) so any runner produces the same
  artifacts, with checksums written to a release manifest.
- Acceptance checks that need Windows are marked as such in ROADMAP.md and are
  not marked done from Linux.

## R-08 — P2P abuse and Sybil peers

**What is hard.** Anyone can generate unlimited Ed25519 keys for free. A peer
can spam intents, send huge payloads, open many connections or impersonate
reputation.

**Mitigation.**
- Every inbound message is size-capped and schema-validated before use.
- Per-peer token-bucket rate limits on intents, chat and sync requests; global
  connection limits; slow-peer disconnect.
- Intents must carry a valid signature, a session nonce and a world ID.
- Identity = public key. Reputation is earned inside a world by the host and
  stored with the world, not a global score. Block lists are local and shared
  with the host on request.
- Hosts can kick, ban (by public key) and set join passwords.
- Honest limit: Sybil resistance is not possible without a cost or a central
  authority. Reputation deters casual abuse, not a determined attacker.

## R-09 — Scope

**What is hard.** 42 screens, 100+ crimes, 30+ businesses, 50+ properties,
100+ items, 40+ vehicles, 50+ achievements, 100+ events and full P2P is a large
build.

**Mitigation.**
- Content is data files with a validator and count tests. One schema, many entries.
- Screens share the design system and read-model pattern; build in waves with
  checklist items per screen.
- Each roadmap phase ends runnable and verifiable. No phase starts before the
  previous acceptance checks pass.
- If a target cannot be met honestly in a phase, the checklist says so and the
  roadmap is revised; counters are never faked.

## R-10 — SQLite contention and tick cost

**What is hard.** A busy host with many organizations and AI actors can make a
tick slow, and concurrent reads can block the writer.

**Mitigation.**
- WAL mode, one writer task, batched transactions per tick.
- Read models cached in session memory; the UI never queries SQLite directly.
- Indexes on every foreign key and on `(world_tick, due_at)` style columns.
- Performance budget test: a full world tick with the maximum supported
  players and all AI organizations under 50 ms on a mid-range PC. Tick runs
  off the UI thread.

## R-11 — Unsigned Windows builds

**Mitigation.** State it plainly in the README and release notes; publish
SHA-256 checksums; keep the portable ZIP as an alternative; users can verify
the hash. No paid certificate is planned.

## R-12 — Content schema churn

**Mitigation.** Content has a `content_version`; world databases store the
version they were created with. Loaders reject unknown future versions and
migrate older ones with explicit tests. Content IDs are stable and never reused.

## R-13 — Dependency breakage

**Mitigation.** Lockfile committed; no auto-upgrades; one dependency review per
phase; libp2p and keyring isolated behind small wrapper modules so a
replacement touches one file each.

## R-14 — Chat and social abuse

**Mitigation.** Local block list, mute, report to host, host moderation tools
(kick, ban, delete message from the world log), rate limits. Public chat is
visible to all world members and to the host; the UI says so before joining.
No central moderation exists without a central service; hosts are responsible
for their worlds. This is documented in SECURITY.md.
