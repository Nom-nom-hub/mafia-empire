# Networking Design

Status: Stage 1 baseline. Wire types will be implemented in `crates/me-net`
(Agent 1) from Phase 8. Protocol IDs and message shapes here are the contract.

## 1. Principles

- **No central servers.** No paid bootstrap, relay, matchmaking, account or
  state service. Reachable nodes (bootstrap, relay) are optional, self-hosted
  or community-hosted.
- **Host-authoritative.** One host owns the world state and its SQLite file.
  Clients send signed intents and receive signed, chained commits.
- **All peer input is untrusted.** Every message is length-capped, decoded into
  a strict typed struct, validated, rate-limited and authorized before use.
- **Versioned from day one.** Transport identity, protocol version, rules
  version and content hash are checked at handshake.
- **Honest state.** A world with no host online is paused. A relayed
  connection is shown as relayed. A failed NAT traversal is shown as failed.

## 2. Identity

- A player identity is an Ed25519 keypair. The libp2p peer ID is derived from
  the public key. The same key signs intents and commits.
- Private keys live in Windows Credential Manager (via `keyring`), never in a
  world database, snapshot, log or message.
- A world has a **host key chain**: the genesis host key, plus one handover
  record per host change. Clients trust the genesis key from the invite or the
  signed world announcement, then verify each handover.
- A player key is per installation profile; a player can have one character
  per world.

## 3. Transport and libp2p stack

| Layer | libp2p module | Use |
| --- | --- | --- |
| Transport | QUIC (`/ip4/.../udp/.../quic-v1`) | All connections: streams and datagrams not used |
| Encryption | QUIC TLS 1.3 with libp2p peer auth | Transport security, peer ID binding |
| Relay | circuit relay v2 client, and server in node mode | Fallback path when direct fails |
| Hole punching | DCUtR | Direct QUIC upgrade through a relay |
| Address discovery | identify, AutoRelay | Exchange listen addresses, learn relayed addresses |
| Local discovery | mDNS | LAN worlds, Friends mode |
| Global discovery | Kademlia DHT (server for nodes, client for players) | Find bootstrap peers, relay candidates, world providers |
| Pub/sub | GossipSub (floodsub disabled, strict signing) | World directory announcements, world chat and presence |
| Direct requests | request-response or length-prefixed streams on `/mafia-empire/rpc/1.0.0` | Sync, snapshots, intents, direct messages |
| Liveness | ping, idle connection timeout | Drop dead peers, show accurate online state |

Connection order for a peer:
1. Direct QUIC dial to known addresses (invite, cached addresses, DHT).
2. mDNS (LAN).
3. Relay reservation and DCUtR hole punch.
4. Relayed QUIC circuit.
5. Failure with a typed reason shown in the UI.

Only direct or relayed QUIC is used. IPv6 is used when available and is
preferred for hole punching. The QUIC-only choice is deliberate per the brief;
networks that block UDP entirely cannot connect directly and will show
`cannot connect` unless a relay on a reachable address is available.

## 4. Protocol versioning and compatibility

Every protocol ID carries a major version, for example
`/mafia-empire/rpc/1.0.0` and `/mafia-empire/gossip/world/1.0.0`.

The first message on every direct stream is `Hello`:

```
Hello {
  protocol: "1.0.0",        // semver of the wire protocol
  rules_version: 1,         // integer, bumped on rule changes that alter outcomes
  content_hash: "<blake3>", // content pack hash
  world_id: "<uuid>",       // nil for discovery-level calls
  features: ["snapshot-v1", "handover-v1"],
  nonce: "<16 bytes hex>",
  player_id: "<peer id>",
  sig: "<ed25519 over canonical Hello without sig>"
}
```

Rules:
- Major mismatch → reject with `incompatible_protocol`. The UI says which
  version the host runs.
- Same major, different minor → allow if every required feature is present.
- `content_hash` must match for joining a world. Cosmetic content changes are
  never made; content packs are versioned as a whole. A mismatch → clear
  message "host runs content X, you run Y" with no join.
- The server replies `HelloAck { protocol, world_id, host_id, epoch, head_seq,
  head_hash, features, sig }`. A client verifies the host signature chain.
- Unknown fields in signed messages are rejected (`deny_unknown_fields`).
  Unknown fields in unsigned control messages are ignored only if the feature
  list allows it.

## 5. Serialization

