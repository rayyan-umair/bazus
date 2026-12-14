// ═══════════════════════════════════════════════════════════════════════
//  bazus · casefile
//  "It did the thing again." Here, look for yourself.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! A `.bazuscase` file is an ordinary zip with three entries:
//!
//! ```text
//!   case.json       who made it, when, and the fingerprints of the other two
//!   records.jsonl   one record per line, names already hidden
//!   facts.jsonl     drivers, apps, services and settings, to compare PCs
//! ```
//!
//! Findings are not stored. Whoever opens the file runs the engine again, so
//! they see what *their* version of Bazus makes of the evidence instead of
//! having to believe what somebody else's version said.

mod redact;

use std::{
    fs::File,
    io::{BufRead, BufReader, Read, Write},
    path::Path,
};

use anyhow::{bail, ensure, Context, Result};
use bazus_model::{Fact, Moment, Record};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

pub use redact::{Redactor, Secrets};

const FORMAT: u32 = 1;

/// A case arrives by email from somebody else, so nothing in it is trusted. A
/// zip of a few kilobytes can unpack to terabytes. This one may not.
const MOST_BYTES: u64 = 300 * 1024 * 1024;
const MOST_RECORDS: usize = 1_000_000;
const LONGEST_LINE: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    pub made_at: Moment,
    pub made_by: String,
    pub pc: String,
    /// What the person wrote when they clicked "Something's wrong".
    #[serde(default)]
    pub note: String,
    pub records: usize,
    /// SHA-256 of each file. They catch damage on the way. They do not
    /// prove who wrote the file: anyone who edits one can edit the other.
    pub fingerprint: String,
    pub facts_fingerprint: String,
}

pub struct Case {
    pub manifest: Manifest,
    pub records: Vec<Record>,
    pub facts: Vec<Fact>,
}

/// What goes into a case. A struct, because five arguments in a row is how
/// the note ends up where the records should be.
pub struct Contents<'a> {
    pub records: &'a [Record],
    pub facts: &'a [Fact],
    pub note: &'a str,
    pub now: Moment,
}

/// Writes a case. Everything passes through the redactor, note included.
pub fn write(path: &Path, contents: &Contents, secrets: &Secrets) -> Result<Manifest> {
    let mut redactor = Redactor::new(secrets);
    let mut records = Vec::new();
    for record in contents.records {
        // Redacting the structure, not the JSON text, keeps the result valid
        // and reaches every string in it, including ones added in the future.
        let mut value = serde_json::to_value(record)?;
        redactor.clean(&mut value);
        add_line(&mut records, &value)?;
    }
    let mut facts = Vec::new();
    for fact in share_facts(contents.facts, secrets) {
        add_line(&mut facts, &fact)?;
    }
    let manifest = Manifest {
        format: FORMAT,
        made_at: contents.now,
        made_by: format!("Bazus {}", env!("CARGO_PKG_VERSION")),
        pc: "This PC".into(),
        note: redactor.text(contents.note),
        records: contents.records.len(),
        fingerprint: fingerprint(&records),
        facts_fingerprint: fingerprint(&facts),
    };

    let file = File::create(path).with_context(|| format!("cannot write {}", path.display()))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let description = serde_json::to_vec_pretty(&manifest)?;
    for (name, bytes) in [("case.json", &description), ("records.jsonl", &records), ("facts.jsonl", &facts)] {
        zip.start_file(name, options)?;
        zip.write_all(bytes)?;
    }
    zip.finish()?.sync_all()?;
    Ok(manifest)
}

fn add_line(lines: &mut Vec<u8>, value: &impl Serialize) -> Result<()> {
    serde_json::to_writer(&mut *lines, value)?;
    lines.push(b'\n');
    Ok(())
}

/// Facts with the names hidden, ready to be compared with another PC's.
///
/// Stand-ins are numbered per PC, so `address-1` here and `address-1` there
/// would look equal when they are not. Inside facts they lose their number,
/// and the one setting where the address *is* the point keeps it.
pub fn share_facts(facts: &[Fact], secrets: &Secrets) -> Vec<Fact> {
    let mut redactor = Redactor::new(secrets);
    facts
        .iter()
        .map(|fact| Fact {
            kind: fact.kind,
            subject: redactor.without_numbers(&fact.subject),
            value: match fact.subject.as_str() {
                "DNS servers" => fact.value.clone(),
                _ => redactor.without_numbers(&fact.value),
            },
            hints: fact.hints.iter().map(|hint| redactor.without_numbers(hint)).collect(),
        })
        .collect()
}

pub fn read(path: &Path) -> Result<Case> {
    let file = File::open(path).with_context(|| format!("cannot open {}", path.display()))?;
    let mut zip = ZipArchive::new(file).context("this is not a Bazus case file")?;

    let mut text = String::new();
    zip.by_name("case.json")
        .context("this is not a Bazus case file")?
        .take(LONGEST_LINE)
        .read_to_string(&mut text)?;
    let manifest: Manifest = serde_json::from_str(&text).context("the case file is damaged")?;
    ensure!(
        manifest.format <= FORMAT,
        "this case was made by a newer version of Bazus. Update Bazus to open it."
    );
    let records: Vec<Record> = read_lines(zip.by_name("records.jsonl")?, &manifest.fingerprint)?;
    let facts = read_lines(zip.by_name("facts.jsonl")?, &manifest.facts_fingerprint)?;
    ensure!(records.len() == manifest.records, "the case file is damaged");
    Ok(Case { manifest, records, facts })
}

