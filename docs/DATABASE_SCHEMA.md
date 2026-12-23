# Database Schema (SQLite)

Status: Implemented in `crates/me-store` as schema v3 (`migrations/world/0001_init.sql`, `0002_game.sql`, `0003_rival_temperament.sql`) from Phase 10. Phase 11 added no schema migration: guard posts, raid history and the last rival raid tick live in the version 9 `WorldSave` JSON payload inside `snapshots`/`saves`, and rival AI businesses use the existing `businesses` and staff tables. Phase 12 also adds no schema migration: payload version 10 appends `guard_officers`, `guard_counter`, `war_states`, `war_history` and `last_player_raid_tick` to the `WorldSave` JSON inside `snapshots`/`saves`, and migrates version 9 guard post counts to named tier-1 officers on load. Phase 13 also adds no schema migration: payload version 11 appends `district_heat`, `investigations`, `police_log`, `notoriety`, `lay_low_until_tick`, `last_lay_low_tick`, `last_bribe_tick`, `lawyer_until_tick`, `last_lawyer_tick`, `business_shutdowns`, `crew_running_until_tick`, `last_case_lawyer_tick` and `last_fixer_tick` to the `WorldSave` JSON inside `snapshots`/`saves`, and migrates version 10 saves (detected by the trailing `,"districtHeat":` marker) with serde defaults on load. Phase 14 also adds no schema migration: payload version 12 appends `run_end`, `player_hold_days`, `rival_hold_days`, `collapse_days`, `jail_days_served`, `clean_days`, `milestones`, `legacy_runs`, `peak_city_control_bps`, `stretch_hold_days` and `pending_celebrations` to the `WorldSave` JSON inside `snapshots`/`saves`, and migrates version 11 saves (detected by the trailing `,"runEnd":` marker) with serde defaults, clamping hold and collapse streaks to their caps on load.
Column lists are the contract; exact SQL types are in that migration. The profile
database (section 3) is not implemented yet.

## 1. Files and conventions

| File | Location | Contents |
| --- | --- | --- |
| `profile.db` | `<app_data>/profile.db` | Local settings, known worlds, friends, blocks, UI preferences, outbox |
| `worlds/<world_id>.db` | `<app_data>/worlds/` | One complete world: state, ledger, history, snapshots, moderation |
| `logs/` | `<app_data>/logs/` | Rolling text logs (not SQLite) |

Conventions:
- SQLite with `rusqlite` (bundled). `PRAGMA journal_mode=WAL`,
  `foreign_keys=ON`, `synchronous=NORMAL` for world DBs, `busy_timeout=5000`.
- IDs are UUIDv7 text (time-ordered) unless noted. Content IDs are short text
  keys from the content pack (for example `crime.pickpocket`).
- Times are `INTEGER` UTC milliseconds. Ticks are `INTEGER`. Money is
  `INTEGER` cents. Percentages are basis points.
- Booleans are `INTEGER` 0/1 with `CHECK (x IN (0,1))`.
- Every table has a primary key. Every foreign key is indexed.
- JSON columns hold validated, versioned DTOs only, never whole game state
  used for logic (the engine needs typed columns for anything it queries or
  updates). Exceptions: `snapshot_blobs.payload` (canonical state) and
  `content_refs.params`.
- No deletion of ledger rows. Voiding is a new reversing transaction.
- Schema version: `PRAGMA user_version`. Migrations are `migrations/world/NNNN_name.sql`
  and `migrations/profile/NNNN_name.sql`, applied in one transaction each.
  Forward-only in normal use. Every migration has a test from the previous
  version with a fixture database.

## 2. World database

### 2.1 Meta and integrity

| Table | Columns | Notes |
| --- | --- | --- |
| `world_meta` | `key TEXT PK, value TEXT NOT NULL` | `world_id`, `name`, `mode`, `seed`, `rules_version`, `content_version`, `content_hash`, `created_utc_ms`, `tick`, `now_ms`, `max_seen_utc_ms`, `epoch`, `head_seq`, `head_hash`, `genesis_host_pubkey`, `host_password_hash`, `settings_json` |
| `players` | `player_id TEXT PK, public_key BLOB NOT NULL, display_name TEXT, role TEXT (player/host), joined_utc_ms, last_seen_utc_ms, online INTEGER, reputation INTEGER, banned INTEGER, ban_reason TEXT, ban_utc_ms` | `role` covers host-only rights |
| `host_keys` | `epoch INTEGER PK, host_id TEXT, public_key BLOB, addrs_json TEXT, handover_json TEXT, activated_utc_ms` | Host key chain; epoch 0 is genesis |
| `moderation_actions` | `id TEXT PK, actor_player_id, action TEXT (kick/ban/unban/mute/delete_message/freeze_tx), target_player_id, ref_id TEXT, reason TEXT, tick INTEGER, created_utc_ms` | Audit trail of host actions |
| `_migrations` | `version INTEGER PK, name TEXT, applied_utc_ms INTEGER` | Mirrors `user_version`; readable audit |

