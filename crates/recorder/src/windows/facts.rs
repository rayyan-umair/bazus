// ═══════════════════════════════════════════════════════════════════════
//  bazus · recorder / windows / facts
//  A picture of everything that could change and cause trouble.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! All of it comes from the registry. The same facts are available through
//! WMI, at a hundred times the cost, and one of those queries famously
//! *repairs* every installed app it lists. Reading must not do things.

use std::{collections::BTreeSet, mem::size_of, path::Path, ptr::null};

use bazus_model::{ChangeKind, Fact};
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, EnumServicesStatusExW, OpenSCManagerW, ENUM_SERVICE_STATUS_PROCESSW,
    SC_ENUM_PROCESS_INFO, SC_MANAGER_ENUMERATE_SERVICE, SERVICE_STATE_ALL, SERVICE_WIN32,
};
use winreg::{
    enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
    RegKey,
};

const CONTROL: &str = r"SYSTEM\CurrentControlSet\Control";
const CURRENT_VERSION: &str = r"Software\Microsoft\Windows\CurrentVersion";

pub fn collect() -> Vec<Fact> {
    let mut facts = Vec::new();
    drivers(&mut facts);
    windows_version(&mut facts);
    apps(&mut facts);
    services(&mut facts);
    startup(&mut facts);
    settings(&mut facts);
    // Two graphics cards of the same model are one fact. Sorting also makes
    // "nothing changed" a plain comparison.
    facts.sort();
    facts.dedup_by(|a, b| a.kind == b.kind && a.subject == b.subject);
    facts
}

fn machine() -> RegKey {
    RegKey::predef(HKEY_LOCAL_MACHINE)
}

fn user() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}

