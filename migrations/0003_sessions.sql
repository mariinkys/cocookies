DROP TABLE refresh_tokens;

CREATE TABLE sessions (
    token_hash TEXT NOT NULL PRIMARY KEY,
    user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at TEXT NOT NULL
);

CREATE INDEX idx_sessions_user_id ON sessions(user_id);

-- Earlier versions shipped an admin account with a publicly known password.
DELETE FROM users
WHERE id = '00000000-0000-0000-0000-000000000001'
  AND password = '$2y$10$Dm42cN7wQvU5L9fhOP4E5uOyogeKOvq4i7nuhhHcdPBW8ZD5Fd/0q'
  AND NOT EXISTS (SELECT 1 FROM recipes WHERE user_id = users.id);