### 2.2 Characters, progression

| Table | Columns | Notes |
| --- | --- | --- |
| `characters` | `id TEXT PK, player_id TEXT FK, name TEXT NOT NULL, background TEXT, level INTEGER, xp INTEGER, rank_id TEXT, rank_xp INTEGER, attribute_points INTEGER, skill_points INTEGER, health INTEGER, health_max INTEGER, energy INTEGER, energy_max INTEGER, cash_account TEXT, bank_account TEXT, city_id TEXT, jail_until_tick INTEGER, wanted_city_id TEXT, title TEXT, portrait_id TEXT, emblem_json TEXT, created_tick INTEGER, updated_tick INTEGER, UNIQUE(world_id concept: player_id, name)` | One per player per world; `rank_id` is a criminal rank content ID |
| `character_attributes` | `character_id TEXT, attribute_id TEXT, value INTEGER, PRIMARY KEY (character_id, attribute_id)` | 9 rows per character |
| `character_skills` | `character_id TEXT, skill_id TEXT, rank INTEGER, PRIMARY KEY (character_id, skill_id)` | 0/absent = not learned |
| `character_records` | `character_id TEXT PK, crimes_done, crimes_failed, money_earned, money_lost, wars_won, wars_lost, arrests, districts_held, elections_won, betrayals, kills (abstract), days_active, season_points` | Lifetime counters for the record |
| `character_titles` | `character_id TEXT, title_id TEXT, granted_utc_ms, PRIMARY KEY (character_id, title_id)` | Cosmetic season/achievement titles |
| `achievements` | `character_id TEXT, achievement_id TEXT, progress INTEGER, unlocked_tick INTEGER, claimed INTEGER, PRIMARY KEY (character_id, achievement_id)` | Progress is updated by triggers |
| `discoveries` | `id TEXT PK, character_id TEXT, discovery_id TEXT, source_op_id TEXT, discovered_tick INTEGER, UNIQUE (character_id, discovery_id)` | Intel, blueprints, contacts |

### 2.3 Inventory, items, vehicles

| Table | Columns | Notes |
| --- | --- | --- |
| `items` | `instance_id TEXT PK, item_def_id TEXT NOT NULL, owner_type TEXT (character/org/escrow), owner_id TEXT, quantity INTEGER (stackable), condition INTEGER, equipped_slot TEXT, location_property_id TEXT, acquired_tick INTEGER, version INTEGER` | Non-stackable unique instances get quantity 1; dupe protection uses `instance_id` + owner + version |
| `item_usage_log` | `id INTEGER PK AUTOINCREMENT, instance_id, item_def_id, character_id, action (use/equip/unequip/consume/transfer/lose), qty, tick, ref_id` | Audit |
| `vehicles` | `instance_id TEXT PK, vehicle_def_id TEXT, owner_type TEXT, owner_id TEXT, condition INTEGER, color TEXT, registration TEXT (fake/real), registration_valid INTEGER, location_property_id TEXT, assigned_role TEXT, acquired_tick INTEGER, version INTEGER` | Same ownership rules as items |
| `garage_slots` | `property_id TEXT, slot_index INTEGER, vehicle_instance_id TEXT, PRIMARY KEY (property_id, slot_index)` | Capacity by property |

### 2.4 Crime operations

| Table | Columns | Notes |
| --- | --- | --- |
| `crime_ops` | `id TEXT PK, character_id TEXT, crime_id TEXT, org_id TEXT NULL, district_id TEXT, status TEXT (planning/active/resolved/failed/cancelled), started_tick INTEGER, ends_tick INTEGER, resolve_at_ms INTEGER, cost_cents INTEGER, energy_spent INTEGER, success INTEGER NULL, outcome_json TEXT, report_id TEXT, heat_added INTEGER, evidence_case_id TEXT NULL, crew_assignment_json TEXT, version INTEGER` | `outcome_json` is the deterministic result record |
| `crime_crew` | `op_id TEXT, crew_member_id TEXT, role TEXT, contribution_bps INTEGER, result TEXT, PRIMARY KEY (op_id, crew_member_id)` | NPC crew on the op |
| `crime_cooldowns` | `character_id TEXT, crime_id TEXT, ready_at_tick INTEGER, PRIMARY KEY (character_id, crime_id)` | Prevents repeat abuse |

