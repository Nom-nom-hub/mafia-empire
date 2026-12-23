-- World schema v2: the full game state.
-- Contract: docs/DATABASE_SCHEMA.md section 2. Every table is STRICT.
-- Migrates forward from v1 without touching `world_meta` or `saves`.

-- ---------------------------------------------------------------------------
-- 2.1 Meta, players and integrity audit
-- ---------------------------------------------------------------------------

CREATE TABLE _migrations (
    version INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    applied_utc_ms INTEGER NOT NULL
) STRICT;

CREATE TABLE players (
    player_id TEXT PRIMARY KEY,
    public_key BLOB NOT NULL,
    display_name TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('player', 'host')),
    joined_utc_ms INTEGER NOT NULL,
    last_seen_utc_ms INTEGER,
    online INTEGER NOT NULL DEFAULT 0 CHECK (online IN (0, 1)),
    reputation INTEGER NOT NULL DEFAULT 0,
    banned INTEGER NOT NULL DEFAULT 0 CHECK (banned IN (0, 1)),
    ban_reason TEXT,
    ban_utc_ms INTEGER
) STRICT;

CREATE TABLE host_keys (
    epoch INTEGER PRIMARY KEY CHECK (epoch >= 0),
    host_id TEXT,
    public_key BLOB,
    addrs_json TEXT,
    handover_json TEXT,
    activated_utc_ms INTEGER
) STRICT;

CREATE TABLE moderation_actions (
    id TEXT PRIMARY KEY,
    actor_player_id TEXT,
    action TEXT NOT NULL CHECK (action IN (
        'kick', 'ban', 'unban', 'mute', 'delete_message', 'freeze_tx'
    )),
    target_player_id TEXT,
    ref_id TEXT,
    reason TEXT,
    tick INTEGER NOT NULL,
    created_utc_ms INTEGER NOT NULL
) STRICT;

-- ---------------------------------------------------------------------------
-- 2.2 Characters and progression
-- ---------------------------------------------------------------------------

CREATE TABLE characters (
    id TEXT PRIMARY KEY,
    player_id TEXT NOT NULL REFERENCES players(player_id),
    name TEXT NOT NULL,
    background TEXT NOT NULL,
    level INTEGER NOT NULL DEFAULT 1 CHECK (level >= 1),
    xp INTEGER NOT NULL DEFAULT 0 CHECK (xp >= 0),
    rank_id TEXT NOT NULL,
    rank_xp INTEGER NOT NULL DEFAULT 0 CHECK (rank_xp >= 0),
    attribute_points INTEGER NOT NULL DEFAULT 0 CHECK (attribute_points >= 0),
    skill_points INTEGER NOT NULL DEFAULT 0 CHECK (skill_points >= 0),
    health INTEGER NOT NULL DEFAULT 100,
    health_max INTEGER NOT NULL DEFAULT 100,
    energy INTEGER NOT NULL DEFAULT 100,
    energy_max INTEGER NOT NULL DEFAULT 100,
    cash_account TEXT,
    bank_account TEXT,
    city_id TEXT,
    jail_until_tick INTEGER,
    wanted_city_id TEXT,
    title TEXT,
    portrait_id TEXT,
    emblem_json TEXT,
    created_tick INTEGER NOT NULL DEFAULT 0,
    updated_tick INTEGER NOT NULL DEFAULT 0,
    UNIQUE (player_id, name)
) STRICT;

CREATE TABLE character_attributes (
    character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    attribute_id TEXT NOT NULL,
    value INTEGER NOT NULL CHECK (value BETWEEN 1 AND 100),
    PRIMARY KEY (character_id, attribute_id)
) STRICT;

CREATE TABLE character_skills (
    character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    skill_id TEXT NOT NULL,
    rank INTEGER NOT NULL CHECK (rank BETWEEN 0 AND 5),
    PRIMARY KEY (character_id, skill_id)
) STRICT;

