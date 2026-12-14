// ═══════════════════════════════════════════════════════════════════════
//  bazus · store
//  Everything Bazus remembers about this PC, in one file with a size limit.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! The recorder writes here all day, and the interface reads at the same
//! time. SQLite's write-ahead log allows exactly that: one writer and any
//! number of readers, without either waiting for the other.
//!
//! A monitoring tool that fills the disk has become the problem it reports.
//! So [`Store::tidy`] thins old samples, forgets very old ones, and enforces
//! a hard limit on the size of the file.

mod home;

use std::{collections::BTreeMap, path::Path, time::Duration};

use bazus_engine::{dismiss::Dismissal, watch::Watch};
use bazus_model::{ChangeKind, Fact, Moment, Record, DAY, MINUTE};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};

pub use home::Home;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("the Bazus database could not be used: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("a stored record could not be read: {0}")]
    Record(#[from] serde_json::Error),
    #[error("this database was made by a newer version of Bazus")]
    TooNew,
}

pub type Result<T> = std::result::Result<T, StoreError>;

/// Raised only when the tables change shape.
const SCHEMA_VERSION: i32 = 1;

/// What to keep, and for how long.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// After this, only one performance sample a minute is kept.
    pub full_detail: Moment,
    /// After this, performance samples are forgotten.
    pub samples: Moment,
    /// After this, everything else is forgotten. Changes are small and gain
    /// value with age, so they live much longer than samples.
    pub history: Moment,
    /// Hard limit for the file, whatever the rules above allow.
    pub bytes: i64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { full_detail: DAY, samples: 14 * DAY, history: 90 * DAY, bytes: 256 * 1024 * 1024 }
    }
}

