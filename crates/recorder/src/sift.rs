// ═══════════════════════════════════════════════════════════════════════
//  bazus · recorder / sift
//  Windows writes thousands of log entries a day. Most are small talk.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{Event, Level};

/// Entries that are not errors but that a rule, or the Events screen, needs
/// to tell the story. Everything else below "error" is never stored, which
/// is better for the disk and for the privacy of whoever uses the PC.
const USEFUL: &[(&str, &[u32])] = &[
    ("Kernel-General", &[12, 13]),
    ("Kernel-Power", &[41, 42, 107, 109]),
    ("Kernel-Processor-Power", &[37]),
    ("EventLog", &[6005, 6006, 6008]),
    ("User32", &[1074]),
    ("Service Control Manager", &[7040, 7045]),
    ("WindowsUpdateClient", &[19, 20, 43, 44]),
    ("MsiInstaller", &[1033, 1034, 11707, 11724]),
    ("TaskScheduler", &[100, 102, 201]),
    ("WLAN-AutoConfig", &[8001, 8003]),
    ("DNS Client Events", &[1014]),
    ("Windows Defender", &[1000, 1001, 1116, 2000]),
    ("PrintService", &[316]),
    ("Display", &[4101]),
    ("disk", &[7, 51, 52, 153]),
    ("Resource-Exhaustion-Detector", &[2004]),
    ("WER-SystemErrorReporting", &[1001]),
];

/// Entries that claim to be errors on every healthy PC.
const CRIES_WOLF: &[(&str, &[u32])] = &[
    // "The server did not register with DCOM": harmless, and constant.
    ("DistributedCOM", &[10010, 10016]),
    ("Security-SPP", &[8198, 16385]),
    ("Perflib", &[1008, 1023]),
];

fn listed(list: &[(&str, &[u32])], event: &Event) -> bool {
    list.iter().any(|(source, codes)| event.is(source, codes))
}

pub fn worth_keeping(event: &Event) -> bool {
    // Windows' own jobs run every few minutes. Only other people's jobs say
    // anything about this PC.
    if event.source == "TaskScheduler" && event.subject().is_some_and(|t| t.starts_with("\\Microsoft\\")) {
        return false;
    }
    listed(USEFUL, event) || (event.level <= Level::Error && !listed(CRIES_WOLF, event))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(source: &str, code: u32, level: Level) -> Event {
        Event {
            at: 0,
            source: source.into(),
            code,
            channel: String::new(),
            level,
            message: String::new(),
            fields: Default::default(),
        }
    }

    #[test]
    fn errors_stay_chatter_goes() {
        assert!(worth_keeping(&event("Some App", 9, Level::Error)));
        assert!(worth_keeping(&event("TaskScheduler", 201, Level::Info)));
        assert!(!worth_keeping(&event("Some App", 9, Level::Info)));
        assert!(!worth_keeping(&event("DistributedCOM", 10016, Level::Error)));
    }

    #[test]
    fn windows_own_jobs_are_ignored() {
        let mut job = event("TaskScheduler", 201, Level::Info);
        job.fields.insert("TaskName".into(), "\\Microsoft\\Windows\\Defrag".into());
        assert!(!worth_keeping(&job));
    }
}