CREATE TABLE character_records (
    character_id TEXT PRIMARY KEY REFERENCES characters(id) ON DELETE CASCADE,
    crimes_done INTEGER NOT NULL DEFAULT 0,
    crimes_failed INTEGER NOT NULL DEFAULT 0,
    money_earned INTEGER NOT NULL DEFAULT 0,
    money_lost INTEGER NOT NULL DEFAULT 0,
    wars_won INTEGER NOT NULL DEFAULT 0,
    wars_lost INTEGER NOT NULL DEFAULT 0,
    arrests INTEGER NOT NULL DEFAULT 0,
    districts_held INTEGER NOT NULL DEFAULT 0,
    elections_won INTEGER NOT NULL DEFAULT 0,
    betrayals INTEGER NOT NULL DEFAULT 0,
    kills INTEGER NOT NULL DEFAULT 0,
    days_active INTEGER NOT NULL DEFAULT 0,
    season_points INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE TABLE character_titles (
    character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    title_id TEXT NOT NULL,
    granted_utc_ms INTEGER NOT NULL,
    PRIMARY KEY (character_id, title_id)
) STRICT;

CREATE TABLE achievements (
    character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    achievement_id TEXT NOT NULL,
    progress INTEGER NOT NULL DEFAULT 0,
    unlocked_tick INTEGER,
    claimed INTEGER NOT NULL DEFAULT 0 CHECK (claimed IN (0, 1)),
    PRIMARY KEY (character_id, achievement_id)
) STRICT;

CREATE TABLE discoveries (
    id TEXT PRIMARY KEY,
    character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    discovery_id TEXT NOT NULL,
    source_op_id TEXT,
    discovered_tick INTEGER NOT NULL,
    UNIQUE (character_id, discovery_id)
) STRICT;

-- ---------------------------------------------------------------------------
-- 2.3 Inventory, items, vehicles
-- ---------------------------------------------------------------------------

CREATE TABLE items (
    instance_id TEXT PRIMARY KEY,
    item_def_id TEXT NOT NULL,
    owner_type TEXT NOT NULL CHECK (owner_type IN ('character', 'org', 'escrow')),
    owner_id TEXT NOT NULL,
    quantity INTEGER NOT NULL DEFAULT 1 CHECK (quantity > 0),
    condition INTEGER NOT NULL DEFAULT 100,
    equipped_slot TEXT,
    location_property_id TEXT,
    acquired_tick INTEGER NOT NULL DEFAULT 0,
    version INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE TABLE item_usage_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    instance_id TEXT NOT NULL,
    item_def_id TEXT NOT NULL,
    character_id TEXT,
    action TEXT NOT NULL CHECK (action IN (
        'use', 'equip', 'unequip', 'consume', 'transfer', 'lose'
    )),
    qty INTEGER NOT NULL CHECK (qty > 0),
    tick INTEGER NOT NULL,
    ref_id TEXT
) STRICT;

CREATE TABLE vehicles (
    instance_id TEXT PRIMARY KEY,
    vehicle_def_id TEXT NOT NULL,
    owner_type TEXT NOT NULL CHECK (owner_type IN ('character', 'org', 'escrow')),
    owner_id TEXT NOT NULL,
    condition INTEGER NOT NULL DEFAULT 100,
    color TEXT,
    registration TEXT,
    registration_valid INTEGER NOT NULL DEFAULT 1 CHECK (registration_valid IN (0, 1)),
    location_property_id TEXT,
    assigned_role TEXT,
    acquired_tick INTEGER NOT NULL DEFAULT 0,
    version INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE TABLE garage_slots (
    property_id TEXT NOT NULL,
    slot_index INTEGER NOT NULL CHECK (slot_index >= 0),
    vehicle_instance_id TEXT,
    PRIMARY KEY (property_id, slot_index)
) STRICT;

-- ---------------------------------------------------------------------------
-- 2.4 Crime operations
-- ---------------------------------------------------------------------------

CREATE TABLE crime_ops (
    id TEXT PRIMARY KEY,
    character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    crime_id TEXT NOT NULL,
    org_id TEXT,
    district_id TEXT,
    status TEXT NOT NULL CHECK (status IN (
        'planning', 'active', 'resolved', 'failed', 'cancelled'
    )),
    started_tick INTEGER NOT NULL,
    ends_tick INTEGER,
    resolve_at_ms INTEGER,
    cost_cents INTEGER NOT NULL DEFAULT 0 CHECK (cost_cents >= 0),
    energy_spent INTEGER NOT NULL DEFAULT 0,
    success INTEGER CHECK (success IS NULL OR success IN (0, 1)),
    outcome_json TEXT,
    report_id TEXT,
    heat_added INTEGER NOT NULL DEFAULT 0,
    evidence_case_id TEXT,
    crew_assignment_json TEXT,
    version INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE TABLE crime_crew (
    op_id TEXT NOT NULL REFERENCES crime_ops(id) ON DELETE CASCADE,
    crew_member_id TEXT NOT NULL,
    role TEXT NOT NULL,
    contribution_bps INTEGER NOT NULL DEFAULT 0,
    result TEXT,
    PRIMARY KEY (op_id, crew_member_id)
) STRICT;

CREATE TABLE crime_cooldowns (
    character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    crime_id TEXT NOT NULL,
    ready_at_tick INTEGER NOT NULL,
    PRIMARY KEY (character_id, crime_id)
) STRICT;

-- ---------------------------------------------------------------------------
-- 2.5 Crew (NPC specialists)
-- ---------------------------------------------------------------------------

CREATE TABLE crew_members (
    id TEXT PRIMARY KEY,
    owner_character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    org_id TEXT,
    name TEXT NOT NULL,
    role TEXT NOT NULL,
    skill_level INTEGER NOT NULL DEFAULT 1 CHECK (skill_level >= 1),
    wage_cents INTEGER NOT NULL DEFAULT 0 CHECK (wage_cents >= 0),
    loyalty INTEGER NOT NULL DEFAULT 60 CHECK (loyalty BETWEEN 0 AND 100),
    status TEXT NOT NULL CHECK (status IN ('idle', 'on_op', 'injured', 'jailed', 'gone')),
    hired_tick INTEGER NOT NULL,
    injury_until_tick INTEGER,
    jail_until_tick INTEGER
) STRICT;

CREATE TABLE crew_training (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    crew_member_id TEXT NOT NULL REFERENCES crew_members(id) ON DELETE CASCADE,
    skill_id TEXT NOT NULL,
    completed_tick INTEGER NOT NULL,
    applied INTEGER NOT NULL DEFAULT 0 CHECK (applied IN (0, 1))
) STRICT;

CREATE TABLE crew_gear (
    crew_member_id TEXT NOT NULL REFERENCES crew_members(id) ON DELETE CASCADE,
    item_instance_id TEXT NOT NULL,
    PRIMARY KEY (crew_member_id, item_instance_id)
) STRICT;

-- ---------------------------------------------------------------------------
-- 2.6 Businesses and properties
-- ---------------------------------------------------------------------------

CREATE TABLE businesses (
    id TEXT PRIMARY KEY,
    business_def_id TEXT NOT NULL,
    owner_type TEXT NOT NULL CHECK (owner_type IN ('character', 'org')),
    owner_id TEXT NOT NULL,
    city_id TEXT NOT NULL,
    district_id TEXT NOT NULL,
    name TEXT NOT NULL,
    tier INTEGER NOT NULL DEFAULT 0 CHECK (tier BETWEEN 0 AND 4),
    status TEXT NOT NULL CHECK (status IN (
        'operating', 'understaffed', 'raided', 'closed', 'for_sale'
    )),
    staff_json TEXT NOT NULL DEFAULT '{}',
    stock INTEGER NOT NULL DEFAULT 0,
    last_collected_tick INTEGER,
    next_income_tick INTEGER,
    purchase_cents INTEGER NOT NULL CHECK (purchase_cents >= 0),
    upgrade_cents INTEGER NOT NULL DEFAULT 0 CHECK (upgrade_cents >= 0),
    created_tick INTEGER NOT NULL,
    version INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE TABLE business_ledger_daily (
    business_id TEXT NOT NULL REFERENCES businesses(id) ON DELETE CASCADE,
    day INTEGER NOT NULL,
    gross_cents INTEGER NOT NULL DEFAULT 0,
    upkeep_cents INTEGER NOT NULL DEFAULT 0,
    wages_cents INTEGER NOT NULL DEFAULT 0,
    tax_cents INTEGER NOT NULL DEFAULT 0,
    net_cents INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (business_id, day)
) STRICT;

CREATE TABLE properties (
    id TEXT PRIMARY KEY,
    property_def_id TEXT NOT NULL,
    owner_type TEXT NOT NULL CHECK (owner_type IN ('character', 'org')),
    owner_id TEXT NOT NULL,
    city_id TEXT NOT NULL,
    district_id TEXT NOT NULL,
    name TEXT NOT NULL,
    tier INTEGER NOT NULL DEFAULT 0 CHECK (tier >= 0),
    status TEXT NOT NULL CHECK (status IN (
        'owned', 'leased', 'seized', 'for_sale', 'under_construction'
    )),
    purchase_cents INTEGER NOT NULL CHECK (purchase_cents >= 0),
    lease_until_tick INTEGER,
    storage_used INTEGER NOT NULL DEFAULT 0,
    storage_cap INTEGER NOT NULL DEFAULT 0,
    created_tick INTEGER NOT NULL,
    version INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE TABLE property_upgrades (
    property_id TEXT NOT NULL REFERENCES properties(id) ON DELETE CASCADE,
    upgrade_id TEXT NOT NULL,
    tier INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (property_id, upgrade_id)
) STRICT;

-- ---------------------------------------------------------------------------
-- 2.7 Territory
-- ---------------------------------------------------------------------------

CREATE TABLE districts (
    district_id TEXT PRIMARY KEY,
    city_id TEXT NOT NULL,
    owner_org_id TEXT,
    controller_type TEXT NOT NULL CHECK (controller_type IN ('none', 'org', 'ai')),
    control_bps INTEGER NOT NULL DEFAULT 0 CHECK (control_bps BETWEEN 0 AND 10000),
    influence_json TEXT NOT NULL DEFAULT '{}',
    unrest_bps INTEGER NOT NULL DEFAULT 0 CHECK (unrest_bps BETWEEN 0 AND 10000),
    security_bps INTEGER NOT NULL DEFAULT 0 CHECK (security_bps BETWEEN 0 AND 10000),
    tax_bps INTEGER NOT NULL DEFAULT 0 CHECK (tax_bps BETWEEN 0 AND 10000),
    last_updated_tick INTEGER NOT NULL DEFAULT 0,
    policy_json TEXT
) STRICT;

CREATE TABLE district_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    district_id TEXT NOT NULL,
    tick INTEGER NOT NULL,
    actor_id TEXT,
    action TEXT NOT NULL CHECK (action IN (
        'invest', 'contest', 'defend', 'ally', 'negotiate', 'capture', 'lose', 'tax', 'policy', 'event'
    )),
    delta_bps INTEGER NOT NULL DEFAULT 0,
    note TEXT,
    war_id TEXT
) STRICT;

CREATE TABLE district_actions (
    id TEXT PRIMARY KEY,
    district_id TEXT NOT NULL,
    actor_type TEXT NOT NULL,
    actor_id TEXT NOT NULL,
    target_org_id TEXT,
    action TEXT NOT NULL,
    amount_cents INTEGER NOT NULL DEFAULT 0 CHECK (amount_cents >= 0),
    control_delta_bps INTEGER NOT NULL DEFAULT 0,
    starts_tick INTEGER NOT NULL,
    ends_tick INTEGER NOT NULL,
    status TEXT NOT NULL,
    result_json TEXT
) STRICT;

-- ---------------------------------------------------------------------------
-- 2.8 Organizations, diplomacy and war
-- ---------------------------------------------------------------------------

CREATE TABLE organizations (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    tag TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL CHECK (kind IN ('player', 'ai')),
    emblem_json TEXT,
    color TEXT,
    leader_character_id TEXT,
    leader_ai_id TEXT,
    city_hq TEXT,
    treasury_account TEXT NOT NULL,
    prestige INTEGER NOT NULL DEFAULT 0,
    reputation INTEGER NOT NULL DEFAULT 0,
    upgrades_json TEXT,
    recruiting TEXT NOT NULL CHECK (recruiting IN ('open', 'approval', 'invite')),
    recruiting_min_rank TEXT,
    announcement TEXT,
    successor_character_id TEXT,
    created_tick INTEGER NOT NULL,
    version INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE TABLE org_ranks (
    org_id TEXT NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    rank_index INTEGER NOT NULL CHECK (rank_index >= 0),
    name TEXT NOT NULL,
    permissions_json TEXT NOT NULL,
    spend_limit_cents INTEGER NOT NULL DEFAULT 0 CHECK (spend_limit_cents >= 0),
    is_leader INTEGER NOT NULL DEFAULT 0 CHECK (is_leader IN (0, 1)),
    PRIMARY KEY (org_id, rank_index)
) STRICT;

CREATE TABLE org_members (
    org_id TEXT NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    character_id TEXT NOT NULL REFERENCES characters(id),
    rank_index INTEGER NOT NULL DEFAULT 0,
    joined_tick INTEGER NOT NULL,
    contribution_cents INTEGER NOT NULL DEFAULT 0,
    last_seen_utc_ms INTEGER,
    invited_by TEXT,
    status TEXT NOT NULL CHECK (status IN ('active', 'invited', 'on_leave')),
    PRIMARY KEY (org_id, character_id)
) STRICT;

CREATE TABLE org_applications (
    id TEXT PRIMARY KEY,
    org_id TEXT NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    character_id TEXT NOT NULL REFERENCES characters(id),
    message TEXT,
    status TEXT NOT NULL CHECK (status IN ('pending', 'accepted', 'rejected', 'withdrawn')),
    created_tick INTEGER NOT NULL
) STRICT;

CREATE TABLE org_invites (
    id TEXT PRIMARY KEY,
    org_id TEXT NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    character_id TEXT NOT NULL REFERENCES characters(id),
    rank_index INTEGER NOT NULL DEFAULT 0,
    invited_by TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('pending', 'accepted', 'declined', 'expired')),
    created_tick INTEGER NOT NULL
) STRICT;

CREATE TABLE diplomacy (
    id TEXT PRIMARY KEY,
    org_a_id TEXT NOT NULL REFERENCES organizations(id),
    org_b_id TEXT NOT NULL REFERENCES organizations(id),
    relation TEXT NOT NULL CHECK (relation IN ('neutral', 'friendly', 'allied', 'rival', 'at_war')),
    set_by TEXT,
    since_tick INTEGER NOT NULL,
    expires_tick INTEGER,
    UNIQUE (org_a_id, org_b_id),
    CHECK (org_a_id < org_b_id)
) STRICT;

CREATE TABLE diplomatic_offers (
    id TEXT PRIMARY KEY,
    from_org_id TEXT NOT NULL REFERENCES organizations(id),
    to_org_id TEXT NOT NULL REFERENCES organizations(id),
    kind TEXT NOT NULL CHECK (kind IN ('nap', 'alliance', 'trade', 'partition', 'ceasefire', 'peace')),
    terms_json TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('pending', 'accepted', 'rejected', 'expired', 'withdrawn')),
    created_tick INTEGER NOT NULL,
    expires_tick INTEGER NOT NULL
) STRICT;

CREATE TABLE wars (
    id TEXT PRIMARY KEY,
    attacker_org_id TEXT NOT NULL REFERENCES organizations(id),
    defender_org_id TEXT NOT NULL REFERENCES organizations(id),
    casus_belli TEXT NOT NULL,
    declared_tick INTEGER NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('declared', 'active', 'ceasefire', 'ended')),
    victory_condition_json TEXT NOT NULL,
    war_chest_attacker_account TEXT,
    war_chest_defender_account TEXT,
    attacker_score INTEGER NOT NULL DEFAULT 0,
    defender_score INTEGER NOT NULL DEFAULT 0,
    ended_tick INTEGER,
    outcome TEXT,
    CHECK (attacker_org_id <> defender_org_id)
) STRICT;

CREATE TABLE battles (
    id TEXT PRIMARY KEY,
    war_id TEXT REFERENCES wars(id),
    attacker_org_id TEXT NOT NULL REFERENCES organizations(id),
    defender_org_id TEXT NOT NULL REFERENCES organizations(id),
    target_type TEXT NOT NULL CHECK (target_type IN (
        'district', 'business', 'property', 'convoy', 'hq', 'leader'
    )),
    target_id TEXT NOT NULL,
    district_id TEXT,
    objective TEXT,
    planned_tick INTEGER NOT NULL,
    resolve_tick INTEGER NOT NULL,
    budget_cents INTEGER NOT NULL DEFAULT 0 CHECK (budget_cents >= 0),
    status TEXT NOT NULL CHECK (status IN ('planned', 'active', 'resolved', 'cancelled')),
    attack_value INTEGER NOT NULL DEFAULT 0,
    defense_value INTEGER NOT NULL DEFAULT 0,
    result_json TEXT,
    report_id TEXT
) STRICT;

CREATE TABLE battle_assignments (
    battle_id TEXT NOT NULL REFERENCES battles(id) ON DELETE CASCADE,
    actor_type TEXT NOT NULL CHECK (actor_type IN ('character', 'crew')),
    actor_id TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('assault', 'support', 'defense', 'logistics', 'intel')),
    force_value INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (battle_id, actor_type, actor_id)
) STRICT;

CREATE TABLE treaties (
    id TEXT PRIMARY KEY,
    war_id TEXT REFERENCES wars(id),
    org_a_id TEXT NOT NULL REFERENCES organizations(id),
    org_b_id TEXT NOT NULL REFERENCES organizations(id),
    kind TEXT NOT NULL,
    terms_json TEXT NOT NULL,
    signed_tick INTEGER NOT NULL,
    broken_tick INTEGER,
    broken_by TEXT
) STRICT;

CREATE TABLE reports (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN (
        'battle', 'crime', 'event', 'election', 'police', 'market', 'war_digest'
    )),
    title TEXT NOT NULL,
    body_json TEXT NOT NULL,
    created_tick INTEGER NOT NULL,
    visibility TEXT NOT NULL CHECK (visibility IN ('player', 'org', 'world', 'host'))
) STRICT;

