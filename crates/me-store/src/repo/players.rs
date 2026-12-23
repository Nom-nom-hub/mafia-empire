//! Players, characters, attributes, skills, records and achievements.

use rusqlite::{Connection, OptionalExtension, params};

use crate::StoreError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPlayer {
    pub player_id: String,
    pub public_key: Vec<u8>,
    pub display_name: String,
    pub role: String,
    pub joined_utc_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerRow {
    pub player_id: String,
    pub display_name: String,
    pub role: String,
    pub reputation: i64,
    pub banned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewCharacter {
    pub id: String,
    pub player_id: String,
    pub name: String,
    pub background: String,
    pub rank_id: String,
    pub cash_account: Option<String>,
    pub city_id: Option<String>,
    pub created_tick: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterRow {
    pub id: String,
    pub player_id: String,
    pub name: String,
    pub background: String,
    pub level: i64,
    pub xp: i64,
    pub rank_id: String,
    pub cash_account: Option<String>,
    pub bank_account: Option<String>,
    pub city_id: Option<String>,
    pub jail_until_tick: Option<i64>,
    pub reputation: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RecordRow {
    pub crimes_done: i64,
    pub crimes_failed: i64,
    pub money_earned: i64,
    pub money_lost: i64,
    pub wars_won: i64,
    pub wars_lost: i64,
    pub arrests: i64,
    pub elections_won: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AchievementRow {
    pub achievement_id: String,
    pub progress: i64,
    pub unlocked_tick: Option<i64>,
    pub claimed: bool,
}

pub fn insert_player(conn: &Connection, player: &NewPlayer) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO players (player_id, public_key, display_name, role, joined_utc_ms)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            player.player_id,
            player.public_key,
            player.display_name,
            player.role,
            player.joined_utc_ms
        ],
    )?;
    Ok(())
}

pub fn get_player(conn: &Connection, player_id: &str) -> Result<PlayerRow, StoreError> {
    conn.query_row(
        "SELECT player_id, display_name, role, reputation, banned
         FROM players WHERE player_id = ?1",
        params![player_id],
        |row| {
            Ok(PlayerRow {
                player_id: row.get(0)?,
                display_name: row.get(1)?,
                role: row.get(2)?,
                reputation: row.get(3)?,
                banned: row.get::<_, i64>(4)? != 0,
            })
        },
    )
    .optional()?
    .ok_or_else(|| StoreError::NotFound {
        table: "players",
        id: player_id.to_owned(),
    })
}

pub fn set_player_reputation(
    conn: &Connection,
    player_id: &str,
    reputation: i64,
) -> Result<(), StoreError> {
    let changed = conn.execute(
        "UPDATE players SET reputation = ?1 WHERE player_id = ?2",
        params![reputation, player_id],
    )?;
    if changed == 0 {
        return Err(StoreError::NotFound {
            table: "players",
            id: player_id.to_owned(),
        });
    }
    Ok(())
}

pub fn insert_character(conn: &Connection, character: &NewCharacter) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO characters (
            id, player_id, name, background, rank_id, cash_account, city_id, created_tick
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            character.id,
            character.player_id,
            character.name,
            character.background,
            character.rank_id,
            character.cash_account,
            character.city_id,
            character.created_tick
        ],
    )?;
    Ok(())
}

