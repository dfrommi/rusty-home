CREATE TABLE IF NOT EXISTS command_execution (
    id INTEGER PRIMARY KEY,
    timestamp_us INTEGER NOT NULL,
    target TEXT NOT NULL,
    command TEXT NOT NULL,
    source TEXT NOT NULL,
    user_trigger_id INTEGER
) STRICT;
CREATE INDEX IF NOT EXISTS command_execution_target_id_idx ON command_execution (target, id);