- Wire messages are UTF-8 JSON with fixed struct field order, no floating
  point numbers, integer timestamps and money in cents. Signed and hashed bytes
  are the canonical JSON encoding produced by our serializer from the typed
  struct (field order fixed by declaration; no maps with dynamic key order).
- A 4-byte big-endian length prefix precedes every frame. The reader rejects a
  frame larger than the per-message cap **before** allocating the buffer.
- Depth limit 16, string limit and collection limits per message type.
- Decode failures are counted per peer and never panic.
- Database snapshots and state blobs are binary (the snapshot table format),
  hashed with BLAKE3.

### Size caps (defaults)

| Message | Cap |
| --- | --- |
| Control / Hello / HelloAck | 8 KiB |
| Intent | 16 KiB |
| Commit (small, up to 64 events) | 256 KiB |
| Snapshot chunk | 1 MiB; snapshot total 64 MiB |
| Chat message | 2 KiB (text), 500 chars |
| Direct message | 4 KiB, 1000 chars |
| GossipSub message | 4 KiB |
| RPC request | 16 KiB |

## 6. World sync protocol (direct RPC)

RPC is request/response over one stream per call (or a small multiplexed pool).
Every request and response is correlated by `request_id` and bounded by a
timeout (default 10 s; snapshot chunk 30 s).

| Method | Direction | Purpose |
| --- | --- | --- |
| `world.info` | client → host | Metadata: name, mode, content hash, rules, epoch, head, player count |
| `join.request` | client → host | Password proof, character name or existing character, client version |
| `join.result` | host → client | Accepted with character summary, or a typed reject reason |
| `sync.snapshot` | client → host | Snapshot chunks from a given `snapshot_id` and offset |
| `sync.commits` | client → host | Commits after `seq` (backfill), capped count |
| `intent.submit` | client → host | One signed player intent |
| `intent.result` | host → client | Accepted (commit seq) or rejected (reason code) |
| `presence` | host → client | Roster, online state, world status (also pushed on change) |
| `handover.get` | client → peer | Fetch the latest signed handover record and checkpoint proof |
| `dm.send` | peer → peer | Direct message (host relays if no direct path) |
| `ping` | both | Liveness and measured latency |

### Commit format

```
Commit {
  world_id, epoch: u32, seq: u64, prev_hash: [u8;32],
  tick: u64,
  events: Vec<GameEvent>,        // semantic events, already visibility-filtered? No: see below
  recipients: Vec<PlayerId>,     // who receives this commit
  state_hash: [u8;32],           // hash of canonical authoritative state after this commit
  host_sig: Signature,           // over canonical commit without host_sig
}
```

- `seq` starts at 1 after the genesis snapshot; `prev_hash` is the hash of the
  previous commit (`state_hash` field included). Epoch starts at 0 and changes
  only on handover.
- A commit covers one transition (a player command or one tick batch).
- **Visibility:** the host sends each client only the events that client is
  allowed to see, plus shared events. A separate `commit.digest` (seq,
  prev_hash, state_hash, host_sig, event_count) is sent to all clients so
  everyone can verify the chain. Clients verify digest signatures for all
  commits and full event signatures for the commits they receive. `state_hash`
  is the authoritative-world hash and is used for replica verification; clients
  cannot recompute it without hidden state, so they verify signatures and
  continuity instead. This is stated honestly: a client trusts the host for
  correctness of hidden state, but can detect forks and tampering.
- Clients apply events to their **replica** (their visible world view). A
  client's read models are built from the replica.

### Join flow

1. Client connects, exchanges `Hello`/`HelloAck`, verifies host key chain.
2. Client calls `world.info`; checks protocol, rules, content hash.
3. Client calls `join.request` with password proof (salted hash verified by
   the host; password never sent in clear; compare constant-time on the host).
4. Host accepts or rejects (`wrong_password`, `banned`, `world_full`,
   `name_taken`, `incompatible_content`, `world_paused`).
5. Host sends the current snapshot (chunked, BLAKE3 verified) or the genesis
   snapshot plus commits if the client already has a recent one.
6. Client verifies the snapshot hash against the host signature at `head_seq`
   and applies commits with `seq > snapshot.seq`.
7. Client is live: receives commit digests and its visible events, presence
   updates, chat on the world GossipSub topic.

### Reconnect and backfill

