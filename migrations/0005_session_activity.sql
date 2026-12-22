ALTER TABLE sessions ADD COLUMN last_used_at TEXT NOT NULL DEFAULT '';

UPDATE sessions SET last_used_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now');
