PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;
PRAGMA secure_delete = ON;
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS agents (
    id INTEGER PRIMARY KEY, label TEXT NOT NULL, digest TEXT UNIQUE NOT NULL,
    readonly INTEGER NOT NULL, expires INTEGER, revoked INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS approvals (
    id TEXT PRIMARY KEY, agent INTEGER NOT NULL REFERENCES agents(id),
    tool TEXT NOT NULL, args TEXT NOT NULL, expires INTEGER NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('pending','approved','rejected','consumed','expired'))
);
CREATE INDEX IF NOT EXISTS request_owner ON approvals(agent,state);
CREATE TABLE IF NOT EXISTS activity (
    id INTEGER PRIMARY KEY, at INTEGER NOT NULL, actor TEXT NOT NULL,
    operation TEXT NOT NULL, outcome TEXT NOT NULL
);
CREATE VIRTUAL TABLE IF NOT EXISTS memory USING fts5(body,kind UNINDEXED,author UNINDEXED,created UNINDEXED);



-- Keep stable note identifiers even after deleting the last FTS row.
CREATE TABLE IF NOT EXISTS note_sequence (id INTEGER PRIMARY KEY AUTOINCREMENT);
INSERT OR IGNORE INTO note_sequence SELECT max(rowid) FROM memory
    HAVING max(rowid) IS NOT NULL AND NOT EXISTS (SELECT 1 FROM note_sequence);
CREATE TABLE IF NOT EXISTS embeddings (
    note INTEGER PRIMARY KEY,
    vector BLOB NOT NULL CHECK (length(vector) BETWEEN 4 AND 32768)
);

CREATE TABLE IF NOT EXISTS scopes (
    agent INTEGER PRIMARY KEY REFERENCES agents(id),
    grants TEXT NOT NULL
);

-- Source text is retained only when the owner opts in.
CREATE TABLE IF NOT EXISTS checkpoints (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at INTEGER NOT NULL, actor TEXT NOT NULL, path TEXT NOT NULL,
    original TEXT, written_hash TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT, at INTEGER NOT NULL,
    actor TEXT NOT NULL, tool TEXT NOT NULL,
    outcome TEXT NOT NULL, elapsed_ms INTEGER
);

CREATE TABLE IF NOT EXISTS workflows (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    steps TEXT NOT NULL,
    definition_hash TEXT NOT NULL,
    minutes INTEGER NOT NULL,
    next_at INTEGER,
    state TEXT NOT NULL DEFAULT 'ready',
    position INTEGER NOT NULL DEFAULT 0,
    last_at INTEGER
);

CREATE TABLE IF NOT EXISTS connectors (
    name TEXT PRIMARY KEY,
    binding TEXT NOT NULL,
    enabled INTEGER NOT NULL,
    secret BLOB
);