CREATE TABLE report_reads (
    report_id TEXT NOT NULL REFERENCES reports(id) ON DELETE CASCADE,
    player_id TEXT NOT NULL REFERENCES players(player_id),
    read_utc_ms INTEGER NOT NULL,
    PRIMARY KEY (report_id, player_id)
) STRICT;

-- ---------------------------------------------------------------------------
-- 2.9 Economy and ledger
-- ---------------------------------------------------------------------------

CREATE TABLE accounts (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN (
        'wallet', 'bank', 'treasury', 'escrow', 'entity', 'bank_reserve',
        'city', 'loan_principal', 'loan_interest', 'sink', 'source'
    )),
    owner_type TEXT,
    owner_id TEXT,
    city_id TEXT,
    balance_cents INTEGER NOT NULL DEFAULT 0,
    balance_version INTEGER NOT NULL DEFAULT 1,
    credit_limit_cents INTEGER NOT NULL DEFAULT 0 CHECK (credit_limit_cents >= 0),
    CHECK (balance_cents >= -credit_limit_cents)
) STRICT;

CREATE TABLE ledger_transactions (
    id TEXT PRIMARY KEY,
    tick INTEGER NOT NULL,
    created_utc_ms INTEGER NOT NULL,
    kind TEXT NOT NULL,
    actor_type TEXT,
    actor_id TEXT,
    ref_type TEXT,
    ref_id TEXT,
    idempotency_key TEXT NOT NULL UNIQUE,
    memo TEXT,
    reversed_by_tx_id TEXT
) STRICT;

