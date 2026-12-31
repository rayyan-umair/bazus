// ═══════════════════════════════════════════════════════════════════════
//  bazus · model / record
//  The raw material: what the recorder is allowed to write down.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Moment;

/// Anything the recorder can store. The tag keeps the JSON self-describing,
/// so a case file opened years from now still says what each line is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Record {
    Event(Event),
    Change(Change),
    Sample(Sample),
    Reading(Reading),
}

impl Record {
    pub fn at(&self) -> Moment {
        match self {
            Record::Event(e) => e.at,
            Record::Change(c) => c.at,
            Record::Sample(s) => s.at,
            Record::Reading(r) => r.at,
        }
    }

    /// The name used for this kind in the database and in case files.
    pub fn kind(&self) -> &'static str {
        match self {
            Record::Event(_) => "event",
            Record::Change(_) => "change",
            Record::Sample(_) => "sample",
            Record::Reading(_) => "reading",
        }
    }
}

// ── Events ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Critical,
    Error,
    Warning,
    Info,
}

/// One entry from a Windows event log.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub at: Moment,
    /// The provider, without the `Microsoft-Windows-` prefix that says nothing.
    pub source: String,
    pub code: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub channel: String,
    pub level: Level,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub message: String,
    /// Event data. Older providers leave their values unnamed; those are
    /// stored under their position: `"0"`, `"1"`, and so on.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, String>,
}

impl Event {
    pub fn is(&self, source: &str, codes: &[u32]) -> bool {
        self.source.eq_ignore_ascii_case(source) && codes.contains(&self.code)
    }

    /// The first of these fields that exists and is not blank.
    ///
    /// The same event changed its field names between Windows versions, so a
    /// caller lists every spelling it knows, newest first.
    pub fn field(&self, names: &[&str]) -> Option<&str> {
        names
            .iter()
            .filter_map(|name| self.fields.get(*name))
            .map(|value| value.trim())
            .find(|value| !value.is_empty())
    }

    /// Who or what the event is about: an app, a service, a disk.
    pub fn subject(&self) -> Option<&str> {
        match (self.source.as_str(), self.code) {
            ("Application Error" | "Application Hang", _) => self.field(&["AppName", "0"]),
            ("Service Control Manager", _) => self.field(&["param1", "ServiceName", "0"]),
            ("TaskScheduler", _) => self.field(&["TaskName"]),
            ("WindowsUpdateClient", 20) => self.field(&["updateTitle", "1"]),
            ("WindowsUpdateClient", _) => self.field(&["updateTitle", "0"]),
            ("WLAN-AutoConfig", _) => self.field(&["SSID", "ProfileName"]),
            ("DNS Client Events", _) => self.field(&["QueryName"]),
            ("Ntfs", _) => self.field(&["DriveName", "VolumeName"]),
            _ => None,
        }
    }
}

// ── Changes ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Driver,
    WindowsUpdate,
    App,
    Service,
    Startup,
    Setting,
}

impl ChangeKind {
    pub fn word(self) -> &'static str {
        match self {
            ChangeKind::Driver => "driver",
            ChangeKind::WindowsUpdate => "Windows update",
            ChangeKind::App => "app",
            ChangeKind::Service => "service",
            ChangeKind::Startup => "startup item",
            ChangeKind::Setting => "setting",
        }
    }
}

/// Something on this PC is now different from how it was.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    /// When Bazus noticed.
    pub at: Moment,
    /// The last time Bazus looked and it had *not* changed yet. The change
    /// really happened somewhere between the two. If the PC was off, or Bazus
    /// was not running, that gap can be hours, and the engine must know it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_before: Option<Moment>,
    pub kind: ChangeKind,
    pub subject: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// Extra names the change is known by: a driver class, a file name.
    /// This is how a crash inside `hpzui.dll` finds its way back to a printer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hints: Vec<String>,
}

/// The current value of something Bazus tracks. A `Change` is the difference
/// between two of these; the Office server compares them across PCs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Fact {
    pub kind: ChangeKind,
    pub subject: String,
    pub value: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hints: Vec<String>,
}

// ── Samples ────────────────────────────────────────────────────────────

/// How busy the whole PC was at one instant, and who was responsible.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    pub at: Moment,
    /// Percent of all processors together, 0 to 100.
    pub cpu: f32,
    /// Percent of physical memory in use.
    pub memory: f32,
    /// Percent of the time the disks were busy.
    pub disk: f32,
    /// Only the processes that matter at this instant, not all of them.
    #[serde(default)]
    pub processes: Vec<ProcessLoad>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcessLoad {
    pub pid: u32,
    #[serde(default)]
    pub parent: u32,
    pub name: String,
    /// Percent of the whole machine, so every process adds up to `Sample::cpu`.
    pub cpu: f32,
    /// Memory in RAM that only this process uses: the number Task Manager shows.
    pub memory_mb: f32,
    /// Everything the process has asked for and not given back, in RAM or not.
    /// Windows can merge, compress or page out memory nobody touches, and then
    /// `memory_mb` stays small while a leak grows. Zero in older histories.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub committed_mb: f32,
    /// Reading and writing together, in megabytes per second. Windows counts
    /// every kind of file here, so this includes some traffic that the cache
    /// or the network handled.
    pub io_mb_s: f32,
    #[serde(default)]
    pub handles: u32,
}

impl ProcessLoad {
    /// What the process is holding on to, wherever Windows keeps it.
    pub fn held_mb(&self) -> f32 {
        self.memory_mb.max(self.committed_mb)
    }
}

fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

// ── Readings ───────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadingKind {
    /// Free space on a drive, in percent.
    DiskFree,
    /// 0 healthy, 1 warning, 2 unhealthy, as the drive itself reports it.
    DiskHealth,
    /// What a full charge holds today, as a percent of when it was new.
    BatteryHealth,
    /// Seconds from power-on to a usable desktop.
    StartupSeconds,
}

/// A health number that moves over days, not seconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    pub at: Moment,
    pub kind: ReadingKind,
    pub subject: String,
    pub value: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(source: &str, code: u32, fields: &[(&str, &str)]) -> Event {
        Event {
            at: 0,
            source: source.into(),
            code,
            channel: String::new(),
            level: Level::Error,
            message: String::new(),
            fields: fields.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        }
    }

    #[test]
    fn old_and_new_spellings_find_the_same_app() {
        let new = event("Application Error", 1000, &[("AppName", "ledger.exe")]);
        let old = event("Application Error", 1000, &[("0", "ledger.exe")]);
        assert_eq!(new.subject(), Some("ledger.exe"));
        assert_eq!(old.subject(), new.subject());
    }

    #[test]
    fn blank_fields_do_not_count() {
        let e = event("Application Error", 1000, &[("AppName", "  "), ("0", "a.exe")]);
        assert_eq!(e.subject(), Some("a.exe"));
    }

    #[test]
    fn records_say_what_they_are_in_json() {
        let record = Record::Reading(Reading {
            at: 5,
            kind: ReadingKind::DiskFree,
            subject: "C:".into(),
            value: 12.5,
        });
        let json = serde_json::to_string(&record).unwrap();
        assert!(json.contains(r#""type":"reading""#));
        assert_eq!(serde_json::from_str::<Record>(&json).unwrap(), record);
    }
}