### 2.5 Crew (NPC specialists)

| Table | Columns | Notes |
| --- | --- | --- |
| `crew_members` | `id TEXT PK, owner_character_id TEXT, org_id TEXT NULL, name TEXT, role TEXT, skill_level INTEGER, wage_cents INTEGER, loyalty INTEGER, status TEXT (idle/on_op/injured/jailed/gone), hired_tick INTEGER, injury_until_tick INTEGER, jail_until_tick INTEGER` | Hire pool is generated deterministically from world seed + district + tick |
| `crew_training` | `id INTEGER PK AUTOINCREMENT, crew_member_id, skill_id, completed_tick, applied INTEGER` | Training queue |
| `crew_gear` | `crew_member_id TEXT, item_instance_id TEXT, PRIMARY KEY (crew_member_id, item_instance_id)` | Equipment held by a crew member |

### 2.6 Businesses and properties

| Table | Columns | Notes |
| --- | --- | --- |
| `businesses` | `id TEXT PK, business_def_id TEXT, owner_type TEXT (character/org), owner_id TEXT, city_id TEXT, district_id TEXT, name TEXT, tier INTEGER (0..4), status TEXT (operating/understaffed/raided/closed/for_sale), staff_json TEXT (role -> count), stock INTEGER, last_collected_tick INTEGER, next_income_tick INTEGER, purchase_cents INTEGER, upgrade_cents INTEGER, created_tick INTEGER, version INTEGER` | Revenue, upkeep and wages are computed by `me-core` from content + state |
| `business_ledger_daily` | `business_id TEXT, day INTEGER, gross_cents INTEGER, upkeep_cents INTEGER, wages_cents INTEGER, tax_cents INTEGER, net_cents INTEGER, PRIMARY KEY (business_id, day)` | Feeds Financial History and valuation |
| `properties` | `id TEXT PK, property_def_id TEXT, owner_type TEXT, owner_id TEXT, city_id TEXT, district_id TEXT, name TEXT, tier INTEGER, status TEXT (owned/leased/seized/for_sale/under_construction), purchase_cents INTEGER, lease_until_tick INTEGER NULL, storage_used INTEGER, storage_cap INTEGER, created_tick INTEGER, version INTEGER` | |
| `property_upgrades` | `property_id TEXT, upgrade_id TEXT, tier INTEGER, PRIMARY KEY (property_id, upgrade_id)` | |

### 2.7 Territory

| Table | Columns | Notes |
| --- | --- | --- |
| `districts` | `district_id TEXT PK, city_id TEXT, owner_org_id TEXT NULL, controller_type TEXT (none/org/ai), control_bps INTEGER, influence_json TEXT (actor_id -> influence), unrest_bps INTEGER, security_bps INTEGER, tax_bps INTEGER (if player-controlled), last_updated_tick INTEGER, policy_json TEXT NULL` | Static district stats (population, wealth, crime, opportunity, adjacency, polygon) come from content; runtime state lives here |
| `district_history` | `id INTEGER PK AUTOINCREMENT, district_id, tick, actor_id, action (invest/contest/defend/ally/negotiate/capture/lose/tax/policy/event), delta_bps INTEGER, note TEXT, war_id TEXT NULL` | Drives the District screen history and chart |
| `district_actions` | `id TEXT PK, district_id, actor_type, actor_id, target_org_id NULL, action TEXT, amount_cents INTEGER, control_delta_bps INTEGER, starts_tick INTEGER, ends_tick INTEGER, status TEXT, result_json TEXT NULL` | Multi-tick influence, contest and defense actions |

### 2.8 Organizations, diplomacy, war