CREATE TABLE ledger_entries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tx_id TEXT NOT NULL REFERENCES ledger_transactions(id),
    account_id TEXT NOT NULL REFERENCES accounts(id),
    direction TEXT NOT NULL CHECK (direction IN ('debit', 'credit')),
    amount_cents INTEGER NOT NULL CHECK (amount_cents > 0)
) STRICT;

CREATE TABLE loans (
    id TEXT PRIMARY KEY,
    character_id TEXT NOT NULL REFERENCES characters(id),
    principal_account TEXT NOT NULL REFERENCES accounts(id),
    interest_account TEXT NOT NULL REFERENCES accounts(id),
    principal_cents INTEGER NOT NULL CHECK (principal_cents > 0),
    remaining_cents INTEGER NOT NULL CHECK (remaining_cents >= 0),
    rate_bps_per_day INTEGER NOT NULL CHECK (rate_bps_per_day >= 0),
    issued_tick INTEGER NOT NULL,
    due_tick INTEGER NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('active', 'overdue', 'repaid', 'defaulted')),
    collateral_type TEXT,
    collateral_id TEXT
) STRICT;

CREATE TABLE transfers (
    id TEXT PRIMARY KEY,
    from_account TEXT NOT NULL REFERENCES accounts(id),
    to_account TEXT NOT NULL REFERENCES accounts(id),
    amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
    fee_cents INTEGER NOT NULL DEFAULT 0 CHECK (fee_cents >= 0),
    tax_cents INTEGER NOT NULL DEFAULT 0 CHECK (tax_cents >= 0),
    tx_id TEXT NOT NULL REFERENCES ledger_transactions(id),
    created_utc_ms INTEGER NOT NULL
) STRICT;

