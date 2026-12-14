-- ═══════════════════════════════════════════════════════════════════════
--  bazus · store / schema
--  Five tables. The body of a record is the same JSON as everywhere else,
--  so the database, a case file and the interface never disagree.
--
--  Rayyan
-- ═══════════════════════════════════════════════════════════════════════

CREATE TABLE IF NOT EXISTS records (
    id    INTEGER PRIMARY KEY,
    at    INTEGER NOT NULL,          -- milliseconds since 1970, UTC
    kind  TEXT    NOT NULL,          -- event, change, sample, reading
    body  TEXT    NOT NULL
);
CREATE INDEX IF NOT EXISTS records_by_kind_and_time ON records (kind, at);

-- The latest known value of everything that is tracked for changes.
CREATE TABLE IF NOT EXISTS facts (
    key   TEXT PRIMARY KEY,
    body  TEXT NOT NULL
) WITHOUT ROWID;

-- "Watch this for 7 days."
CREATE TABLE IF NOT EXISTS watches (
    finding  TEXT PRIMARY KEY,
    body     TEXT NOT NULL
) WITHOUT ROWID;

-- "This isn't a problem."
CREATE TABLE IF NOT EXISTS dismissed (
    finding  TEXT PRIMARY KEY,
    body     TEXT NOT NULL
) WITHOUT ROWID;

-- Bookmarks and small settings.
CREATE TABLE IF NOT EXISTS notes (
    name   TEXT PRIMARY KEY,
    value  TEXT NOT NULL
) WITHOUT ROWID;