| Table | Columns | Notes |
| --- | --- | --- |
| `organizations` | `id TEXT PK, name TEXT UNIQUE, tag TEXT UNIQUE, kind TEXT (player/ai), emblem_json TEXT, color TEXT (palette key), leader_character_id TEXT NULL, leader_ai_id TEXT NULL, city_hq TEXT NULL, treasury_account TEXT, prestige INTEGER, reputation INTEGER, upgrades_json TEXT, recruiting TEXT (open/approval/invite), recruiting_min_rank TEXT, announcement TEXT, successor_character_id TEXT NULL, created_tick INTEGER, version INTEGER` | Player and AI organizations share this table for uniform rules |
| `org_ranks` | `org_id TEXT, rank_index INTEGER, name TEXT, permissions_json TEXT (list of permission keys), spend_limit_cents INTEGER, is_leader INTEGER, PRIMARY KEY (org_id, rank_index)` | 10+ ranks per template; editable below leader |
| `org_members` | `org_id TEXT, character_id TEXT, rank_index INTEGER, joined_tick INTEGER, contribution_cents INTEGER, last_seen_utc_ms INTEGER, invited_by TEXT NULL, status TEXT (active/invited/on_leave), PRIMARY KEY (org_id, character_id)` | Roster |
| `org_applications` | `id TEXT PK, org_id, character_id, message TEXT, status TEXT (pending/accepted/rejected/withdrawn), created_tick INTEGER` | Recruitment |
| `org_invites` | `id TEXT PK, org_id, character_id, rank_index INTEGER, invited_by TEXT, status TEXT, created_tick INTEGER` | |
| `diplomacy` | `id TEXT PK, org_a_id TEXT, org_b_id TEXT, relation TEXT (neutral/friendly/allied/rival/at_war), set_by TEXT, since_tick INTEGER, expires_tick INTEGER NULL, UNIQUE(org_a_id, org_b_id)` | Store with `org_a_id < org_b_id` |
| `diplomatic_offers` | `id TEXT PK, from_org_id, to_org_id, kind TEXT (nap/alliance/trade/partition/ceasefire/peace), terms_json TEXT, status TEXT (pending/accepted/rejected/expired/withdrawn), created_tick INTEGER, expires_tick INTEGER` | |
| `wars` | `id TEXT PK, attacker_org_id, defender_org_id, casus_belli TEXT, declared_tick INTEGER, status TEXT (declared/active/ceasefire/ended), victory_condition_json TEXT, war_chest_attacker_account TEXT, war_chest_defender_account TEXT, attacker_score INTEGER, defender_score INTEGER, ended_tick INTEGER NULL, outcome TEXT NULL` | |
| `battles` | `id TEXT PK, war_id TEXT NULL, attacker_org_id, defender_org_id, target_type TEXT (district/business/property/convoy/hq/leader), target_id TEXT, district_id TEXT, objective TEXT, planned_tick INTEGER, resolve_tick INTEGER, budget_cents INTEGER, status TEXT (planned/active/resolved/cancelled), attack_value INTEGER, defense_value INTEGER, result_json TEXT, report_id TEXT` | Battle Planning writes `planned`; tick resolves |
| `battle_assignments` | `battle_id TEXT, actor_type TEXT (character/crew), actor_id TEXT, role TEXT (assault/support/defense/logistics/intel), force_value INTEGER, PRIMARY KEY (battle_id, actor_type, actor_id)` | |
| `treaties` | `id TEXT PK, war_id TEXT NULL, org_a_id, org_b_id, kind TEXT, terms_json TEXT, signed_tick INTEGER, broken_tick INTEGER NULL, broken_by TEXT NULL` | |
| `reports` | `id TEXT PK, kind TEXT (battle/crime/event/election/police/market/war_digest), title TEXT, body_json TEXT, created_tick INTEGER, visibility TEXT (player/org/world/host)` | |
| `report_reads` | `report_id TEXT, player_id TEXT, read_utc_ms INTEGER, PRIMARY KEY (report_id, player_id)` | Unread counts |

### 2.9 Economy and ledger