CREATE TABLE wallet_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    other_account TEXT,
    direction TEXT NOT NULL CHECK (direction IN ('debit', 'credit')),
    amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
    tx_id TEXT NOT NULL REFERENCES ledger_transactions(id),
    tick INTEGER NOT NULL
) STRICT;

-- ---------------------------------------------------------------------------
-- 2.10 Market, auctions and trades
-- ---------------------------------------------------------------------------

CREATE TABLE market_listings (
    id TEXT PRIMARY KEY,
    seller_type TEXT NOT NULL,
    seller_id TEXT NOT NULL,
    asset_type TEXT NOT NULL CHECK (asset_type IN ('item', 'vehicle', 'property', 'business')),
    asset_instance_id TEXT,
    asset_def_id TEXT NOT NULL,
    quantity INTEGER NOT NULL DEFAULT 1 CHECK (quantity > 0),
    price_cents INTEGER NOT NULL CHECK (price_cents > 0),
    status TEXT NOT NULL CHECK (status IN ('active', 'sold', 'cancelled', 'expired')),
    created_tick INTEGER NOT NULL,
    expires_tick INTEGER NOT NULL,
    escrow_account TEXT,
    sold_to TEXT,
    sold_tick INTEGER,
    version INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE TABLE market_offers (
    id TEXT PRIMARY KEY,
    listing_id TEXT NOT NULL REFERENCES market_listings(id) ON DELETE CASCADE,
    buyer_player_id TEXT NOT NULL REFERENCES players(player_id),
    price_cents INTEGER NOT NULL CHECK (price_cents > 0),
    status TEXT NOT NULL CHECK (status IN ('pending', 'accepted', 'rejected', 'expired', 'withdrawn')),
    created_tick INTEGER NOT NULL,
    expires_tick INTEGER NOT NULL
) STRICT;

CREATE TABLE auctions (
    id TEXT PRIMARY KEY,
    seller_type TEXT NOT NULL,
    seller_id TEXT NOT NULL,
    asset_type TEXT NOT NULL CHECK (asset_type IN ('item', 'vehicle', 'property', 'business')),
    asset_instance_id TEXT,
    asset_def_id TEXT NOT NULL,
    quantity INTEGER NOT NULL DEFAULT 1 CHECK (quantity > 0),
    start_price_cents INTEGER NOT NULL CHECK (start_price_cents >= 0),
    reserve_price_cents INTEGER CHECK (reserve_price_cents IS NULL OR reserve_price_cents >= 0),
    min_increment_cents INTEGER NOT NULL CHECK (min_increment_cents > 0),
    start_tick INTEGER NOT NULL,
    end_tick INTEGER NOT NULL,
    extension_count INTEGER NOT NULL DEFAULT 0 CHECK (extension_count >= 0),
    status TEXT NOT NULL CHECK (status IN ('scheduled', 'live', 'ended', 'sold', 'passed', 'cancelled')),
    winner_player_id TEXT,
    final_price_cents INTEGER CHECK (final_price_cents IS NULL OR final_price_cents >= 0),
    escrow_account TEXT,
    version INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE TABLE auction_bids (
    id TEXT PRIMARY KEY,
    auction_id TEXT NOT NULL REFERENCES auctions(id) ON DELETE CASCADE,
    bidder_player_id TEXT NOT NULL REFERENCES players(player_id),
    amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
    escrow_account TEXT,
    created_tick INTEGER NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('leading', 'outbid', 'won', 'lost', 'refunded'))
) STRICT;

CREATE TABLE trades (
    id TEXT PRIMARY KEY,
    proposer_id TEXT NOT NULL,
    counterparty_id TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN (
        'open', 'awaiting_confirmation', 'completed', 'cancelled', 'declined', 'expired'
    )),
    created_tick INTEGER NOT NULL,
    expires_tick INTEGER NOT NULL,
    completed_tick INTEGER
) STRICT;

CREATE TABLE trade_items (
    trade_id TEXT NOT NULL REFERENCES trades(id) ON DELETE CASCADE,
    side TEXT NOT NULL CHECK (side IN ('proposer', 'counterparty')),
    asset_type TEXT NOT NULL,
    asset_ref TEXT NOT NULL,
    quantity INTEGER NOT NULL DEFAULT 1 CHECK (quantity > 0),
    PRIMARY KEY (trade_id, side, asset_ref)
) STRICT;

CREATE TABLE trade_confirmations (
    trade_id TEXT NOT NULL REFERENCES trades(id) ON DELETE CASCADE,
    player_id TEXT NOT NULL,
    sig BLOB,
    confirmed_utc_ms INTEGER NOT NULL,
    PRIMARY KEY (trade_id, player_id)
) STRICT;

CREATE TABLE price_history (
    asset_key TEXT NOT NULL,
    day INTEGER NOT NULL,
    avg_cents INTEGER NOT NULL CHECK (avg_cents >= 0),
    volume INTEGER NOT NULL DEFAULT 0 CHECK (volume >= 0),
    PRIMARY KEY (asset_key, day)
) STRICT;

CREATE TABLE reputation_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    player_id TEXT NOT NULL REFERENCES players(player_id),
    kind TEXT NOT NULL CHECK (kind IN (
        'sale_completed', 'dispute_lost', 'cancelled', 'trade_broken', 'host_ruling'
    )),
    weight INTEGER NOT NULL,
    ref_id TEXT,
    tick INTEGER NOT NULL
) STRICT;

-- ---------------------------------------------------------------------------
-- 2.11 Politics and police
-- ---------------------------------------------------------------------------

CREATE TABLE offices (
    id TEXT PRIMARY KEY,
    city_id TEXT NOT NULL,
    office_type TEXT NOT NULL CHECK (office_type IN (
        'council', 'mayor', 'police_chief', 'attorney_general'
    )),
    seat_index INTEGER NOT NULL CHECK (seat_index >= 0),
    holder_type TEXT NOT NULL CHECK (holder_type IN ('character', 'ai', 'npc', 'none')),
    holder_id TEXT,
    since_tick INTEGER NOT NULL DEFAULT 0,
    UNIQUE (city_id, office_type, seat_index)
) STRICT;

CREATE TABLE elections (
    id TEXT PRIMARY KEY,
    city_id TEXT NOT NULL,
    office_type TEXT NOT NULL,
    seat_index INTEGER NOT NULL CHECK (seat_index >= 0),
    campaign_start_tick INTEGER NOT NULL,
    vote_tick INTEGER NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('announced', 'campaign', 'ended')),
    winner_id TEXT,
    result_json TEXT
) STRICT;