pub fn get_character(conn: &Connection, id: &str) -> Result<CharacterRow, StoreError> {
    conn.query_row(
        "SELECT c.id, c.player_id, c.name, c.background, c.level, c.xp, c.rank_id,
                c.cash_account, c.bank_account, c.city_id, c.jail_until_tick,
                COALESCE(p.reputation, 0)
         FROM characters c JOIN players p ON p.player_id = c.player_id
         WHERE c.id = ?1",
        params![id],
        |row| {
            Ok(CharacterRow {
                id: row.get(0)?,
                player_id: row.get(1)?,
                name: row.get(2)?,
                background: row.get(3)?,
                level: row.get(4)?,
                xp: row.get(5)?,
                rank_id: row.get(6)?,
                cash_account: row.get(7)?,
                bank_account: row.get(8)?,
                city_id: row.get(9)?,
                jail_until_tick: row.get(10)?,
                reputation: row.get(11)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| StoreError::NotFound {
        table: "characters",
        id: id.to_owned(),
    })
}

/// Insert or replace one attribute value (1..=100).
pub fn set_attribute(
    conn: &Connection,
    character_id: &str,
    attribute_id: &str,
    value: i64,
) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO character_attributes (character_id, attribute_id, value)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(character_id, attribute_id) DO UPDATE SET value = excluded.value",
        params![character_id, attribute_id, value],
    )?;
    Ok(())
}

pub fn list_attributes(
    conn: &Connection,
    character_id: &str,
) -> Result<Vec<(String, i64)>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT attribute_id, value FROM character_attributes
         WHERE character_id = ?1 ORDER BY attribute_id",
    )?;
    let rows = stmt.query_map(params![character_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Insert or replace one skill rank (0..=5).
pub fn set_skill(
    conn: &Connection,
    character_id: &str,
    skill_id: &str,
    rank: i64,
) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO character_skills (character_id, skill_id, rank)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(character_id, skill_id) DO UPDATE SET rank = excluded.rank",
        params![character_id, skill_id, rank],
    )?;
    Ok(())
}

pub fn list_skills(
    conn: &Connection,
    character_id: &str,
) -> Result<Vec<(String, i64)>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT skill_id, rank FROM character_skills WHERE character_id = ?1 ORDER BY skill_id",
    )?;
    let rows = stmt.query_map(params![character_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn upsert_record(
    conn: &Connection,
    character_id: &str,
    record: &RecordRow,
) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO character_records (
            character_id, crimes_done, crimes_failed, money_earned, money_lost,
            wars_won, wars_lost, arrests, elections_won
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(character_id) DO UPDATE SET
            crimes_done = excluded.crimes_done,
            crimes_failed = excluded.crimes_failed,
            money_earned = excluded.money_earned,
            money_lost = excluded.money_lost,
            wars_won = excluded.wars_won,
            wars_lost = excluded.wars_lost,
            arrests = excluded.arrests,
            elections_won = excluded.elections_won",
        params![
            character_id,
            record.crimes_done,
            record.crimes_failed,
            record.money_earned,
            record.money_lost,
            record.wars_won,
            record.wars_lost,
            record.arrests,
            record.elections_won
        ],
    )?;
    Ok(())
}

pub fn get_record(conn: &Connection, character_id: &str) -> Result<RecordRow, StoreError> {
    conn.query_row(
        "SELECT crimes_done, crimes_failed, money_earned, money_lost,
                wars_won, wars_lost, arrests, elections_won
         FROM character_records WHERE character_id = ?1",
        params![character_id],
        |row| {
            Ok(RecordRow {
                crimes_done: row.get(0)?,
                crimes_failed: row.get(1)?,
                money_earned: row.get(2)?,
                money_lost: row.get(3)?,
                wars_won: row.get(4)?,
                wars_lost: row.get(5)?,
                arrests: row.get(6)?,
                elections_won: row.get(7)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| StoreError::NotFound {
        table: "character_records",
        id: character_id.to_owned(),
    })
}

pub fn set_achievement(
    conn: &Connection,
    character_id: &str,
    achievement_id: &str,
    progress: i64,
    unlocked_tick: Option<i64>,
    claimed: bool,
) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO achievements (character_id, achievement_id, progress, unlocked_tick, claimed)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(character_id, achievement_id) DO UPDATE SET
            progress = excluded.progress,
            unlocked_tick = excluded.unlocked_tick,
            claimed = excluded.claimed",
        params![
            character_id,
            achievement_id,
            progress,
            unlocked_tick,
            i64::from(claimed)
        ],
    )?;
    Ok(())
}

pub fn list_achievements(
    conn: &Connection,
    character_id: &str,
) -> Result<Vec<AchievementRow>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT achievement_id, progress, unlocked_tick, claimed
         FROM achievements WHERE character_id = ?1 ORDER BY achievement_id",
    )?;
    let rows = stmt.query_map(params![character_id], |row| {
        Ok(AchievementRow {
            achievement_id: row.get(0)?,
            progress: row.get(1)?,
            unlocked_tick: row.get(2)?,
            claimed: row.get::<_, i64>(3)? != 0,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}