| Table | Columns | Notes |
| --- | --- | --- |
| `accounts` | `id TEXT PK, kind TEXT (wallet/bank/treasury/escrow/entity/bank_reserve/city/loan_principal/loan_interest/sink/source), owner_type TEXT NULL, owner_id TEXT NULL, city_id TEXT NULL, balance_cents INTEGER NOT NULL, balance_version INTEGER NOT NULL, credit_limit_cents INTEGER NOT NULL DEFAULT 0, CHECK(balance_cents >= -credit_limit_cents)` | Cached balances; the CHECK is the last line of defense |
| `ledger_transactions` | `id TEXT PK, tick INTEGER, created_utc_ms INTEGER, kind TEXT, actor_type TEXT, actor_id TEXT, ref_type TEXT, ref_id TEXT, idempotency_key TEXT UNIQUE, memo TEXT, reversed_by_tx_id TEXT NULL` | Immutable |
| `ledger_entries` | `id INTEGER PK AUTOINCREMENT, tx_id TEXT FK, account_id TEXT FK, direction TEXT (debit/credit), amount_cents INTEGER CHECK(amount_cents > 0)` | Sum debits = sum credits per tx (checked in code and in integrity check) |
| `loans` | `id TEXT PK, character_id TEXT, principal_account TEXT, interest_account TEXT, principal_cents INTEGER, remaining_cents INTEGER, rate_bps_per_day INTEGER, issued_tick INTEGER, due_tick INTEGER, status TEXT (active/overdue/repaid/defaulted), collateral_type TEXT NULL, collateral_id TEXT NULL` | |
| `transfers` | `id TEXT PK, from_account TEXT, to_account TEXT, amount_cents INTEGER, fee_cents INTEGER, tax_cents INTEGER, tx_id TEXT, created_utc_ms INTEGER` | User-facing transfer record |
| `wallet_history` | `id INTEGER PK AUTOINCREMENT, character_id TEXT, other_account TEXT, direction TEXT, amount_cents INTEGER, tx_id TEXT, tick INTEGER` | Feeds the Banking screen quickly |

### 2.10 Market, auctions, trades

| Table | Columns | Notes |
| --- | --- | --- |
| `market_listings` | `id TEXT PK, seller_type TEXT, seller_id TEXT, asset_type TEXT (item/vehicle/property/business), asset_instance_id TEXT NULL, asset_def_id TEXT, quantity INTEGER, price_cents INTEGER, status TEXT (active/sold/cancelled/expired), created_tick INTEGER, expires_tick INTEGER, escrow_account TEXT, sold_to TEXT NULL, sold_tick INTEGER NULL, version INTEGER` | One active listing per asset instance (partial unique index) |
| `market_offers` | `id TEXT PK, listing_id TEXT, buyer_player_id TEXT, price_cents INTEGER, status TEXT (pending/accepted/rejected/expired/withdrawn), created_tick INTEGER, expires_tick INTEGER` | |
| `auctions` | `id TEXT PK, seller_type TEXT, seller_id TEXT, asset_type TEXT, asset_instance_id TEXT NULL, asset_def_id TEXT, quantity INTEGER, start_price_cents INTEGER, reserve_price_cents INTEGER NULL, min_increment_cents INTEGER, start_tick INTEGER, end_tick INTEGER, extension_count INTEGER, status TEXT (scheduled/live/ended/sold/passed/cancelled), winner_player_id TEXT NULL, final_price_cents INTEGER NULL, escrow_account TEXT, version INTEGER` | |
| `auction_bids` | `id TEXT PK, auction_id TEXT, bidder_player_id TEXT, amount_cents INTEGER, escrow_account TEXT, created_tick INTEGER, status TEXT (leading/outbid/won/lost/refunded)` | |
| `trades` | `id TEXT PK, proposer_id TEXT, counterparty_id TEXT, status TEXT (open/awaiting_confirmation/completed/cancelled/declined/expired), created_tick INTEGER, expires_tick INTEGER, completed_tick INTEGER NULL` | |
| `trade_items` | `trade_id TEXT, side TEXT (proposer/counterparty), asset_type TEXT, asset_ref TEXT, quantity INTEGER, PRIMARY KEY (trade_id, side, asset_ref)` | Cash side stored as account + amount |
| `trade_confirmations` | `trade_id TEXT, player_id TEXT, sig BLOB, confirmed_utc_ms INTEGER, PRIMARY KEY (trade_id, player_id)` | Both signatures required for atomic apply |
| `price_history` | `asset_key TEXT, day INTEGER, avg_cents INTEGER, volume INTEGER, PRIMARY KEY (asset_key, day)` | Market and valuation trends |
| `reputation_events` | `id INTEGER PK AUTOINCREMENT, player_id TEXT, kind TEXT (sale_completed/dispute_lost/cancelled/trade_broken/host_ruling), weight INTEGER, ref_id TEXT, tick INTEGER` | Seller/player reputation inside the world |

### 2.11 Vehicles (see 2.3), politics, police