/// The size written in a zip is a claim, so the bytes are counted while they
/// arrive, and reading stops at the limit.
fn read_lines<T: DeserializeOwned>(source: impl Read, expected: &str) -> Result<Vec<T>> {
    let mut reader = BufReader::new(source.take(MOST_BYTES + 1));
    let (mut items, mut total, mut hasher) = (Vec::new(), 0u64, Sha256::new());
    let mut line = Vec::new();
    loop {
        line.clear();
        let length = reader.by_ref().take(LONGEST_LINE).read_until(b'\n', &mut line)? as u64;
        if length == 0 {
            break;
        }
        total += length;
        if total > MOST_BYTES || items.len() >= MOST_RECORDS {
            bail!("this case is too large to open safely");
        }
        ensure!(line.ends_with(b"\n"), "the case file is damaged");
        hasher.update(&line);
        items.push(serde_json::from_slice(&line).context("the case file is damaged")?);
    }
    ensure!(hex(&hasher.finalize()) == expected, "the case file was damaged or changed after it was made");
    Ok(items)
}

fn fingerprint(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bazus_model::{Event, Level};

    fn crash(message: &str) -> Record {
        Record::Event(Event {
            at: 7,
            source: "Application Error".into(),
            code: 1000,
            channel: "Application".into(),
            level: Level::Error,
            message: message.into(),
            fields: Default::default(),
        })
    }

    fn secrets() -> Secrets {
        Secrets { user: "leila".into(), computer: "LEILA-LAPTOP".into() }
    }

    #[test]
    fn there_and_back_without_the_names() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.bazuscase");
        let records = [crash(r"C:\Users\leila\ledger.exe failed on LEILA-LAPTOP")];
        let contents = Contents { records: &records, facts: &[], note: "leila cannot print", now: 99 };
        write(&path, &contents, &secrets()).unwrap();

        let raw = std::fs::read(&path).unwrap();
        assert!(!String::from_utf8_lossy(&raw).to_lowercase().contains("leila"));
        let case = read(&path).unwrap();
        assert!(!case.manifest.note.contains("leila"));
        let Record::Event(event) = &case.records[0] else { panic!() };
        assert!(event.message.contains("ledger.exe failed on"), "{}", event.message);
    }

    #[test]
    fn a_changed_case_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let (good, bad) = (folder.path().join("good"), folder.path().join("bad"));
        let contents = Contents { records: &[crash("one")], facts: &[], note: "", now: 1 };
        let manifest = write(&good, &contents, &secrets()).unwrap();
        let mut zip = ZipWriter::new(File::create(&bad).unwrap());
        zip.start_file("case.json", SimpleFileOptions::default()).unwrap();
        zip.write_all(&serde_json::to_vec(&manifest).unwrap()).unwrap();
        zip.start_file("records.jsonl", SimpleFileOptions::default()).unwrap();
        zip.write_all(&serde_json::to_vec(&crash("two")).unwrap()).unwrap();
        zip.write_all(b"\n").unwrap();
        zip.finish().unwrap();
        assert!(read(&bad).is_err());
    }

    #[test]
    fn a_zip_bomb_fizzles() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("bomb");
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        let manifest = Manifest {
            format: 1,
            made_at: 0,
            made_by: String::new(),
            pc: String::new(),
            note: String::new(),
            records: 1,
            fingerprint: String::new(),
            facts_fingerprint: String::new(),
        };
        zip.start_file("case.json", SimpleFileOptions::default()).unwrap();
        zip.write_all(&serde_json::to_vec(&manifest).unwrap()).unwrap();
        zip.start_file("records.jsonl", SimpleFileOptions::default()).unwrap();
        // One endless line. It must be given up on, not collected.
        let zeros = vec![b' '; 1024 * 1024];
        (0..64).for_each(|_| zip.write_all(&zeros).unwrap());
        zip.finish().unwrap();
        assert!(read(&path).is_err());
    }

    #[test]
    fn facts_travel_without_names_but_stay_comparable() {
        let fact = |subject: &str, value: &str| Fact {
            kind: bazus_model::ChangeKind::Setting,
            subject: subject.into(),
            value: value.into(),
            hints: vec![],
        };
        let mine = [fact("Sync", r"C:\Users\leila\sync.exe"), fact("DNS servers", "192.0.2.1")];
        let other = Secrets { user: "omar".into(), computer: "OTHER".into() };
        let theirs = [fact("Sync", r"C:\Users\omar\sync.exe"), fact("DNS servers", "192.0.2.53")];
        let (mine, theirs) = (share_facts(&mine, &secrets()), share_facts(&theirs, &other));
        assert!(!mine[0].value.contains("leila"));
        assert_eq!(mine[0], theirs[0]);
        assert_ne!(mine[1], theirs[1]);
    }

    #[test]
    fn a_holiday_photo_is_not_a_case() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("photo.jpg");
        std::fs::write(&path, b"not a zip").unwrap();
        assert!(read(&path).err().unwrap().to_string().contains("not a Bazus case file"));
    }
}
