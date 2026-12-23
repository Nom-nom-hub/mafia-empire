-- World schema v1: world metadata and the versioned save table.
-- Phase 2 adds the full game schema as later migrations.

CREATE TABLE world_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;

CREATE TABLE saves (
    id TEXT PRIMARY KEY,
    format_version INTEGER NOT NULL CHECK (format_version >= 1),
    rules_version INTEGER NOT NULL CHECK (rules_version >= 1),
    content_version TEXT NOT NULL CHECK (length(content_version) > 0),
    content_hash TEXT NOT NULL CHECK (length(content_hash) > 0),
    created_utc_ms INTEGER NOT NULL CHECK (created_utc_ms >= 0),
    payload TEXT NOT NULL,
    checksum TEXT NOT NULL
) STRICT;