| Table | Columns | Notes |
| --- | --- | --- |
| `offices` | `id TEXT PK, city_id TEXT, office_type TEXT (council/mayor/police_chief/attorney_general), seat_index INTEGER, holder_type TEXT (character/ai/npc/none), holder_id TEXT NULL, since_tick INTEGER, UNIQUE(city_id, office_type, seat_index)` | |
| `elections` | `id TEXT PK, city_id TEXT, office_type TEXT, seat_index INTEGER, campaign_start_tick INTEGER, vote_tick INTEGER, status TEXT (announced/campaign/ended), winner_id TEXT NULL, result_json TEXT NULL` | |
| `candidates` | `election_id TEXT, candidate_type TEXT, candidate_id TEXT, support INTEGER, campaign_spend_cents INTEGER, promises_json TEXT, status TEXT (running/withdrawn/won/lost), PRIMARY KEY (election_id, candidate_id)` | |
| `policies` | `id TEXT PK, city_id TEXT, policy_key TEXT, level INTEGER, passed_tick INTEGER, expires_tick INTEGER NULL, sponsor_id TEXT, effect_json TEXT` | |
| `favours` | `id TEXT PK, character_id TEXT, official_type TEXT, official_id TEXT, kind TEXT, obtained_tick INTEGER, expires_tick INTEGER, used_tick INTEGER NULL, exposed INTEGER` | |
| `city_finance` | `city_id TEXT, day INTEGER, tax_income_cents INTEGER, fees_cents INTEGER, police_spend_cents INTEGER, balance_cents INTEGER, PRIMARY KEY (city_id, day)` | City treasury feeds from taxes |
| `police_cases` | `id TEXT PK, city_id TEXT, subject_type TEXT (character/org), subject_id TEXT, status TEXT (open/investigating/warrant/arrested/trial/closed), evidence_points INTEGER, progress_bps INTEGER, opened_tick INTEGER, warrant_tick INTEGER NULL, closed_tick INTEGER NULL, closed_reason TEXT NULL, last_action_tick INTEGER` | |
| `case_evidence` | `id INTEGER PK AUTOINCREMENT, case_id TEXT, source_type TEXT (crime/op/intel/surveillance/witness/event), source_id TEXT, points INTEGER, created_tick INTEGER, concealed INTEGER` | |
| `surveillance` | `id TEXT PK, case_id TEXT, subject_character_id TEXT, city_id TEXT, target_type TEXT, target_id TEXT, level INTEGER, starts_tick INTEGER, ends_tick INTEGER, status TEXT` | |
| `arrests` | `id TEXT PK, character_id TEXT, case_id TEXT, city_id TEXT, arrested_tick INTEGER, jail_until_tick INTEGER, bail_cents INTEGER, evidence_points INTEGER, outcome TEXT (jailed/released/bailed/escaped), seized_json TEXT` | |
| `seizures` | `id TEXT PK, arrest_id TEXT NULL, asset_type TEXT, asset_id TEXT, from_owner TEXT, value_cents INTEGER, seized_tick INTEGER, auction_id TEXT NULL, status TEXT (held/auctioned/recovered/returned)` | Recovery and city auction |

### 2.12 World simulation

| Table | Columns | Notes |
| --- | --- | --- |
| `ai_orgs` | `org_id TEXT PK FK organizations, personality TEXT CHECK IN (aggressive, cautious, commercial, territorial), goal_json TEXT, memory_json TEXT, home_city_id TEXT, aggression INTEGER, caution INTEGER, greed INTEGER, political_bias INTEGER, next_action_tick INTEGER` | Real state for AI organizations; shared tables (org_members, businesses, battles) hold their assets. Schema v3 maps legacy `greedy` to `commercial` and `political` to `territorial` |
| `ai_characters` | `id TEXT PK, org_id TEXT, name TEXT, attributes_json TEXT, rank_id TEXT, city_id TEXT, health INTEGER, status TEXT` | Leaders and officers of AI orgs can be targets |
| `world_events` | `id INTEGER PK AUTOINCREMENT, event_def_id TEXT, scope TEXT (world/city/district/org/character), scope_id TEXT NULL, started_tick INTEGER, ends_tick INTEGER NULL, status TEXT (active/ended), effects_json TEXT, choice_json TEXT NULL, source TEXT (sim/player/admin)` | Instance of a content event |
| `event_modifiers` | `id INTEGER PK AUTOINCREMENT, world_event_id INTEGER, target_type TEXT, target_id TEXT, modifier_key TEXT, value_bps INTEGER, starts_tick INTEGER, ends_tick INTEGER` | Lasting effects on prices, crime chance, security, etc. |
| `active_effects` | `id INTEGER PK AUTOINCREMENT, target_type TEXT, target_id TEXT, effect_key TEXT, value_bps INTEGER, starts_tick INTEGER, ends_tick INTEGER, source_ref TEXT` | Skill/business/policy/event modifiers resolved by `me-core` |
| `leaderboards` | `board_key TEXT, actor_type TEXT, actor_id TEXT, score INTEGER, period TEXT (season/current), updated_tick INTEGER, PRIMARY KEY (board_key, actor_type, actor_id, period)` | Rebuilt at tick boundaries; read by Leaderboards screen |
| `notifications` | `id TEXT PK, player_id TEXT, kind TEXT, title TEXT, body_json TEXT, ref_type TEXT NULL, ref_id TEXT NULL, created_tick INTEGER, read_utc_ms INTEGER NULL, priority INTEGER` | Per-player inbox, feeds resource bar and Notifications screen |
| `chat_messages` | `id TEXT PK, channel TEXT (world/city/district/org/dm), channel_id TEXT, sender_player_id TEXT, sender_name TEXT, body TEXT, created_utc_ms INTEGER, tick INTEGER, deleted INTEGER, deleted_by TEXT NULL` | Only if the host enables chat persistence; otherwise a bounded in-memory ring and recent world log |
| `consent_flags` | `player_id TEXT, flag TEXT, value TEXT, updated_utc_ms INTEGER, PRIMARY KEY (player_id, flag)` | For example "chat retention shown" |
| `settings` | `key TEXT PK, value TEXT, updated_utc_ms INTEGER` | World-level settings (AI enabled, max players, chat on/off) |

