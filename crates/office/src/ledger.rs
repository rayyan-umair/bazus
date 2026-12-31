// ═══════════════════════════════════════════════════════════════════════
//  bazus · office / ledger
//  Who may look, which PCs report, and who did what.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::{path::Path, time::Duration};

use anyhow::{ensure, Result};
use bazus_engine::fleet::Machine;
use bazus_model::{Moment, DAY};
use rusqlite::{params, Connection, OptionalExtension};

use crate::{guard, now, Pc, Report};

/// A PC that has been silent longer than this is left out of comparisons. It
/// cannot count as healthy when nobody knows how it is.
const FRESH: Moment = 3 * DAY;

const TABLES: &str = "
CREATE TABLE IF NOT EXISTS people (
    name      TEXT PRIMARY KEY,
    password  TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS pcs (
    name       TEXT PRIMARY KEY,
    token      TEXT NOT NULL UNIQUE,   -- a fingerprint, never the token
    last_seen  INTEGER,
    report     TEXT
);
CREATE TABLE IF NOT EXISTS audit (
    at    INTEGER NOT NULL,
    who   TEXT NOT NULL,
    what  TEXT NOT NULL
);";

pub struct Ledger {
    db: Connection,
}

impl Ledger {
    pub fn open(path: &Path) -> Result<Self> {
        Self::prepare(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(db: Connection) -> Result<Self> {
        db.busy_timeout(Duration::from_secs(5))?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.execute_batch(TABLES)?;
        Ok(Ledger { db })
    }

    // ── People ─────────────────────────────────────────────────────────

    pub fn set_person(&self, name: &str, password: &str) -> Result<()> {
        check_name(name)?;
        let hash = guard::hash_password(password)?;
        self.db.execute("INSERT OR REPLACE INTO people (name, password) VALUES (?1, ?2)", [name, &hash])?;
        self.note("command line", &format!("set the password of {name}"))
    }

    pub fn remove_person(&self, name: &str) -> Result<()> {
        let removed = self.db.execute("DELETE FROM people WHERE name = ?1", [name])?;
        ensure!(removed > 0, "There is nobody called {name}.");
        self.note("command line", &format!("removed {name}"))
    }

    pub fn password_of(&self, name: &str) -> Result<Option<String>> {
        let mut query = self.db.prepare_cached("SELECT password FROM people WHERE name = ?1")?;
        Ok(query.query_row([name], |row| row.get(0)).optional()?)
    }

    pub fn people(&self) -> Result<Vec<String>> {
        let mut query = self.db.prepare_cached("SELECT name FROM people ORDER BY name")?;
        let names = query.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?;
        Ok(names)
    }

    pub fn has_people(&self) -> Result<bool> {
        Ok(self.db.query_row("SELECT EXISTS (SELECT 1 FROM people)", [], |row| row.get(0))?)
    }

    // ── PCs ────────────────────────────────────────────────────────────

    /// Registers a PC and returns its token, which is shown this once. Doing
    /// it again for the same name replaces the token, so a lost one is dead.
    pub fn add_pc(&self, name: &str) -> Result<String> {
        check_name(name)?;
        let token = guard::new_token()?;
        self.db.execute(
            "INSERT INTO pcs (name, token) VALUES (?1, ?2) ON CONFLICT (name) DO UPDATE SET token = ?2",
            [name, &guard::fingerprint(&token)],
        )?;
        self.note("command line", &format!("made a token for {name}"))?;
        Ok(token)
    }

    pub fn remove_pc(&self, name: &str) -> Result<()> {
        let removed = self.db.execute("DELETE FROM pcs WHERE name = ?1", [name])?;
        ensure!(removed > 0, "There is no PC called {name}.");
        self.note("command line", &format!("removed the PC {name}"))
    }

    /// The token alone decides whose report this is. A PC cannot claim to be
    /// another one, because it never gets to say its name.
    pub fn receive(&self, token: &str, report: &Report) -> Result<bool> {
        let updated = self.db.execute(
            "UPDATE pcs SET last_seen = ?1, report = ?2 WHERE token = ?3",
            params![now(), serde_json::to_string(report)?, guard::fingerprint(token)],
        )?;
        Ok(updated == 1)
    }

    pub fn report_of(&self, name: &str) -> Result<Option<(Option<Moment>, Report)>> {
        let row: Option<(Option<Moment>, Option<String>)> = self
            .db
            .query_row("SELECT last_seen, report FROM pcs WHERE name = ?1", [name], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        row.map(|(seen, body)| {
            Ok((seen, body.map(|b| serde_json::from_str(&b)).transpose()?.unwrap_or_default()))
        })
        .transpose()
    }

    /// All PCs for the list, and the recently seen ones for comparing.
    pub fn everything(&self) -> Result<(Vec<Pc>, Vec<Machine>)> {
        let mut query = self.db.prepare("SELECT name, last_seen, report FROM pcs ORDER BY name")?;
        let rows = query.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<Moment>>(1)?, row.get::<_, Option<String>>(2)?))
        })?;
        let (mut pcs, mut machines) = (Vec::new(), Vec::new());
        for row in rows {
            let (name, last_seen, body) = row?;
            let report: Option<Report> = body.map(|b| serde_json::from_str(&b)).transpose()?;
            let problems = report.as_ref().map_or(0, |r| r.findings.len());
            if let (Some(report), Some(seen)) = (report, last_seen) {
                if now() - seen < FRESH {
                    machines.push(Machine {
                        name: name.clone(),
                        facts: report.facts,
                        findings: report.findings,
                    });
                }
            }
            pcs.push(Pc { name, last_seen, problems });
        }
        Ok((pcs, machines))
    }

    // ── Audit ──────────────────────────────────────────────────────────

    pub fn note(&self, who: &str, what: &str) -> Result<()> {
        self.db
            .execute("INSERT INTO audit (at, who, what) VALUES (?1, ?2, ?3)", params![now(), who, what])?;
        Ok(())
    }

    pub fn audit(&self, newest: u32) -> Result<Vec<(Moment, String, String)>> {
        let mut query = self.db.prepare("SELECT at, who, what FROM audit ORDER BY rowid DESC LIMIT ?1")?;
        let rows = query.query_map([newest], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

/// Names end up on screens and in addresses, so they stay simple.
pub(crate) fn check_name(name: &str) -> Result<()> {
    let length = name.chars().count();
    ensure!(
        (1..=40).contains(&length) && name.trim() == name,
        "A name needs 1 to 40 characters, without spaces at the ends."
    );
    ensure!(
        name.chars().all(|c| c.is_alphanumeric() || " -_.".contains(c)) && !name.starts_with('.'),
        "A name may contain letters, digits, spaces, and - _ ."
    );
    Ok(())
}