CREATE TABLE candidates (
    election_id TEXT NOT NULL REFERENCES elections(id) ON DELETE CASCADE,
    candidate_type TEXT NOT NULL,
    candidate_id TEXT NOT NULL,
    support INTEGER NOT NULL DEFAULT 0 CHECK (support >= 0),
    campaign_spend_cents INTEGER NOT NULL DEFAULT 0 CHECK (campaign_spend_cents >= 0),
    promises_json TEXT,
    status TEXT NOT NULL CHECK (status IN ('running', 'withdrawn', 'won', 'lost')),
    PRIMARY KEY (election_id, candidate_id)
) STRICT;

CREATE TABLE policies (
    id TEXT PRIMARY KEY,
    city_id TEXT NOT NULL,
    policy_key TEXT NOT NULL,
    level INTEGER NOT NULL CHECK (level BETWEEN 1 AND 3),
    passed_tick INTEGER NOT NULL,
    expires_tick INTEGER,
    sponsor_id TEXT,
    effect_json TEXT NOT NULL
) STRICT;

CREATE TABLE favours (
    id TEXT PRIMARY KEY,
    character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    official_type TEXT NOT NULL,
    official_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    obtained_tick INTEGER NOT NULL,
    expires_tick INTEGER NOT NULL,
    used_tick INTEGER,
    exposed INTEGER NOT NULL DEFAULT 0 CHECK (exposed IN (0, 1))
) STRICT;

CREATE TABLE city_finance (
    city_id TEXT NOT NULL,
    day INTEGER NOT NULL,
    tax_income_cents INTEGER NOT NULL DEFAULT 0,
    fees_cents INTEGER NOT NULL DEFAULT 0,
    police_spend_cents INTEGER NOT NULL DEFAULT 0,
    balance_cents INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (city_id, day)
) STRICT;

CREATE TABLE police_cases (
    id TEXT PRIMARY KEY,
    city_id TEXT NOT NULL,
    subject_type TEXT NOT NULL CHECK (subject_type IN ('character', 'org')),
    subject_id TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN (
        'open', 'investigating', 'warrant', 'arrested', 'trial', 'closed'
    )),
    evidence_points INTEGER NOT NULL DEFAULT 0 CHECK (evidence_points >= 0),
    progress_bps INTEGER NOT NULL DEFAULT 0 CHECK (progress_bps BETWEEN 0 AND 10000),
    opened_tick INTEGER NOT NULL,
    warrant_tick INTEGER,
    closed_tick INTEGER,
    closed_reason TEXT,
    last_action_tick INTEGER NOT NULL
) STRICT;

CREATE TABLE case_evidence (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    case_id TEXT NOT NULL REFERENCES police_cases(id) ON DELETE CASCADE,
    source_type TEXT NOT NULL CHECK (source_type IN (
        'crime', 'op', 'intel', 'surveillance', 'witness', 'event'
    )),
    source_id TEXT,
    points INTEGER NOT NULL CHECK (points > 0),
    created_tick INTEGER NOT NULL,
    concealed INTEGER NOT NULL DEFAULT 0 CHECK (concealed IN (0, 1))
) STRICT;

CREATE TABLE surveillance (
    id TEXT PRIMARY KEY,
    case_id TEXT NOT NULL REFERENCES police_cases(id) ON DELETE CASCADE,
    subject_character_id TEXT NOT NULL REFERENCES characters(id),
    city_id TEXT NOT NULL,
    target_type TEXT NOT NULL,
    target_id TEXT NOT NULL,
    level INTEGER NOT NULL CHECK (level BETWEEN 1 AND 3),
    starts_tick INTEGER NOT NULL,
    ends_tick INTEGER NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('active', 'ended', 'cancelled'))
) STRICT;

CREATE TABLE arrests (
    id TEXT PRIMARY KEY,
    character_id TEXT NOT NULL REFERENCES characters(id),
    case_id TEXT NOT NULL REFERENCES police_cases(id),
    city_id TEXT NOT NULL,
    arrested_tick INTEGER NOT NULL,
    jail_until_tick INTEGER NOT NULL,
    bail_cents INTEGER NOT NULL CHECK (bail_cents >= 0),
    evidence_points INTEGER NOT NULL CHECK (evidence_points >= 0),
    outcome TEXT NOT NULL CHECK (outcome IN ('jailed', 'released', 'bailed', 'escaped')),
    seized_json TEXT NOT NULL
) STRICT;

CREATE TABLE seizures (
    id TEXT PRIMARY KEY,
    arrest_id TEXT REFERENCES arrests(id),
    asset_type TEXT NOT NULL,
    asset_id TEXT NOT NULL,
    from_owner TEXT NOT NULL,
    value_cents INTEGER NOT NULL CHECK (value_cents >= 0),
    seized_tick INTEGER NOT NULL,
    auction_id TEXT REFERENCES auctions(id),
    status TEXT NOT NULL CHECK (status IN ('held', 'auctioned', 'recovered', 'returned'))
) STRICT;

-- ---------------------------------------------------------------------------
-- 2.12 World simulation
-- ---------------------------------------------------------------------------

CREATE TABLE ai_orgs (
    org_id TEXT PRIMARY KEY REFERENCES organizations(id) ON DELETE CASCADE,
    personality TEXT NOT NULL CHECK (personality IN ('aggressive', 'cautious', 'greedy', 'political')),
    goal_json TEXT,
    memory_json TEXT,
    home_city_id TEXT,
    aggression INTEGER NOT NULL DEFAULT 50 CHECK (aggression BETWEEN 0 AND 100),
    caution INTEGER NOT NULL DEFAULT 50 CHECK (caution BETWEEN 0 AND 100),
    greed INTEGER NOT NULL DEFAULT 50 CHECK (greed BETWEEN 0 AND 100),
    political_bias INTEGER NOT NULL DEFAULT 50 CHECK (political_bias BETWEEN 0 AND 100),
    next_action_tick INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE TABLE ai_characters (
    id TEXT PRIMARY KEY,
    org_id TEXT NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    attributes_json TEXT NOT NULL,
    rank_id TEXT NOT NULL,
    city_id TEXT,
    health INTEGER NOT NULL DEFAULT 100,
    status TEXT NOT NULL
) STRICT;

CREATE TABLE world_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    event_def_id TEXT NOT NULL,
    scope TEXT NOT NULL CHECK (scope IN ('world', 'city', 'district', 'org', 'character')),
    scope_id TEXT,
    started_tick INTEGER NOT NULL,
    ends_tick INTEGER,
    status TEXT NOT NULL CHECK (status IN ('active', 'ended')),
    effects_json TEXT NOT NULL,
    choice_json TEXT,
    source TEXT NOT NULL CHECK (source IN ('sim', 'player', 'admin'))
) STRICT;

