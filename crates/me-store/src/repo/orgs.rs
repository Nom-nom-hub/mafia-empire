//! Organizations, ranks, members, diplomacy, wars, battles and treaties.

use rusqlite::{Connection, OptionalExtension, params};

use crate::StoreError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewOrganization {
    pub id: String,
    pub name: String,
    pub tag: String,
    pub kind: String,
    pub treasury_account: String,
    pub recruiting: String,
    pub created_tick: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrganizationRow {
    pub id: String,
    pub name: String,
    pub tag: String,
    pub kind: String,
    pub treasury_account: String,
    pub prestige: i64,
    pub recruiting: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankRow {
    pub rank_index: i64,
    pub name: String,
    pub permissions_json: String,
    pub spend_limit_cents: i64,
    pub is_leader: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberRow {
    pub character_id: String,
    pub rank_index: i64,
    pub joined_tick: i64,
    pub contribution_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarRow {
    pub id: String,
    pub attacker_org_id: String,
    pub defender_org_id: String,
    pub casus_belli: String,
    pub status: String,
    pub attacker_score: i64,
    pub defender_score: i64,
    pub outcome: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreatyRow {
    pub id: String,
    pub war_id: Option<String>,
    pub org_a_id: String,
    pub org_b_id: String,
    pub kind: String,
    pub terms_json: String,
    pub broken_tick: Option<i64>,
}

pub fn insert_organization(conn: &Connection, org: &NewOrganization) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO organizations (
            id, name, tag, kind, treasury_account, recruiting, created_tick
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            org.id,
            org.name,
            org.tag,
            org.kind,
            org.treasury_account,
            org.recruiting,
            org.created_tick
        ],
    )?;
    Ok(())
}

pub fn get_organization(conn: &Connection, id: &str) -> Result<OrganizationRow, StoreError> {
    conn.query_row(
        "SELECT id, name, tag, kind, treasury_account, prestige, recruiting
         FROM organizations WHERE id = ?1",
        params![id],
        |row| {
            Ok(OrganizationRow {
                id: row.get(0)?,
                name: row.get(1)?,
                tag: row.get(2)?,
                kind: row.get(3)?,
                treasury_account: row.get(4)?,
                prestige: row.get(5)?,
                recruiting: row.get(6)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| StoreError::NotFound {
        table: "organizations",
        id: id.to_owned(),
    })
}

pub fn set_rank(
    conn: &Connection,
    org_id: &str,
    rank_index: i64,
    name: &str,
    permissions_json: &str,
    spend_limit_cents: i64,
    is_leader: bool,
) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO org_ranks (org_id, rank_index, name, permissions_json, spend_limit_cents, is_leader)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(org_id, rank_index) DO UPDATE SET
            name = excluded.name,
            permissions_json = excluded.permissions_json,
            spend_limit_cents = excluded.spend_limit_cents,
            is_leader = excluded.is_leader",
        params![
            org_id,
            rank_index,
            name,
            permissions_json,
            spend_limit_cents,
            i64::from(is_leader)
        ],
    )?;
    Ok(())
}

pub fn list_ranks(conn: &Connection, org_id: &str) -> Result<Vec<RankRow>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT rank_index, name, permissions_json, spend_limit_cents, is_leader
         FROM org_ranks WHERE org_id = ?1 ORDER BY rank_index",
    )?;
    let rows = stmt.query_map(params![org_id], |row| {
        Ok(RankRow {
            rank_index: row.get(0)?,
            name: row.get(1)?,
            permissions_json: row.get(2)?,
            spend_limit_cents: row.get(3)?,
            is_leader: row.get::<_, i64>(4)? != 0,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn add_member(
    conn: &Connection,
    org_id: &str,
    character_id: &str,
    rank_index: i64,
    joined_tick: i64,
) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO org_members (org_id, character_id, rank_index, joined_tick, status)
         VALUES (?1, ?2, ?3, ?4, 'active')",
        params![org_id, character_id, rank_index, joined_tick],
    )?;
    Ok(())
}

pub fn set_member_rank(
    conn: &Connection,
    org_id: &str,
    character_id: &str,
    rank_index: i64,
) -> Result<(), StoreError> {
    let changed = conn.execute(
        "UPDATE org_members SET rank_index = ?1 WHERE org_id = ?2 AND character_id = ?3",
        params![rank_index, org_id, character_id],
    )?;
    if changed == 0 {
        return Err(StoreError::NotFound {
            table: "org_members",
            id: format!("{org_id}/{character_id}"),
        });
    }
    Ok(())
}

pub fn list_members(conn: &Connection, org_id: &str) -> Result<Vec<MemberRow>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT character_id, rank_index, joined_tick, contribution_cents
         FROM org_members WHERE org_id = ?1 ORDER BY rank_index DESC, joined_tick, character_id",
    )?;
    let rows = stmt.query_map(params![org_id], |row| {
        Ok(MemberRow {
            character_id: row.get(0)?,
            rank_index: row.get(1)?,
            joined_tick: row.get(2)?,
            contribution_cents: row.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Store a diplomacy relation. `org_a` must sort before `org_b`.
pub fn set_diplomacy(
    conn: &Connection,
    id: &str,
    org_a_id: &str,
    org_b_id: &str,
    relation: &str,
    since_tick: i64,
) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO diplomacy (id, org_a_id, org_b_id, relation, since_tick)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(org_a_id, org_b_id) DO UPDATE SET
            relation = excluded.relation, since_tick = excluded.since_tick",
        params![id, org_a_id, org_b_id, relation, since_tick],
    )?;
    Ok(())
}

pub fn get_diplomacy(
    conn: &Connection,
    org_a_id: &str,
    org_b_id: &str,
) -> Result<Option<String>, StoreError> {
    let relation = conn
        .query_row(
            "SELECT relation FROM diplomacy WHERE org_a_id = ?1 AND org_b_id = ?2",
            params![org_a_id, org_b_id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(relation)
}

pub fn insert_war(
    conn: &Connection,
    id: &str,
    attacker_org_id: &str,
    defender_org_id: &str,
    casus_belli: &str,
    declared_tick: i64,
    victory_condition_json: &str,
) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO wars (
            id, attacker_org_id, defender_org_id, casus_belli, declared_tick,
            status, victory_condition_json
         ) VALUES (?1, ?2, ?3, ?4, ?5, 'declared', ?6)",
        params![
            id,
            attacker_org_id,
            defender_org_id,
            casus_belli,
            declared_tick,
            victory_condition_json
        ],
    )?;
    Ok(())
}

/// Record the result of a battle on a war: scores and, if given, a new status.
pub fn update_war(
    conn: &Connection,
    id: &str,
    attacker_score: i64,
    defender_score: i64,
    status: &str,
    ended_tick: Option<i64>,
    outcome: Option<&str>,
) -> Result<(), StoreError> {
    let changed = conn.execute(
        "UPDATE wars
         SET attacker_score = ?1, defender_score = ?2, status = ?3,
             ended_tick = ?4, outcome = ?5
         WHERE id = ?6",
        params![
            attacker_score,
            defender_score,
            status,
            ended_tick,
            outcome,
            id
        ],
    )?;
    if changed == 0 {
        return Err(StoreError::NotFound {
            table: "wars",
            id: id.to_owned(),
        });
    }
    Ok(())
}

pub fn get_war(conn: &Connection, id: &str) -> Result<WarRow, StoreError> {
    conn.query_row(
        "SELECT id, attacker_org_id, defender_org_id, casus_belli, status,
                attacker_score, defender_score, outcome
         FROM wars WHERE id = ?1",
        params![id],
        |row| {
            Ok(WarRow {
                id: row.get(0)?,
                attacker_org_id: row.get(1)?,
                defender_org_id: row.get(2)?,
                casus_belli: row.get(3)?,
                status: row.get(4)?,
                attacker_score: row.get(5)?,
                defender_score: row.get(6)?,
                outcome: row.get(7)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| StoreError::NotFound {
        table: "wars",
        id: id.to_owned(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTreaty {
    pub id: String,
    pub war_id: Option<String>,
    pub org_a_id: String,
    pub org_b_id: String,
    pub kind: String,
    pub terms_json: String,
    pub signed_tick: i64,
}

pub fn insert_treaty(conn: &Connection, treaty: &NewTreaty) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO treaties (id, war_id, org_a_id, org_b_id, kind, terms_json, signed_tick)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            treaty.id,
            treaty.war_id,
            treaty.org_a_id,
            treaty.org_b_id,
            treaty.kind,
            treaty.terms_json,
            treaty.signed_tick
        ],
    )?;
    Ok(())
}

/// Break a treaty: record the tick and who broke it.
pub fn break_treaty(
    conn: &Connection,
    id: &str,
    broken_by: &str,
    tick: i64,
) -> Result<(), StoreError> {
    let changed = conn.execute(
        "UPDATE treaties SET broken_tick = ?1, broken_by = ?2 WHERE id = ?3",
        params![tick, broken_by, id],
    )?;
    if changed == 0 {
        return Err(StoreError::NotFound {
            table: "treaties",
            id: id.to_owned(),
        });
    }
    Ok(())
}

pub fn get_treaty(conn: &Connection, id: &str) -> Result<TreatyRow, StoreError> {
    conn.query_row(
        "SELECT id, war_id, org_a_id, org_b_id, kind, terms_json, broken_tick
         FROM treaties WHERE id = ?1",
        params![id],
        |row| {
            Ok(TreatyRow {
                id: row.get(0)?,
                war_id: row.get(1)?,
                org_a_id: row.get(2)?,
                org_b_id: row.get(3)?,
                kind: row.get(4)?,
                terms_json: row.get(5)?,
                broken_tick: row.get(6)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| StoreError::NotFound {
        table: "treaties",
        id: id.to_owned(),
    })
}
