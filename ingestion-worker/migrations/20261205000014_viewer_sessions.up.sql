-- Signed-in viewers (presence-gated refresh). A viewer signs a one-time message with a
-- tracked wallet and gets a session token; the worker reads the chain on its short
-- interval only while such a viewer is on screen, and POST /v1/ingest needs the token.
--
-- The row holds the SHA-256 of the token, never the token. A session lasts 30 days from
-- last_used_at (it slides), so a viewer who returns inside that time never signs again,
-- and a restart or a deploy signs nobody out.
--
-- Disposable like the rest of this database: after a loss every viewer signs in once more.
CREATE TABLE IF NOT EXISTS viewer_sessions (
    token_sha256 TEXT PRIMARY KEY,
    address TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_used_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