On reconnect the client sends `sync.commits` with its last applied `seq` and
epoch. The host sends up to 500 commits; if the gap is larger or the epoch
changed, the host sends a fresh snapshot. A client never applies a commit with
a gap or with a different epoch without a handover chain.

### Intent flow

1. Client builds `Intent { world_id, epoch, player_id, session_id, nonce: u64,
   intent_id: [u8;16], command: GameCommand, sig }`.
2. `nonce` is monotonic per session and per peer. `intent_id` is random and
   unique; the host keeps a per-player dedup window (last 4096 IDs) and returns
   the original result for a duplicate (idempotent retry).
3. Host checks: signature, session, nonce freshness, rate limit, epoch,
   character ownership, then runs `me-core::validate` + `apply`.
4. Accepted → host posts the commit and replies `intent.result { ok, seq }`.
   Rejected → `intent.result { err: code }`; nothing is posted.
5. The host never trusts client-computed prices, rewards, success rolls or
   timestamps. The intent names the action and its parameters; the engine
   computes the outcome.

## 7. Gossip topics

| Topic | Content |
| --- | --- |
| `/mafia-empire/directory/1.0.0` | Signed world announcements (see below) |
| `/mafia-empire/world/<world_id>/chat/1.0.0` | World chat, signed, rate-limited, 2 KiB max |
| `/mafia-empire/world/<world_id>/presence/1.0.0` | Presence beacons from the host and members (heartbeat 30 s) |
| `/mafia-empire/world/<world_id>/org/<org_id>/1.0.0` | Org chat, encrypted to org members' keys (see SECURITY) |

GossipSub is configured with message signing, strict validation, a topic
score and a max message size. Only the host's presence beacon can change
"live/paused" state; client beacons only show presence.

### World announcement (directory)

```
WorldAnnouncement {
  world_id, name, description_hash, mode: "friends" | "public",
  host_id, host_addrs: [...], relay_addrs: [...],
  content_hash, rules_version, protocol_major,
  players_online, players_max, has_password: bool, region_hint, language,
  issued_utc_ms, expires_utc_ms,      // 10 min lifetime, re-announced every 3 min
  host_sig
}
```

- Clients accept an announcement only if the signature verifies against the
  host key in the announcement, the world ID matches, and it is not expired.
- `players_online` is reported by the host and marked "reported by host" in the
  UI. It is not verified.
- The directory topic is best-effort. The browser shows "search incomplete"
  when it has few peers or no bootstrap connection.

## 8. Discovery layers

1. **Direct invite:** a string that encodes world ID, host peer ID, host
   multiaddrs (LAN and public), relay hints and the host key fingerprint. A
   friend pastes it (or receives it over a DM) and connects without any DHT.
2. **LAN:** mDNS service `_mafia-empire._udp` with world ID and host peer ID.
3. **Directory gossip:** announcements as above. A client joins the topic and
   asks connected peers for recent announcements.
4. **DHT:** Kademlia is used to find bootstrap nodes, relay candidates, and
   peers that recently announced a given world (provider records keyed by
   `blake3(world_id)`). Provider records are advisory; the client still
   verifies the host signature.
5. **Bootstrap list:** user-editable in Settings; starts with community nodes
   if any exist, otherwise empty. A world can be joined by invite with no
   bootstrap node.

## 9. NAT traversal and relay

- Direct QUIC dial first. Hosts listen on all interfaces and advertise LAN and
  public addresses.
- If the host is behind NAT, it makes a relay reservation at the best
  reachable relay (self-hosted node, community node, or a world member with a
  public address). The reserved relayed address goes into the invite and the
  announcement.
- Clients connect through the relay, then both sides attempt DCUtR hole
  punching; on success the connection upgrades to direct and the relay is
  released.
- The UI shows `direct`, `relayed (slower)`, `connecting`, `cannot connect`
  plus measured latency. A relayed host is limited by relay bandwidth, stated
  in the Multiplayer screen.
- Relays forward bytes only; they cannot read mutable state? They can see the
  QUIC-encrypted traffic of the circuit they carry only as opaque relayed
  streams, not decrypt it (circuit relay v2 preserves end-to-end encryption).

## 10. Host migration protocol

- **Checkpoint:** every 30 commits, on clean shutdown and on pause, the host
  writes `Checkpoint { epoch, seq, state_hash, snapshot_hash, snapshot_id,
  host_sig }` and serves the snapshot to replicas (`sync.snapshot` at the
  checkpoint). Each connected client verifies `snapshot_hash` against the
  checkpoint signature and stores it as a replica.