CREATE TABLE event_modifiers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    world_event_id INTEGER NOT NULL REFERENCES world_events(id) ON DELETE CASCADE,
    target_type TEXT NOT NULL,
    target_id TEXT,
    modifier_key TEXT NOT NULL,
    value_bps INTEGER NOT NULL,
    starts_tick INTEGER NOT NULL,
    ends_tick INTEGER NOT NULL
) STRICT;

CREATE TABLE active_effects (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    target_type TEXT NOT NULL,
    target_id TEXT NOT NULL,
    effect_key TEXT NOT NULL,
    value_bps INTEGER NOT NULL,
    starts_tick INTEGER NOT NULL,
    ends_tick INTEGER NOT NULL,
    source_ref TEXT
) STRICT;

CREATE TABLE leaderboards (
    board_key TEXT NOT NULL,
    actor_type TEXT NOT NULL,
    actor_id TEXT NOT NULL,
    score INTEGER NOT NULL,
    period TEXT NOT NULL CHECK (period IN ('season', 'current')),
    updated_tick INTEGER NOT NULL,
    PRIMARY KEY (board_key, actor_type, actor_id, period)
) STRICT;

CREATE TABLE notifications (
    id TEXT PRIMARY KEY,
    player_id TEXT NOT NULL REFERENCES players(player_id),
    kind TEXT NOT NULL,
    title TEXT NOT NULL,
    body_json TEXT,
    ref_type TEXT,
    ref_id TEXT,
    created_tick INTEGER NOT NULL,
    read_utc_ms INTEGER,
    priority INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE TABLE chat_messages (
    id TEXT PRIMARY KEY,
    channel TEXT NOT NULL CHECK (channel IN ('world', 'city', 'district', 'org', 'dm')),
    channel_id TEXT NOT NULL,
    sender_player_id TEXT NOT NULL,
    sender_name TEXT NOT NULL,
    body TEXT NOT NULL,
    created_utc_ms INTEGER NOT NULL,
    tick INTEGER NOT NULL,
    deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
    deleted_by TEXT
) STRICT;

CREATE TABLE consent_flags (
    player_id TEXT NOT NULL REFERENCES players(player_id),
    flag TEXT NOT NULL,
    value TEXT NOT NULL,
    updated_utc_ms INTEGER NOT NULL,
    PRIMARY KEY (player_id, flag)
) STRICT;

CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_utc_ms INTEGER NOT NULL
) STRICT;

-- ---------------------------------------------------------------------------
-- 2.13 History, replication, snapshots
-- ---------------------------------------------------------------------------

CREATE TABLE commits (
    epoch INTEGER NOT NULL,
    seq INTEGER NOT NULL,
    prev_hash BLOB NOT NULL,
    state_hash BLOB NOT NULL,
    tick INTEGER NOT NULL,
    created_utc_ms INTEGER NOT NULL,
    event_count INTEGER NOT NULL DEFAULT 0,
    digest_json TEXT,
    host_sig BLOB,
    PRIMARY KEY (epoch, seq)
) STRICT;

CREATE TABLE commit_events (
    epoch INTEGER NOT NULL,
    seq INTEGER NOT NULL,
    idx INTEGER NOT NULL,
    event_json TEXT NOT NULL,
    visible_to_json TEXT NOT NULL,
    PRIMARY KEY (epoch, seq, idx),
    FOREIGN KEY (epoch, seq) REFERENCES commits(epoch, seq) ON DELETE CASCADE
) STRICT;

CREATE TABLE snapshots (
    id TEXT PRIMARY KEY,
    epoch INTEGER NOT NULL,
    seq INTEGER NOT NULL,
    state_hash BLOB NOT NULL,
    snapshot_hash BLOB NOT NULL,
    created_utc_ms INTEGER NOT NULL,
    created_tick INTEGER NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('genesis', 'checkpoint', 'shutdown', 'manual', 'backup')),
    size_bytes INTEGER NOT NULL CHECK (size_bytes >= 0),
    payload BLOB NOT NULL,
    host_sig BLOB,
    is_current INTEGER NOT NULL DEFAULT 0 CHECK (is_current IN (0, 1))
) STRICT;

CREATE TABLE snapshot_meta (
    snapshot_id TEXT PRIMARY KEY REFERENCES snapshots(id) ON DELETE CASCADE,
    rules_version INTEGER NOT NULL,
    content_version TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    schema_version INTEGER NOT NULL,
    checksum_ok INTEGER NOT NULL CHECK (checksum_ok IN (0, 1))
) STRICT;

CREATE TABLE replica_checkpoints (
    snapshot_id TEXT PRIMARY KEY,
    epoch INTEGER NOT NULL,
    seq INTEGER NOT NULL,
    state_hash BLOB NOT NULL,
    checkpoint_sig BLOB,
    received_utc_ms INTEGER NOT NULL,
    verified INTEGER NOT NULL DEFAULT 0 CHECK (verified IN (0, 1))
) STRICT;

-- ---------------------------------------------------------------------------
-- 2.14 Key indexes
-- ---------------------------------------------------------------------------

-- ledger
CREATE INDEX idx_ledger_entries_tx ON ledger_entries(tx_id);
CREATE INDEX idx_ledger_entries_account ON ledger_entries(account_id, id);
CREATE INDEX idx_ledger_transactions_tick ON ledger_transactions(tick);
CREATE INDEX idx_transfers_from ON transfers(from_account);
CREATE INDEX idx_transfers_to ON transfers(to_account);
CREATE INDEX idx_wallet_history_character ON wallet_history(character_id, id);

-- market and auctions
CREATE INDEX idx_market_listings_status ON market_listings(status, expires_tick);
CREATE INDEX idx_market_listings_active ON market_listings(asset_type, asset_def_id) WHERE status = 'active';
CREATE INDEX idx_market_offers_listing ON market_offers(listing_id);
CREATE INDEX idx_auctions_status ON auctions(status, end_tick);
CREATE INDEX idx_auction_bids_auction ON auction_bids(auction_id, amount_cents DESC);
CREATE INDEX idx_auction_bids_bidder ON auction_bids(bidder_player_id);
CREATE INDEX idx_trade_items_trade ON trade_items(trade_id);
CREATE INDEX idx_trade_confirmations_trade ON trade_confirmations(trade_id);