pub struct Store {
    db: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::prepare(Connection::open(path)?)
    }

    /// For the interface and the command line: can look, cannot touch.
    pub fn open_to_read(path: &Path) -> Result<Self> {
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.busy_timeout(Duration::from_secs(5))?;
        Ok(Store { db })
    }

    pub fn in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(db: Connection) -> Result<Self> {
        db.busy_timeout(Duration::from_secs(5))?;
        // Must be set before the first table exists, or space freed by
        // `tidy` would never be given back to the disk.
        db.pragma_update(None, "auto_vacuum", "INCREMENTAL")?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        // A power cut may lose the last few seconds. It cannot corrupt the
        // file, and it saves a disk flush for every sample.
        db.pragma_update(None, "synchronous", "NORMAL")?;

        let version: i32 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(StoreError::TooNew);
        }
        db.execute_batch(include_str!("schema.sql"))?;
        db.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        Ok(Store { db })
    }

    // ── Records ────────────────────────────────────────────────────────

    /// All or nothing: a batch is never half written.
    pub fn append(&mut self, records: &[Record]) -> Result<()> {
        let batch = self.db.transaction()?;
        {
            let mut insert =
                batch.prepare_cached("INSERT INTO records (at, kind, body) VALUES (?1, ?2, ?3)")?;
            for record in records {
                insert.execute(params![record.at(), record.kind(), serde_json::to_string(record)?])?;
            }
        }
        batch.commit()?;
        Ok(())
    }

    /// Everything between two moments, oldest first.
    pub fn records(&self, from: Moment, to: Moment) -> Result<Vec<Record>> {
        let mut query = self
            .db
            .prepare_cached("SELECT kind, body FROM records WHERE at BETWEEN ?1 AND ?2 ORDER BY at, id")?;
        let mut rows = query.query([from, to])?;
        let mut records = Vec::new();
        while let Some(row) = rows.next()? {
            // Read straight from SQLite's own memory. Two weeks are tens of
            // thousands of rows, and copying each one first is wasted work.
            let text = |column| row.get_ref(column)?.as_str().map_err(rusqlite::Error::from);
            let body = text(1)?;
            // JSON that says its own type has to be read twice: once to find
            // the type, once for real. The column already knows.
            records.push(match text(0)? {
                "sample" => Record::Sample(serde_json::from_str(body)?),
                "event" => Record::Event(serde_json::from_str(body)?),
                "change" => Record::Change(serde_json::from_str(body)?),
                _ => Record::Reading(serde_json::from_str(body)?),
            });
        }
        Ok(records)
    }

    /// The oldest and the newest moment kept, or nothing for an empty history.
    pub fn span(&self) -> Result<Option<(Moment, Moment)>> {
        Ok(self.db.query_row("SELECT MIN(at), MAX(at) FROM records", [], |row| {
            Ok(row.get::<_, Option<Moment>>(0)?.zip(row.get::<_, Option<Moment>>(1)?))
        })?)
    }

    /// A number that grows whenever something other than a sample is stored.
    /// Asking this is far cheaper than asking "what is new?".
    pub fn latest_news(&self) -> Result<i64> {
        Ok(self.db.query_row(
            "SELECT COALESCE(MAX(id), 0) FROM records WHERE kind IN ('event', 'change', 'reading')",
            [],
            |row| row.get(0),
        )?)
    }

    /// How much of a period was actually recorded. Each minute with at least
    /// one sample counts as a minute.
    pub fn recorded_time(&self, from: Moment, to: Moment) -> Result<Moment> {
        let minutes: i64 = self.db.query_row(
            "SELECT COUNT(DISTINCT at / ?3) FROM records WHERE kind = 'sample' AND at BETWEEN ?1 AND ?2",
            [from, to, MINUTE],
            |row| row.get(0),
        )?;
        Ok(minutes * MINUTE)
    }

    // ── Facts ──────────────────────────────────────────────────────────

    pub fn facts(&self) -> Result<Vec<Fact>> {
        let mut query = self.db.prepare("SELECT body FROM facts ORDER BY key")?;
        let rows = query.query_map([], |row| row.get::<_, String>(0))?;
        rows.map(|body| Ok(serde_json::from_str(&body?)?)).collect()
    }

    /// Replaces the whole picture in one go, so that a fact which disappeared
    /// really is gone.
    pub fn replace_facts(&mut self, facts: &[Fact]) -> Result<()> {
        let batch = self.db.transaction()?;
        batch.execute("DELETE FROM facts", [])?;
        // Two identical devices produce the same key. One is enough.
        let by_key: BTreeMap<(ChangeKind, &str), &Fact> =
            facts.iter().map(|f| ((f.kind, f.subject.as_str()), f)).collect();
        for ((kind, subject), fact) in by_key {
            batch.execute(
                "INSERT INTO facts (key, body) VALUES (?1, ?2)",
                params![format!("{kind:?}/{subject}"), serde_json::to_string(fact)?],
            )?;
        }
        batch.commit()?;
        Ok(())
    }

    // ── Watches ────────────────────────────────────────────────────────

    pub fn watch(&self, watch: &Watch) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO watches (finding, body) VALUES (?1, ?2)",
            params![watch.finding, serde_json::to_string(watch)?],
        )?;
        Ok(())
    }

    pub fn stop_watching(&self, finding: &str) -> Result<()> {
        self.db.execute("DELETE FROM watches WHERE finding = ?1", [finding])?;
        Ok(())
    }

    pub fn watches(&self) -> Result<Vec<Watch>> {
        let mut query = self.db.prepare("SELECT body FROM watches ORDER BY finding")?;
        let rows = query.query_map([], |row| row.get::<_, String>(0))?;
        rows.map(|body| Ok(serde_json::from_str(&body?)?)).collect()
    }

    // ── Dismissed ──────────────────────────────────────────────────────

    pub fn dismiss(&self, dismissal: &Dismissal) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO dismissed (finding, body) VALUES (?1, ?2)",
            params![dismissal.finding, serde_json::to_string(dismissal)?],
        )?;
        Ok(())
    }

    pub fn bring_back(&self, finding: &str) -> Result<()> {
        self.db.execute("DELETE FROM dismissed WHERE finding = ?1", [finding])?;
        Ok(())
    }

    pub fn dismissed(&self) -> Result<Vec<Dismissal>> {
        let mut query = self.db.prepare("SELECT body FROM dismissed ORDER BY finding")?;
        let rows = query.query_map([], |row| row.get::<_, String>(0))?;
        rows.map(|body| Ok(serde_json::from_str(&body?)?)).collect()
    }

    // ── Notes ──────────────────────────────────────────────────────────

    pub fn note(&self, name: &str) -> Result<Option<String>> {
        Ok(self.db.query_row("SELECT value FROM notes WHERE name = ?1", [name], |r| r.get(0)).optional()?)
    }

    pub fn set_note(&self, name: &str, value: &str) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO notes (name, value) VALUES (?1, ?2)", [name, value])?;
        Ok(())
    }

    // ── Housekeeping ───────────────────────────────────────────────────

    /// Bytes in use, not counting space that is already free inside the file.
    pub fn size(&self) -> Result<i64> {
        let number = |name| self.db.pragma_query_value(None, name, |row| row.get::<_, i64>(0));
        Ok((number("page_count")? - number("freelist_count")?) * number("page_size")?)
    }

    pub fn tidy(&mut self, now: Moment, limits: Limits) -> Result<()> {
        // Keep the first sample of every old minute.
        self.db.execute(
            "DELETE FROM records WHERE kind = 'sample' AND at < ?1 AND id NOT IN (
                 SELECT MIN(id) FROM records WHERE kind = 'sample' AND at < ?1 GROUP BY at / ?2)",
            [now - limits.full_detail, MINUTE],
        )?;
        self.db.execute("DELETE FROM records WHERE kind = 'sample' AND at < ?1", [now - limits.samples])?;
        self.db.execute("DELETE FROM records WHERE at < ?1", [now - limits.history])?;

        // Still too big? Give up the oldest samples first, then the oldest of
        // anything. Every round removes something, so this always ends.
        while self.size()? > limits.bytes {
            let samples = self.db.execute(
                "DELETE FROM records WHERE id IN
                     (SELECT id FROM records WHERE kind = 'sample' ORDER BY at LIMIT 5000)",
                [],
            )?;
            if samples == 0
                && self.db.execute(
                    "DELETE FROM records WHERE id IN (SELECT id FROM records ORDER BY at LIMIT 1000)",
                    [],
                )? == 0
            {
                break;
            }
        }
        self.db.execute_batch("PRAGMA incremental_vacuum; PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bazus_model::{Change, Sample, SECOND};

    fn sample(at: Moment) -> Record {
        Record::Sample(Sample { at, cpu: 1.0, memory: 2.0, disk: 3.0, processes: vec![] })
    }

    fn change(at: Moment) -> Record {
        Record::Change(Change {
            at,
            not_before: None,
            kind: ChangeKind::App,
            subject: "Ledger".into(),
            before: None,
            after: Some("1".into()),
            hints: vec![],
        })
    }

    #[test]
    fn what_goes_in_comes_out_in_order() {
        let mut store = Store::in_memory().unwrap();
        store.append(&[change(20), sample(10), sample(30)]).unwrap();
        let times: Vec<_> = store.records(0, 25).unwrap().iter().map(Record::at).collect();
        assert_eq!(times, [10, 20]);
    }

    #[test]
    fn the_span_covers_everything_kept() {
        let mut store = Store::in_memory().unwrap();
        assert_eq!(store.span().unwrap(), None);
        store.append(&[change(20), sample(10), sample(30)]).unwrap();
        assert_eq!(store.span().unwrap(), Some((10, 30)));
    }

    #[test]
    fn old_samples_are_thinned_and_recent_ones_are_not() {
        let mut store = Store::in_memory().unwrap();
        let now = 100 * DAY;
        let old: Vec<_> = (0..60).map(|n| sample(now - 2 * DAY + n * 10 * SECOND)).collect();
        let new: Vec<_> = (0..60).map(|n| sample(now - 10 * MINUTE + n * 10 * SECOND)).collect();
        store.append(&old).unwrap();
        store.append(&new).unwrap();
        store.tidy(now, Limits::default()).unwrap();
        assert_eq!(store.records(0, now - DAY).unwrap().len(), 10);
        assert_eq!(store.records(now - DAY, now).unwrap().len(), 60);
    }

    #[test]
    fn the_size_limit_wins_and_changes_outlive_samples() {
        let folder = tempfile::tempdir().unwrap();
        let mut store = Store::open(&folder.path().join("test.db")).unwrap();
        let now = 100 * DAY;
        store.append(&[change(now - 5 * DAY)]).unwrap();
        let many: Vec<_> = (0..30_000).map(|n| sample(now - n * SECOND)).collect();
        store.append(&many).unwrap();
        let limits = Limits { bytes: 1024 * 1024, ..Limits::default() };
        assert!(store.size().unwrap() > limits.bytes);
        store.tidy(now, limits).unwrap();
        assert!(store.size().unwrap() <= limits.bytes);
        assert!(store.records(0, now).unwrap().iter().any(|r| r.kind() == "change"));
    }

    #[test]
    fn a_reader_works_beside_the_writer_and_cannot_write() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("test.db");
        let mut writer = Store::open(&path).unwrap();
        writer.append(&[sample(1)]).unwrap();
        let mut reader = Store::open_to_read(&path).unwrap();
        writer.append(&[sample(2)]).unwrap();
        assert_eq!(reader.records(0, 9).unwrap().len(), 2);
        assert!(reader.append(&[sample(3)]).is_err());
    }

    #[test]
    fn a_newer_database_is_left_alone() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("test.db");
        let db = Connection::open(&path).unwrap();
        db.pragma_update(None, "user_version", 99).unwrap();
        assert!(matches!(Store::open(&path), Err(StoreError::TooNew)));
    }
}