fn text(key: &RegKey, name: &str) -> Option<String> {
    key.get_value::<String, _>(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

fn children(key: &RegKey) -> impl Iterator<Item = (String, RegKey)> + '_ {
    key.enum_keys().flatten().filter_map(|name| key.open_subkey(&name).ok().map(|k| (name, k)))
}

fn fact(kind: ChangeKind, subject: impl Into<String>, value: impl Into<String>) -> Fact {
    Fact { kind, subject: subject.into(), value: value.into(), hints: Vec::new() }
}

// ── Drivers ────────────────────────────────────────────────────────────

fn drivers(facts: &mut Vec<Fact>) {
    // Each class of device (printers, displays, network cards) has a folder,
    // and each installed device a numbered folder in it.
    if let Ok(classes) = machine().open_subkey(format!(r"{CONTROL}\Class")) {
        for (_, class) in children(&classes) {
            let class_name = text(&class, "Class").unwrap_or_default();
            for (_, device) in children(&class) {
                let (Some(name), Some(version)) =
                    (text(&device, "DriverDesc"), text(&device, "DriverVersion"))
                else {
                    continue;
                };
                // Microsoft's own drivers change together with Windows, and
                // that is recorded as one change instead of two hundred.
                if text(&device, "ProviderName").is_some_and(|p| p == "Microsoft") {
                    continue;
                }
                facts.push(Fact {
                    hints: vec![class_name.clone()],
                    ..fact(ChangeKind::Driver, name, version)
                });
            }
        }
    }
    // Printer drivers also list their files, and crash reports name files.
    for generation in ["Version-3", "Version-4"] {
        let path = format!(r"{CONTROL}\Print\Environments\Windows x64\Drivers\{generation}");
        let Ok(printers) = machine().open_subkey(path) else { continue };
        for (name, driver) in children(&printers) {
            if text(&driver, "Manufacturer").is_some_and(|m| m == "Microsoft") {
                continue;
            }
            let version = text(&driver, "DriverVersion").unwrap_or_else(|| "installed".into());
            let files: Vec<String> = driver.get_value("Dependent Files").unwrap_or_default();
            let own = ["Driver", "Configuration File", "Data File"].iter().filter_map(|n| text(&driver, n));
            let hints = std::iter::once("Printer".to_string())
                .chain(own)
                .chain(files)
                .filter(|f| !f.is_empty())
                .take(20)
                .collect();
            facts.push(Fact { hints, ..fact(ChangeKind::Driver, name, version) });
        }
    }
}

// ── Windows and apps ───────────────────────────────────────────────────

fn windows_version(facts: &mut Vec<Fact>) {
    let Ok(key) = machine().open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion") else { return };
    if let Some(build) = text(&key, "CurrentBuild") {
        let revision: u32 = key.get_value("UBR").unwrap_or(0);
        facts.push(fact(ChangeKind::WindowsUpdate, "Windows", format!("{build}.{revision}")));
    }
}

/// Every installed app's own folder in the registry, with its display name.
fn installed_apps() -> Vec<(String, RegKey)> {
    let places = [
        (machine(), format!(r"{CURRENT_VERSION}\Uninstall")),
        (machine(), r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall".to_string()),
        (user(), format!(r"{CURRENT_VERSION}\Uninstall")),
    ];
    let mut found = Vec::new();
    for (root, path) in places {
        let Ok(list) = root.open_subkey(path) else { continue };
        for (_, app) in children(&list) {
            // Parts and patches of other products are marked like this.
            if app.get_value::<u32, _>("SystemComponent").is_ok_and(|v| v == 1) {
                continue;
            }
            if let Some(name) = text(&app, "DisplayName") {
                found.push((name, app));
            }
        }
    }
    found
}

/// The day each app was installed or last updated, as Windows wrote it down.
pub fn install_days() -> Vec<(String, String)> {
    installed_apps()
        .into_iter()
        .filter_map(|(name, app)| Some((without_version(&name), text(&app, "InstallDate")?)))
        .collect()
}

fn apps(facts: &mut Vec<Fact>) {
    for (name, app) in installed_apps() {
        let version = text(&app, "DisplayVersion").unwrap_or_else(|| "installed".into());
        let folder = text(&app, "InstallLocation").and_then(|p| {
            Path::new(p.trim_matches('"')).file_name().map(|n| n.to_string_lossy().into_owned())
        });
        facts.push(Fact {
            hints: folder.into_iter().collect(),
            ..fact(ChangeKind::App, without_version(&name), version)
        });
    }
}

/// "Archiver 24.08 (x64)" becomes "Archiver (x64)". Otherwise every update
/// would look like one app leaving and a stranger moving in.
fn without_version(name: &str) -> String {
    let is_version = |word: &str| {
        let word = word.trim_start_matches(['v', 'V']);
        word.contains('.') && word.chars().all(|c| c.is_ascii_digit() || c == '.')
    };
    let kept: Vec<&str> = name.split_whitespace().filter(|w| !is_version(w)).collect();
    if kept.is_empty() {
        name.to_string()
    } else {
        kept.join(" ")
    }
}

// ── Services ───────────────────────────────────────────────────────────

fn services(facts: &mut Vec<Fact>) {
    let Ok(root) = machine().open_subkey(r"SYSTEM\CurrentControlSet\Services") else { return };
    for (key_name, shown_name) in service_names() {
        let Ok(service) = root.open_subkey(&key_name) else { continue };
        let kind: u32 = service.get_value("Type").unwrap_or(0);
        // Per-user services get a new random name at every sign-in.
        if kind & 0xC0 != 0 {
            continue;
        }
        let path = text(&service, "ImagePath").unwrap_or_default();
        // Windows flips some services between automatic and manual by itself
        // all day. Only "disabled" is a decision somebody made.
        let disabled = service.get_value::<u32, _>("Start").is_ok_and(|s| s == 4);
        let value = format!("{}, {path}", if disabled { "Disabled" } else { "Enabled" });
        facts.push(Fact { hints: vec![key_name], ..fact(ChangeKind::Service, shown_name, value) });
    }
}

/// The registry often holds only a reference like `@spool.dll,-1`. The service
/// manager knows the real name, which is also the one used in the logs.
fn service_names() -> Vec<(String, String)> {
    let mut names = Vec::new();
    // SAFETY: the first call asks for the size. The second gets a buffer of
    // that size, aligned for the structure, and the names inside it are only
    // read while the buffer is alive. The manager is closed once.
    unsafe {
        let manager = OpenSCManagerW(null(), null(), SC_MANAGER_ENUMERATE_SERVICE);
        if manager.is_null() {
            return names;
        }
        let (mut needed, mut count) = (0, 0);
        let mut list: Vec<u64> = Vec::new();
        for _ in 0..4 {
            let mut resume = 0;
            let size = (list.len() * size_of::<u64>()) as u32;
            let done = EnumServicesStatusExW(
                manager,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                list.as_mut_ptr().cast(),
                size,
                &mut needed,
                &mut count,
                &mut resume,
                null(),
            );
            if done != 0 {
                let entries = list.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>();
                for entry in std::slice::from_raw_parts(entries, count as usize) {
                    names.push((read_wide(entry.lpServiceName), read_wide(entry.lpDisplayName)));
                }
                break;
            }
            list.resize(list.len() + needed as usize / size_of::<u64>() + 128, 0);
        }
        CloseServiceHandle(manager);
    }
    names
}

/// # Safety
/// `start` must point at UTF-16 text that ends with a zero, or be null.
unsafe fn read_wide(start: *const u16) -> String {
    if start.is_null() {
        return String::new();
    }
    let mut length = 0;
    while *start.add(length) != 0 {
        length += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(start, length))
}

// ── Startup ────────────────────────────────────────────────────────────

fn startup(facts: &mut Vec<Fact>) {
    for root in [machine(), user()] {
        // When somebody switches an item off in Settings, Windows leaves the
        // entry alone and notes it here. An odd first byte means "off".
        let switched_off: BTreeSet<String> = root
            .open_subkey(format!(r"{CURRENT_VERSION}\Explorer\StartupApproved\Run"))
            .map(|key| {
                key.enum_values()
                    .flatten()
                    .filter(|(_, v)| v.bytes.first().is_some_and(|b| b % 2 == 1))
                    .map(|(name, _)| name)
                    .collect()
            })
            .unwrap_or_default();
        let Ok(run) = root.open_subkey(format!(r"{CURRENT_VERSION}\Run")) else { continue };
        for (name, value) in run.enum_values().flatten() {
            if !name.is_empty() && !switched_off.contains(&name) {
                facts.push(fact(ChangeKind::Startup, name, value.to_string().trim_matches('"')));
            }
        }
    }
}

// ── Settings ───────────────────────────────────────────────────────────

/// Only settings that have broken somebody's afternoon before.
fn settings(facts: &mut Vec<Fact>) {
    let mut add = |name: &str, value: Option<String>| {
        if let Some(value) = value {
            facts.push(fact(ChangeKind::Setting, name, value));
        }
    };

    let power = machine().open_subkey(format!(r"{CONTROL}\Power\User\PowerSchemes")).ok();
    add(
        "Power plan",
        power.as_ref().and_then(|key| {
            let id = text(key, "ActivePowerScheme")?;
            Some(match id.to_lowercase().as_str() {
                "381b4222-f694-41f0-9685-ff5bb260df2e" => "Balanced".into(),
                "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c" => "High performance".into(),
                "a1841308-3541-4fab-bc81-f71556f20b4a" => "Power saver".into(),
                _ => id,
            })
        }),
    );

    let fast = machine().open_subkey(format!(r"{CONTROL}\Session Manager\Power")).ok();
    add(
        "Fast startup",
        fast.and_then(|key| key.get_value::<u32, _>("HiberbootEnabled").ok()).map(|v| {
            if v == 1 {
                "on".into()
            } else {
                "off".into()
            }
        }),
    );

    let paging = machine().open_subkey(format!(r"{CONTROL}\Session Manager\Memory Management")).ok();
    add(
        "Page file",
        paging.and_then(|key| key.get_value::<Vec<String>, _>("PagingFiles").ok()).map(|v| v.join("; ")),
    );

    let internet = user().open_subkey(format!(r"{CURRENT_VERSION}\Internet Settings")).ok();
    add(
        "Proxy",
        internet.map(|key| {
            let on = key.get_value::<u32, _>("ProxyEnable").is_ok_and(|v| v == 1);
            match text(&key, "ProxyServer") {
                Some(server) if on => server,
                _ => "off".into(),
            }
        }),
    );

    add("DNS servers", Some(dns_servers()));
    add("Hosts file", hosts_file());
}

fn dns_servers() -> String {
    let path = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces";
    let fixed: BTreeSet<String> = machine()
        .open_subkey(path)
        .map(|key| children(&key).filter_map(|(_, card)| text(&card, "NameServer")).collect())
        .unwrap_or_default();
    if fixed.is_empty() {
        "automatic".into()
    } else {
        fixed.into_iter().collect::<Vec<_>>().join("; ")
    }
}

/// How many names the hosts file redirects. The names themselves are nobody's
/// business, so they are not recorded.
fn hosts_file() -> Option<String> {
    let root = std::env::var_os("SystemRoot")?;
    let file = std::fs::read_to_string(Path::new(&root).join(r"System32\drivers\etc\hosts")).ok()?;
    let entries = file.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).count();
    Some(format!("{entries} entries"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_keeps_its_name() {
        assert_eq!(without_version("Archiver 24.08 (x64)"), "Archiver (x64)");
        assert_eq!(without_version("Python v3.12.1"), "Python");
        assert_eq!(without_version("Ledger 2026"), "Ledger 2026");
        assert_eq!(without_version("7.1"), "7.1");
    }

    #[test]
    fn looking_twice_sees_the_same_pc() {
        assert_eq!(collect(), collect());
    }
}
