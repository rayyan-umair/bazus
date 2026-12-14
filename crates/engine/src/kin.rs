// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / kin
//  Are these two names talking about the same thing?
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! Windows never says "this service depends on that driver" in its logs. It
//! says `Print Spooler` crashed, and somewhere else that `Contoso Laser 400`
//! changed. A person links the two without thinking. This file is that link.

/// Words too common to prove anything. If "Microsoft Edge" and "Microsoft
/// Teams" counted as relatives, every update would be a suspect every time.
const EMPTY_WORDS: &[&str] = &[
    "microsoft",
    "windows",
    "service",
    "services",
    "driver",
    "drivers",
    "update",
    "updates",
    "software",
    "system",
    "system32",
    "program",
    "files",
    "device",
    "version",
    "manager",
    "host",
    "client",
    "server",
    "tool",
    "tools",
    "corporation",
    "inc",
    "ltd",
    "the",
    "for",
    "and",
    "exe",
    "dll",
    "sys",
    "app",
    "x64",
    "x86",
    "64-bit",
    "bit",
];

/// Different words for one part of the PC. Each row is one family.
const FAMILIES: &[&[&str]] = &[
    &["print", "printer", "printing", "spooler", "spoolsv"],
    &["display", "graphics", "video", "nvidia", "geforce", "radeon", "nvlddmkm", "amdkmdag", "igfx"],
    &["wifi", "wi-fi", "wireless", "wlan", "802"],
    &["net", "network", "ethernet", "nic"],
    &["dns", "proxy", "resolver", "hosts"],
    &["audio", "sound", "audiosrv", "realtek", "speaker"],
    &["bluetooth", "bthport"],
    &["backup", "backups"],
];

fn words(name: &str) -> Vec<String> {
    name.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '-')
        .filter(|w| w.len() >= 3 && !EMPTY_WORDS.contains(w))
        // Version numbers match each other by accident all the time.
        .filter(|w| *w == "802" || !w.chars().all(|c| c.is_ascii_digit()))
        .map(str::to_string)
        .collect()
}

fn same(a: &str, b: &str) -> bool {
    if a == b || FAMILIES.iter().any(|f| f.contains(&a) && f.contains(&b)) {
        return true;
    }
    // "nightfallbackup" and "nightfall". Five letters keeps "art" from
    // matching "start".
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    short.len() >= 5 && long.starts_with(short)
}

/// True when any meaningful word on one side has a relative on the other.
pub fn related<'x>(
    left: impl IntoIterator<Item = &'x str>,
    right: impl IntoIterator<Item = &'x str>,
) -> bool {
    let left: Vec<String> = left.into_iter().flat_map(words).collect();
    let right: Vec<String> = right.into_iter().flat_map(words).collect();
    left.iter().any(|a| right.iter().any(|b| same(a, b)))
}

#[cfg(test)]
mod tests {
    use super::related;

    fn kin(a: &str, b: &str) -> bool {
        related([a], [b])
    }

    #[test]
    fn links_a_person_would_make() {
        assert!(kin("Print Spooler", "Contoso Laser 400 printer driver"));
        assert!(kin("nvlddmkm", "NVIDIA GeForce RTX 4060"));
        assert!(kin("NightfallBackup.exe", "Nightfall Backup"));
        assert!(kin("ledger.exe", "Ledger 2026"));
    }

    #[test]
    fn links_a_person_would_not_make() {
        assert!(!kin("Microsoft Edge Update Service", "Microsoft Teams"));
        assert!(!kin("Print Spooler", "NVIDIA GeForce RTX 4060"));
        assert!(!kin("start.exe", "art.exe"));
        assert!(!kin("Tool 2026", "Reader 2026"));
    }
}
