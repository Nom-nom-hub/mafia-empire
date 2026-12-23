-- Rival temperaments: commercial replaces greedy, territorial replaces political.
CREATE TABLE ai_orgs_new (
    org_id TEXT PRIMARY KEY REFERENCES organizations(id) ON DELETE CASCADE,
    personality TEXT NOT NULL CHECK (personality IN ('aggressive', 'cautious', 'commercial', 'territorial')),
    goal_json TEXT,
    memory_json TEXT,
    home_city_id TEXT,
    aggression INTEGER NOT NULL DEFAULT 50 CHECK (aggression BETWEEN 0 AND 100),
    caution INTEGER NOT NULL DEFAULT 50 CHECK (caution BETWEEN 0 AND 100),
    greed INTEGER NOT NULL DEFAULT 50 CHECK (greed BETWEEN 0 AND 100),
    political_bias INTEGER NOT NULL DEFAULT 50 CHECK (political_bias BETWEEN 0 AND 100),
    next_action_tick INTEGER NOT NULL DEFAULT 0
) STRICT;

INSERT INTO ai_orgs_new (
    org_id, personality, goal_json, memory_json, home_city_id,
    aggression, caution, greed, political_bias, next_action_tick
)
SELECT
    org_id,
    CASE personality
        WHEN 'greedy' THEN 'commercial'
        WHEN 'political' THEN 'territorial'
        ELSE personality
    END,
    goal_json, memory_json, home_city_id,
    aggression, caution, greed, political_bias, next_action_tick
FROM ai_orgs;

DROP TABLE ai_orgs;
ALTER TABLE ai_orgs_new RENAME TO ai_orgs;
CREATE INDEX idx_ai_orgs_home ON ai_orgs(home_city_id);