-- operations and time-based queries
CREATE INDEX idx_crime_ops_character ON crime_ops(character_id, status);
CREATE INDEX idx_crime_ops_status_ends ON crime_ops(status, ends_tick);
CREATE INDEX idx_crime_crew_op ON crime_crew(op_id);
CREATE INDEX idx_businesses_owner ON businesses(owner_type, owner_id);
CREATE INDEX idx_businesses_status ON businesses(status, next_income_tick);
CREATE INDEX idx_properties_owner ON properties(owner_type, owner_id);
CREATE INDEX idx_properties_district ON properties(city_id, district_id);
CREATE INDEX idx_property_upgrades_property ON property_upgrades(property_id);

-- characters and social
CREATE INDEX idx_characters_player ON characters(player_id);
CREATE INDEX idx_characters_name ON characters(name);
CREATE INDEX idx_characters_rank ON characters(rank_id);
CREATE INDEX idx_character_attributes_character ON character_attributes(character_id);
CREATE INDEX idx_character_skills_character ON character_skills(character_id);
CREATE INDEX idx_item_usage_log_instance ON item_usage_log(instance_id);
CREATE INDEX idx_items_owner ON items(owner_type, owner_id);
CREATE INDEX idx_items_def ON items(item_def_id);
CREATE INDEX idx_vehicles_owner ON vehicles(owner_type, owner_id);
CREATE INDEX idx_garage_slots_vehicle ON garage_slots(vehicle_instance_id);
CREATE INDEX idx_crew_members_owner ON crew_members(owner_character_id);
CREATE INDEX idx_crew_training_member ON crew_training(crew_member_id);
CREATE INDEX idx_crew_gear_member ON crew_gear(crew_member_id);
CREATE INDEX idx_discoveries_character ON discoveries(character_id);
CREATE INDEX idx_achievements_character ON achievements(character_id);
CREATE INDEX idx_notifications_player ON notifications(player_id, read_utc_ms, created_tick);
CREATE INDEX idx_reputation_events_player ON reputation_events(player_id);

-- orgs and war
CREATE INDEX idx_org_members_character ON org_members(character_id);
CREATE INDEX idx_org_members_org_rank ON org_members(org_id, rank_index);
CREATE INDEX idx_org_applications_org ON org_applications(org_id);
CREATE INDEX idx_org_applications_character ON org_applications(character_id);
CREATE INDEX idx_org_invites_org ON org_invites(org_id);
CREATE INDEX idx_org_invites_character ON org_invites(character_id);
CREATE INDEX idx_battles_status_resolve ON battles(status, resolve_tick);
CREATE INDEX idx_battles_war ON battles(war_id);
CREATE INDEX idx_battles_attackers ON battles(attacker_org_id);
CREATE INDEX idx_battles_defenders ON battles(defender_org_id);
CREATE INDEX idx_battle_assignments_battle ON battle_assignments(battle_id);
CREATE INDEX idx_wars_status ON wars(status);
CREATE INDEX idx_wars_attacker ON wars(attacker_org_id);
CREATE INDEX idx_wars_defender ON wars(defender_org_id);
CREATE INDEX idx_treaties_war ON treaties(war_id);
CREATE INDEX idx_treaties_org_a ON treaties(org_a_id);
CREATE INDEX idx_treaties_org_b ON treaties(org_b_id);
CREATE INDEX idx_diplomacy_org_b ON diplomacy(org_b_id);
CREATE INDEX idx_diplomatic_offers_to ON diplomatic_offers(to_org_id, status);
CREATE INDEX idx_diplomatic_offers_from ON diplomatic_offers(from_org_id);
CREATE INDEX idx_report_reads_player ON report_reads(player_id);
CREATE INDEX idx_reports_kind ON reports(kind, created_tick);

-- territory
CREATE INDEX idx_districts_city ON districts(city_id);
CREATE INDEX idx_districts_owner_org ON districts(owner_org_id);
CREATE INDEX idx_district_history_district ON district_history(district_id, tick DESC);
CREATE INDEX idx_district_actions_status ON district_actions(status, ends_tick);
CREATE INDEX idx_district_actions_district ON district_actions(district_id);

-- police and politics
CREATE INDEX idx_police_cases_subject ON police_cases(subject_type, subject_id, status);
CREATE INDEX idx_police_cases_status ON police_cases(status, last_action_tick);
CREATE INDEX idx_police_cases_city ON police_cases(city_id);
CREATE INDEX idx_case_evidence_case ON case_evidence(case_id);
CREATE INDEX idx_surveillance_case ON surveillance(case_id);
CREATE INDEX idx_surveillance_subject ON surveillance(subject_character_id);
CREATE INDEX idx_arrests_character ON arrests(character_id, arrested_tick);
CREATE INDEX idx_arrests_case ON arrests(case_id);
CREATE INDEX idx_seizures_arrest ON seizures(arrest_id);
CREATE INDEX idx_seizures_auction ON seizures(auction_id);
CREATE INDEX idx_candidates_election ON candidates(election_id);
CREATE INDEX idx_policies_city ON policies(city_id, policy_key);
CREATE INDEX idx_favours_character ON favours(character_id);
CREATE INDEX idx_loans_character ON loans(character_id);
CREATE INDEX idx_loans_principal ON loans(principal_account);
CREATE INDEX idx_loans_interest ON loans(interest_account);

-- simulation and history
CREATE INDEX idx_world_events_status ON world_events(status, ends_tick);
CREATE INDEX idx_event_modifiers_event ON event_modifiers(world_event_id);
CREATE INDEX idx_active_effects_target ON active_effects(target_type, target_id, ends_tick);
CREATE INDEX idx_leaderboards_board ON leaderboards(board_key, period, score DESC);
CREATE INDEX idx_chat_messages_channel ON chat_messages(channel, channel_id, created_utc_ms DESC);
CREATE INDEX idx_ai_orgs_home ON ai_orgs(home_city_id);
CREATE INDEX idx_ai_characters_org ON ai_characters(org_id);
CREATE INDEX idx_commit_events_commit ON commit_events(epoch, seq);
CREATE INDEX idx_snapshots_epoch_seq ON snapshots(epoch, seq);
CREATE INDEX idx_snapshots_current ON snapshots(is_current) WHERE is_current = 1;
CREATE INDEX idx_moderation_actions_target ON moderation_actions(target_player_id);