### 2.13 History, replication, snapshots

| Table | Columns | Notes |
| --- | --- | --- |
| `commits` | `epoch INTEGER, seq INTEGER, prev_hash BLOB, state_hash BLOB, tick INTEGER, created_utc_ms INTEGER, event_count INTEGER, digest_json TEXT, host_sig BLOB, PRIMARY KEY (epoch, seq)` | Authoritative commit chain. Full events for the host are in `commit_events` |
| `commit_events` | `epoch INTEGER, seq INTEGER, idx INTEGER, event_json TEXT, visible_to_json TEXT (player ids or "all"/"host"), PRIMARY KEY (epoch, seq, idx)` | Visibility-filtered when sent to clients |
| `snapshots` | `id TEXT PK, epoch INTEGER, seq INTEGER, state_hash BLOB, snapshot_hash BLOB, created_utc_ms INTEGER, created_tick INTEGER, kind TEXT (genesis/checkpoint/shutdown/manual/backup), size_bytes INTEGER, payload BLOB, host_sig BLOB, is_current INTEGER` | `is_current` marks the latest loadable snapshot; keep last 5 checkpoints + genesis |
| `snapshot_meta` | `snapshot_id TEXT PK, rules_version INTEGER, content_version TEXT, content_hash TEXT, schema_version INTEGER, checksum_ok INTEGER` | Fast compatibility check before loading |
| `replica_checkpoints` | `snapshot_id TEXT PK, epoch INTEGER, seq INTEGER, state_hash BLOB, checkpoint_sig BLOB, received_utc_ms INTEGER, verified INTEGER` | Stored on clients only (replica cache DB) |

### 2.14 Key indexes

```
-- ledger
ledger_entries(tx_id), ledger_entries(account_id, id)
ledger_transactions(tick), ledger_transactions(idempotency_key) UNIQUE
-- market and auctions
market_listings(status, expires_tick), market_listings(asset_type, asset_def_id) WHERE status='active'
auctions(status, end_tick), auction_bids(auction_id, amount_cents DESC), auction_bids(bidder_player_id)
-- operations and time-based queries
crime_ops(character_id, status), crime_ops(status, ends_tick)
businesses(owner_type, owner_id), businesses(status, next_income_tick)
properties(owner_type, owner_id), properties(city_id, district_id)
-- characters and social
characters(player_id), characters(name), characters(rank_id)
items(owner_type, owner_id), items(item_def_id)
vehicles(owner_type, owner_id)
notifications(player_id, read_utc_ms, created_tick)
-- orgs and war
org_members(character_id), org_members(org_id, rank_index)
battles(status, resolve_tick), wars(status)
diplomacy(org_b_id), diplomatic_offers(to_org_id, status)
-- territory
district_history(district_id, tick DESC), district_actions(status, ends_tick)
-- police
police_cases(subject_type, subject_id, status), police_cases(status, last_action_tick)
case_evidence(case_id), arrests(character_id, arrested_tick)
-- simulation
world_events(status, ends_tick), active_effects(target_type, target_id, ends_tick)
leaderboards(board_key, period, score DESC)
chat_messages(channel, channel_id, created_utc_ms DESC)
```

