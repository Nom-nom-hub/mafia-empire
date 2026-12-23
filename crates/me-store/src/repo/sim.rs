//! Notifications, chat messages, world events and snapshots.

use rusqlite::{Connection, OptionalExtension, params};

use crate::StoreError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewNotification {
    pub id: String,
    pub player_id: String,
    pub kind: String,
    pub title: String,
    pub body_json: Option<String>,
    pub created_tick: i64,
    pub priority: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationRow {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub created_tick: i64,
    pub read_utc_ms: Option<i64>,
    pub priority: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewChatMessage {
    pub id: String,
    pub channel: String,
    pub channel_id: String,
    pub sender_player_id: String,
    pub sender_name: String,
    pub body: String,
    pub created_utc_ms: i64,
    pub tick: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMessageRow {
    pub id: String,
    pub channel: String,
    pub sender_name: String,
    pub body: String,
    pub deleted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewWorldEvent {
    pub event_def_id: String,
    pub scope: String,
    pub scope_id: Option<String>,
    pub started_tick: i64,
    pub ends_tick: Option<i64>,
    pub effects_json: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldEventRow {
    pub id: i64,
    pub event_def_id: String,
    pub scope: String,
    pub status: String,
    pub started_tick: i64,
    pub ends_tick: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSnapshot {
    pub id: String,
    pub epoch: i64,
    pub seq: i64,
    pub state_hash: Vec<u8>,
    pub snapshot_hash: Vec<u8>,
    pub created_utc_ms: i64,
    pub created_tick: i64,
    pub kind: String,
    pub payload: Vec<u8>,
    pub rules_version: i64,
    pub content_version: String,
    pub content_hash: String,
    pub schema_version: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotRow {
    pub id: String,
    pub epoch: i64,
    pub seq: i64,
    pub kind: String,
    pub created_tick: i64,
    pub size_bytes: i64,
    pub is_current: bool,
    pub payload: Vec<u8>,
}

pub fn insert_notification(
    conn: &Connection,
    notification: &NewNotification,
) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO notifications (
            id, player_id, kind, title, body_json, created_tick, priority
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            notification.id,
            notification.player_id,
            notification.kind,
            notification.title,
            notification.body_json,
            notification.created_tick,
            notification.priority
        ],
    )?;
    Ok(())
}

pub fn list_notifications(
    conn: &Connection,
    player_id: &str,
    unread_only: bool,
) -> Result<Vec<NotificationRow>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, kind, title, created_tick, read_utc_ms, priority
         FROM notifications
         WHERE player_id = ?1 AND (?2 = 0 OR read_utc_ms IS NULL)
         ORDER BY priority DESC, created_tick DESC, id DESC",
    )?;
    let rows = stmt.query_map(params![player_id, i64::from(unread_only)], |row| {
        Ok(NotificationRow {
            id: row.get(0)?,
            kind: row.get(1)?,
            title: row.get(2)?,
            created_tick: row.get(3)?,
            read_utc_ms: row.get(4)?,
            priority: row.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn mark_notification_read(
    conn: &Connection,
    id: &str,
    read_utc_ms: i64,
) -> Result<(), StoreError> {
    let changed = conn.execute(
        "UPDATE notifications SET read_utc_ms = ?1 WHERE id = ?2",
        params![read_utc_ms, id],
    )?;
    if changed == 0 {
        return Err(StoreError::NotFound {
            table: "notifications",
            id: id.to_owned(),
        });
    }
    Ok(())
}

pub fn insert_chat_message(conn: &Connection, message: &NewChatMessage) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO chat_messages (
            id, channel, channel_id, sender_player_id, sender_name, body, created_utc_ms, tick
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            message.id,
            message.channel,
            message.channel_id,
            message.sender_player_id,
            message.sender_name,
            message.body,
            message.created_utc_ms,
            message.tick
        ],
    )?;
    Ok(())
}

/// Recent messages of one channel, oldest first, at most `limit`.
pub fn list_chat_messages(
    conn: &Connection,
    channel: &str,
    channel_id: &str,
    limit: i64,
) -> Result<Vec<ChatMessageRow>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, channel, sender_name, body, deleted
         FROM chat_messages
         WHERE channel = ?1 AND channel_id = ?2 AND deleted = 0
         ORDER BY created_utc_ms DESC, id DESC LIMIT ?3",
    )?;
    let rows = stmt.query_map(params![channel, channel_id, limit], |row| {
        Ok(ChatMessageRow {
            id: row.get(0)?,
            channel: row.get(1)?,
            sender_name: row.get(2)?,
            body: row.get(3)?,
            deleted: row.get::<_, i64>(4)? != 0,
        })
    })?;
    let mut messages = rows.collect::<Result<Vec<_>, _>>()?;
    messages.reverse();
    Ok(messages)
}

pub fn insert_world_event(conn: &Connection, event: &NewWorldEvent) -> Result<i64, StoreError> {
    conn.execute(
        "INSERT INTO world_events (
            event_def_id, scope, scope_id, started_tick, ends_tick,
            status, effects_json, source
         ) VALUES (?1, ?2, ?3, ?4, ?5, 'active', ?6, ?7)",
        params![
            event.event_def_id,
            event.scope,
            event.scope_id,
            event.started_tick,
            event.ends_tick,
            event.effects_json,
            event.source
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn list_active_world_events(conn: &Connection) -> Result<Vec<WorldEventRow>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, event_def_id, scope, status, started_tick, ends_tick
         FROM world_events WHERE status = 'active' ORDER BY id",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(WorldEventRow {
            id: row.get(0)?,
            event_def_id: row.get(1)?,
            scope: row.get(2)?,
            status: row.get(3)?,
            started_tick: row.get(4)?,
            ends_tick: row.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Store one snapshot plus its compatibility metadata, marking it current.
pub fn insert_snapshot(conn: &Connection, snapshot: &NewSnapshot) -> Result<(), StoreError> {
    let db_tx = conn.unchecked_transaction()?;
    db_tx.execute(
        "UPDATE snapshots SET is_current = 0 WHERE is_current = 1",
        [],
    )?;
    db_tx.execute(
        "INSERT INTO snapshots (
            id, epoch, seq, state_hash, snapshot_hash, created_utc_ms,
            created_tick, kind, size_bytes, payload, is_current
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 1)",
        params![
            snapshot.id,
            snapshot.epoch,
            snapshot.seq,
            snapshot.state_hash,
            snapshot.snapshot_hash,
            snapshot.created_utc_ms,
            snapshot.created_tick,
            snapshot.kind,
            i64::try_from(snapshot.payload.len()).unwrap_or(i64::MAX),
            snapshot.payload
        ],
    )?;
    db_tx.execute(
        "INSERT INTO snapshot_meta (
            snapshot_id, rules_version, content_version, content_hash, schema_version, checksum_ok
         ) VALUES (?1, ?2, ?3, ?4, ?5, 1)",
        params![
            snapshot.id,
            snapshot.rules_version,
            snapshot.content_version,
            snapshot.content_hash,
            snapshot.schema_version
        ],
    )?;
    db_tx.commit()?;
    Ok(())
}

/// The snapshot marked current, if any.
pub fn current_snapshot(conn: &Connection) -> Result<Option<SnapshotRow>, StoreError> {
    let row = conn
        .query_row(
            "SELECT id, epoch, seq, kind, created_tick, size_bytes, is_current, payload
             FROM snapshots WHERE is_current = 1",
            [],
            |row| {
                Ok(SnapshotRow {
                    id: row.get(0)?,
                    epoch: row.get(1)?,
                    seq: row.get(2)?,
                    kind: row.get(3)?,
                    created_tick: row.get(4)?,
                    size_bytes: row.get(5)?,
                    is_current: row.get::<_, i64>(6)? != 0,
                    payload: row.get(7)?,
                })
            },
        )
        .optional()?;
    Ok(row)
}
