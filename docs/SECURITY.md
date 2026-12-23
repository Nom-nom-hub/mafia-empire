# Security and Trust Model

Status: Stage 1 baseline. Reviewed against the implementation in Phase 10.
This document states both what is protected and what is **not**.

## 0. The honest summary

MAFIA EMPIRE is a peer-hosted game. There is no server, no central authority
and no consensus protocol. That gives real limits:

- **The host is trusted for fairness.** The host runs the rules and owns the
  state. A malicious host can censor players, change outcomes, hide events,
  lie about rolls or give its friends an advantage. Signed, hash-chained logs
  make tampering detectable after the fact by replicas and by anyone the host
  gives the log to, but they do not stop a host in real time.
- **A modified client is trusted only for its own inputs.** It can submit any
  intent it likes; the host validates and rejects illegal ones. It cannot see
  hidden state because the host sends only what that player may see. It can
  automate clicking within rate limits. That is a cheat in the social sense
  and cannot be prevented on the player's own machine.
- **Collusion cannot be prevented.** Two players or a player and an AI
  organization can trade favours off-platform, throw a war, or share hidden
  information by voice chat. Ledger visibility helps honest hosts spot
  suspicious patterns. It is not proof.
- **Free identities mean Sybil identities.** Anyone can create unlimited
  Ed25519 keys. Per-world ban lists and earned reputation raise the cost of
  casual abuse. They do not stop a determined attacker.
- **Solo saves can be edited by the player.** A checksum detects casual edits.
  Solo cheating affects only the player's own world. We do not claim anticheat.
- **P2P replication is not cheat-proof consensus.** Never describe it as such.

What we do protect, and how, is in the rest of this document.

## 1. Assets to protect