- **Detection:** clients notice host loss by ping timeout (10 s) or gossip
  presence expiry (45 s).
- **Election:** among connected peers that hold a verified replica at the
  highest known `head_seq` of the current epoch, candidates are ranked by
  (has public reachable address, lowest median latency to peers, lowest peer
  ID). The top candidate proposes a handover.
- **Handover record:**
  `Handover { world_id, prev_epoch, new_epoch = prev_epoch + 1, head_seq,
  head_hash, new_host_id, new_host_addrs, members: Vec<PlayerId>,
  sigs: Vec<(PlayerId, Signature)> }`.
  It is valid when signed by the new host and by a strict majority of the
  members present in the last host presence list that are still online and
  hold the verified head. The handover is published on the world GossipSub
  topic and gossiped among members.
- **Resume:** the new host rebuilds state from its verified snapshot at
  `head_seq`, sets `seq = head_seq + 1` in the new epoch, and signs commits
  with its own key. Clients verify the handover chain from the genesis host key
  and then follow the new host.
- **Conflict:** two valid handovers for the same `prev_epoch` are resolved by
  the higher number of distinct valid member signatures, then by the lower
  `new_epoch` host peer ID. A client that sees a handover with a higher
  `new_epoch` for a chain it follows switches. Two divergent chains at the same
  epoch cause the client to pause and show "conflicting histories" with both
  heads.
- **Lagging peer:** a peer whose replica is behind the head cannot be elected.
  If no online peer has the verified head, the world pauses and shows the last
  confirmed state to everyone; members may accept a rollback to an older
  checkpoint by explicit majority vote, which is recorded as an epoch.
- **Host returns:** a returning old host syncs from the new host like any
  client.

## 11. Rate limits and connection limits

Token buckets per peer, refilled per second; host-side counters are
authoritative.

| Action | Limit (default) |
| --- | --- |
| Intents per player | 10 per 10 s, burst 20; engine rules also gate by energy/cooldown |
| Chat messages | 5 per 10 s, burst 10; identical message repeat dropped |
| Direct messages | 20 per minute per recipient pair |
| RPC requests | 60 per minute per peer |
| `sync.snapshot` | 1 session per 5 min per peer, 4 concurrent chunks |
| Join attempts per peer | 5 per minute, then 15 min cool-down |
| World chat from non-members | rejected |
| Inbound connections | 64 per peer, 256 total (configurable by host) |
| Banned peer reconnect | dropped before handshake completes |

Violations increment a peer strike counter; repeated violations get a temporary
drop, then a host ban (by peer ID, persisted in world admin).

## 12. Direct messages, friends, presence

- Friend requests and DMs are peer-to-peer. If no direct connection exists,
  the message is sent through the world host if both are in that world, else
  it waits in a local outbox and is delivered on the next connection (bounded
  queue, expires after 7 days).
- DMs from a peer not in friends or in the same world go to a "message
  requests" list.
- Presence: friends who share a world or a direct connection show online with
  the last seen time. There is no global presence without a connection.
- Blocked peers are dropped at the transport layer by peer ID.

## 13. Failure states exposed to the UI

| State | Meaning |
| --- | --- |
| `live` | Connected to host, commits flowing |
| `connecting` | Dial, relay or handshake in progress |
| `relayed` | Connected through a relay |
| `paused_no_host` | No host online; world paused |
| `reconnecting` | Connection lost, retrying with backoff (1, 2, 4, 8, 16, 30 s) |
| `incompatible` | Protocol, rules or content mismatch (with details) |
| `banned` / `rejected` | Host refused entry (with reason) |
| `conflicting_history` | Two valid chains at the same epoch |
| `cannot_connect` | All paths failed (with the last error) |

## 14. Honest limits

- Kademlia and the directory are best-effort discovery. Without any reachable
  node there is no cross-internet discovery; direct invite and LAN still work.
- A relay costs bandwidth. Zero-cost relays are volunteers and can disappear.
- A client cannot verify hidden state, only signatures and chain continuity.
- A host can refuse service to anyone. There is no appeal beyond leaving the
  world and reporting the host in the community list (a local, user-managed
  list).
- See [SECURITY.md](SECURITY.md) for the trust model and abuse cases.