Query-plan tests in Phase 2 assert that hot queries use these indexes (no
`SCAN` on large tables).

## 3. Profile database

| Table | Columns | Notes |
| --- | --- | --- |
| `profile_meta` | `key TEXT PK, value TEXT` | `profile_id`, `ui_version`, `created_utc_ms` |
| `local_identity` | `profile_id TEXT PK, player_id TEXT, public_key BLOB, created_utc_ms INTEGER` | No private key |
| `settings` | `key TEXT PK, value TEXT, updated_utc_ms INTEGER` | Audio, display, accessibility, network, bootstrap list, relay preference |
| `known_worlds` | `world_id TEXT PK, name TEXT, mode TEXT, last_host_id TEXT, last_addrs_json TEXT, last_joined_utc_ms INTEGER, source TEXT (local/invite/lan/directory) , world_db_path TEXT NULL, pinned INTEGER` | Multiplayer Browser "Recent" |
| `world_characters` | `world_id TEXT, character_id TEXT, name TEXT, last_played_utc_ms INTEGER, PRIMARY KEY (world_id, character_id)` | Locally remembered, host confirms ownership |
| `friends` | `player_id TEXT PK, display_name TEXT, public_key BLOB, since_utc_ms INTEGER, note TEXT, state TEXT (pending_in/pending_out/accepted)` | |
| `blocks` | `player_id TEXT PK, display_name TEXT, blocked_utc_ms INTEGER, reason TEXT` | Local block list; dropped at transport |
| `dm_threads` | `thread_id TEXT PK, peer_player_id TEXT, last_message_utc_ms INTEGER, unread INTEGER` | |
| `dm_messages` | `id TEXT PK, thread_id TEXT, direction TEXT (in/out), body TEXT, sent_utc_ms INTEGER, delivered INTEGER, read INTEGER` | Bounded history (last 500 per thread) |
| `outbox` | `id TEXT PK, kind TEXT, to_player_id TEXT, payload_json TEXT, created_utc_ms INTEGER, expires_utc_ms INTEGER, attempts INTEGER` | Bounded to 1000 and 7 days |
| `reports_sent` | `id TEXT PK, target_player_id TEXT, world_id TEXT, category TEXT, detail TEXT, created_utc_ms INTEGER` | Local record of reports |

## 4. Snapshots, integrity and recovery

- **Canonical snapshot payload:** binary encoding of `WorldState` (fixed field
  order, integers only, ordered collections) compressed with zstd, hashed with
  BLAKE3. Header stores `schema_version`, `rules_version`, `content_version`,
  `content_hash`, `epoch`, `seq`, `tick`, `now_ms`, `state_hash`.
- **Integrity check command** verifies: schema version, content hash match,
  BLAKE3 of payload, `state_hash` recomputed from loaded state, ledger
  conservation, account balances = ledger sums, ownership references exist, no
  negative balances beyond credit limits, commit chain continuity. Result is
  shown in Settings → Data and World Administration.
- **Backups:** rotated copies of the world DB (SQLite online backup API) plus
  the last snapshot; last 5 kept, older deleted; the player can export any
  snapshot to a chosen file.
- **Restore:** load a chosen snapshot into a fresh DB, run migrations, verify,
  then swap. The previous DB is kept as `*.restore-backup.db`.
- **Load order on launch:** open DB → run migrations → integrity check → if
  the DB is intact, load state; else offer the newest valid snapshot; else
  offer a backup; else explain what failed and what remains.
- **Versioning rules:** a newer `schema_version` than the app supports is
  refused with a clear message (no downgrade). A newer `content_version` is
  refused unless the app has that content pack. Old content versions migrate
  content IDs with a mapping table kept in `me-content`.

## 5. Migration test matrix

| From → To | Fixture | Check |
| --- | --- | --- |
| empty → v1 | none | all tables, indexes, constraints exist; pragma `foreign_key_check` empty |
| v1 → v1+1 (each migration) | seeded v1 DB | row counts preserved, ledger conservation holds, state hash unchanged for state data |
| v1 snapshot payload → current | fixture payload | loads, verifies, state hash matches recorded canonical hash after migration |
| profile v0 → current | empty and seeded | profile data intact |
| newer schema → app | fabricated `user_version = 9999` | refused with `schema_too_new` |