| Asset | Protection goal |
| --- | --- |
| Player private key | Never exposed, logged, transmitted, or written to world DB or snapshots |
| World state and ledger | Detect tampering; reject invalid transitions; no dupe or negative balance |
| Intent authenticity | Only the key owner can act for that player; no replay |
| Hidden information (other players' hands, evidence, war plans) | Sent only to players allowed to see it |
| Local profile, friends, blocks, saved worlds | Integrity at rest; safe backups |
| Players on public worlds (chat safety, unwanted contact) | Block, report, mute, host moderation |
| The host and clients against hostile peers | Bounded parsing, rate limits, timeouts, no panics |
| The user's Windows machine | Tauri CSP and capabilities, no remote content, no shell access |

## 2. Threat actors

1. A hostile peer in a world (member or joiner).
2. A hostile host (world owner).
3. A modified client (automation, illegal intents, memory reading of its own
   process).
4. A colluding group of players.
5. A spamming or harassing user on a public world.
6. A hostile relay or bootstrap node (can refuse service, observe metadata,
   inject or drop messages).
7. A local attacker with access to the user's Windows session.

## 3. Identity and key storage

- One Ed25519 keypair per profile. Public key = peer ID = signer identity.
- Private key is stored in Windows Credential Manager under a service/account
  name, through the `keyring` crate. The app data folder holds only
  `{ player_id, public_key, created_utc_ms }`.
- The key is loaded into memory only when the network or signing needs it.
  Memory holding key material is zeroized after use (`zeroize`).
- The key never enters a log line, error message, panic message, world database,
  snapshot, backup, telemetry (there is none) or network payload. A clean-room
  test checks logs, DB files and snapshot blobs for the key bytes.
- Optional recovery export (Phase 10): an encrypted file with Argon2id key
  derivation and XChaCha20-Poly1305. The player supplies the passphrase. No
  recovery service exists; a lost key and no export means a lost identity.
- A character in a world is bound to the player's public key. Changing the
  installation key does not transfer characters unless the host has an
  explicit admin transfer action, logged.
- Host keys are generated per world when the world is hosted, stored the same
  way, and their public chain is given to members in the invite and handover
  records.

## 4. Untrusted input handling

Every byte from a peer, a file, or the webview is untrusted until validated.

- **Framing:** 4-byte length prefix, checked against the cap before
  allocation. Depth limit 16. Per-type string and collection limits.
- **Decoding:** strict typed deserialization. Signed messages reject unknown
  fields. Unknown enum variants are rejected, not defaulted.
- **Validation order:** signature → version/epoch → session/nonce → rate limit
  → schema and business rules → apply. A failure at any step changes nothing.
- **No panics:** no `unwrap`, `expect`, `panic!`, slice indexing or integer
  division without a checked path on peer-controlled data. Integer arithmetic
  on money uses checked operations with typed overflow errors.
- **Bounded work:** snapshot chunks, commit batches (64 events), backfill (500
  commits), intent dedup window (4096), chat history, outbox queue (1000
  entries, 7-day expiry). Every loop over peer data has a bound.
- **Errors to UI:** stable error codes only; no raw peer strings rendered as
  markup.

## 5. Intents, signatures and replay protection

- Every intent is signed by the player key over the canonical intent fields:
  `world_id, epoch, player_id, session_id, nonce, intent_id, command`.
- `session_id` is random per connection session; `nonce` is a monotonic
  counter per session. The host rejects a nonce that is not greater than the
  last accepted nonce for that session.
- `intent_id` is a random 128-bit value. The host keeps the last 4096 results
  per player and answers a duplicate with the original result (idempotent
  retry after a lost reply). This prevents double-spend on retry and stops
  replay of old intents.
- The host binds the session to the peer ID from the authenticated transport.
  A signature from another key is rejected even if the session fields match.
- Intent commands carry no outcome data. Prices, success rolls, rewards and
  cooldowns are computed by the host engine from authoritative state.
- A peer cannot submit an intent for another player's character, another
  world, or an old epoch.

## 6. Host authority, verification and detection

**What the host controls:** the world database, the tick clock, the rules
execution, which commits each player sees, who may join, and the ban list.

**What clients can verify:**
- Every commit digest is signed by the host key of the current epoch and
  chains to the previous digest through `prev_hash`. A missing sequence number
  or a broken hash chain is detected immediately.
- Every handover to a new host is co-signed by a majority of online members
  holding the verified head, and the chain starts at the genesis host key from
  the invite or signed announcement.
- The snapshot hash at a checkpoint matches the signed checkpoint.
- A client's own events and its own declared results are checked against
  client-visible rules before applying to the local replica; a mismatch flags
  `rule_mismatch` for that commit and notifies the player. The host can still
  produce a self-consistent but unfair result; this catches only dishonest
  outcomes that contradict visible rules.
- Replicas (players holding checkpoints) give an independent record of the
  history. The World Administration screen lets a host export a signed evidence
  bundle (commits + checkpoints + ledger refs) for disputes.

**Recourse for a player:** leave the world, keep the local log as evidence,
and report the world in the community list (local and user-managed). There is
no central ban authority.

## 7. Modified clients

- The engine does not run on the client in a hosted world. A modified UI can
  only send intents, and the host limits and validates them.
- Hidden information is not present on the client. A player who reads their
  own process memory sees only data the host already chose to send them.
- Automation within rate limits is possible. Hosts can set stricter per-player
  intent limits, kick, and ban.
- A modified host is covered in section 6. Nothing here prevents it.

## 8. Collusion and Sybil

- Ledger and war actions visible to the host in World Administration assist
  review. Hosts can flag and freeze a transaction pending review; the freeze
  and its reason are logged and visible in reports.
- Self-trade (same player or same org on both sides) is rejected.
- Reputation is earned inside a world and travels with the character only if
  the host of the new world accepts an import (Phase 9+, explicit and logged).
- World passwords are stored as salted password hashes (Argon2id) in the world
  database, never plaintext, and are compared in constant time on the host.
- Bans are by peer ID per world. They are not global.

## 9. Chat and social safety

- Chat is visible to all members of the channel and to the host. The UI states
  this when a player first opens public chat.
- Blocking drops messages and connection attempts from a peer ID locally.
  Muting hides a peer's messages. Reporting sends a report to the host's
  moderation queue (and is stored locally).
- Host tools: delete a message from the world view, mute, kick, ban, disable
  world chat, set chat to members only.
- Org chat is encrypted to the public keys of current org members
  (X25519 from Ed25519 keys via conversion, or a per-org symmetric key wrapped
  to each member's key). A member who leaves cannot read new messages. The
  host relays ciphertext and cannot read org chat unless it is a member.
  Key rotation happens on every membership change.
- Direct messages are encrypted to the recipient key. Store-and-forward through
  a host is ciphertext only.
- No central moderation exists. Public world hosts are responsible for their
  worlds; players choose hosts.

## 10. Network hardening

- Connection caps (per peer and total), handshake timeout 10 s, idle timeout
  60 s (120 s relayed), RPC timeout 10 s (snapshot chunk 30 s).
- Rate limits per [NETWORKING.md](NETWORKING.md) section 11; strikes lead to
  temporary drop and then host ban.
- GossipSub: message signing on, strict validation, max size, topic score to
  limit mesh flooding, no floodsub.
- No reflection or amplification: no message causes a larger reply than its
  own bounded request; snapshot requests are authenticated and limited.
- Kademlia: only valid, dialable multiaddrs are inserted; records are
  advisory and verified (hosts sign announcements).
- Relay and bootstrap nodes see connection metadata (peer IDs, addresses,
  timing and message sizes) and the topics a peer subscribes to. They cannot
  read direct QUIC streams, DMs or org chat. They can refuse service or drop
  messages. Treat them as untrusted infrastructure.

## 11. Desktop application hardening (Tauri)

- No remote content: the webview loads only bundled local assets. No remote
  URLs in the CSP (`default-src 'self'`; no `unsafe-eval`; images from self and
  bundled asset scheme only).
- Capabilities: only the core commands the app uses. No shell open, no
  arbitrary filesystem commands, no HTTP plugin to arbitrary hosts, no global
  event emit to unauthorized windows. One window.
- All commands validate arguments in Rust before calling `me-app`; the
  frontend is not trusted to enforce rules.
- Drag-and-drop of files and custom protocol handlers are disabled unless a
  feature explicitly needs them.
- Auto-update is not used (no update server). Releases are manual downloads
  with checksums.
- Release artifacts are built from a clean tree with lockfiles; no npm
  lifecycle scripts from untrusted packages; dependency review at each phase.

## 12. Data at rest

- World databases and profile data are not encrypted at rest. File permissions
  rely on the Windows user profile. The UI says so in Settings → Data.
- Backups are copies of the same files, created by an explicit user action,
  stored where the user chooses.
- Logs: rolling, size-capped, no private keys, no chat contents at info level,
  no passwords, no full intent payloads above debug (debug off by default).

## 13. What an attacker can still do (accepted risks)

| Attack | Status |
| --- | --- |
| Malicious host cheats or censors | Accepted. Detectable in part by chain and replicas; cannot be prevented |
| Host withholds a player's events | Accepted; player sees gaps in their own results, can leave |
| Modified client automates within limits | Accepted; host limits, kick, ban |
| Collusion, thrown wars, off-platform deals | Accepted; social and host moderation |
| Sybil peers creating many keys | Accepted; per-world bans and earned reputation |
| Solo save editing | Accepted; only affects the player's own world |
| Relay or bootstrap node down, slow or dropping | Accepted; direct or other relays; UI shows state |
| Hostile relay collects metadata | Accepted; use a trusted or self-hosted relay |
| Local attacker with the user's Windows session | Out of scope; OS-level protection applies |
| DoS from many peers | Mitigated by caps and limits, not eliminated on a home connection |
| SmartScreen warning on unsigned installer | Accepted; checksums published |

## 14. Reporting a vulnerability

Teck is the security contact for now. A `SECURITY.md` at the repository root
will carry the private reporting channel once one is chosen (for example a
GitHub security advisory on the public repository). Do not open a public issue
for a key leak, signature bypass or remote crash. Target response: confirm
within 72 hours, fix in the next phase or a hotfix release, credit in release
notes unless the reporter prefers otherwise.

## 15. Security acceptance checks (Phase 10)

- Tampered commit signature, broken hash chain, wrong epoch → rejected, no
  state change.
- Replayed intent, nonce reuse, duplicate `intent_id` → duplicate returns the
  original result once; replay of old nonce → rejected.
- Oversized frame, deep nesting, unknown fields in signed messages, invalid
  UTF-8 → rejected before large allocation, no panic (fuzz 60 s per decoder).
- Illegal commands (foreign character, negative price, impossible upgrade,
  spend above balance) → typed reject, nothing posted.
- Forged handover without majority → ignored; lagging peer election → refused.
- Key bytes absent from logs, DB, snapshots, crash output, wire capture (test).
- Org chat ciphertext not readable by a non-member host (test).
- Tauri capability review: no command can read arbitrary files, spawn
  processes, or load remote content.
