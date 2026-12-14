// ═══════════════════════════════════════════════════════════════════════
//  bazus · view / phrasebook
//  Windows to English.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! Every sentence here was written by hand. A language model could phrase any
//! event on demand, but it would also phrase the ones it has never seen, just
//! as fluently and just as sure. An honest "Windows did not explain this one"
//! is worth more than that.

use bazus_engine::plain;
use bazus_model::{Event, Level};

pub struct Words {
    pub title: String,
    pub means: String,
}

pub fn explain(event: &Event) -> Words {
    let who = event.subject().map(plain);
    let name = |otherwise: &str| who.unwrap_or(otherwise).to_string();
    let task = || name("A scheduled job").rsplit('\\').next().unwrap_or_default().to_string();

    let (title, means): (String, String) = match (event.source.as_str(), event.code) {
        ("Application Error", 1000) => (
            format!("{} crashed", name("An app")),
            "The app hit an error it could not handle, and Windows closed it.".into(),
        ),
        ("Application Hang", 1002) => (
            format!("{} stopped responding", name("An app")),
            "The app was open but did not react any more, so it was closed.".into(),
        ),
        ("Service Control Manager", 7031 | 7034) => (
            format!("{} crashed", name("A service")),
            "A background part of Windows or of an app stopped unexpectedly. What depends on it does not work until it starts again.".into(),
        ),
        ("Service Control Manager", 7000 | 7009) => (
            format!("{} could not start", name("A service")),
            "Windows tried to start this background service and it did not come up.".into(),
        ),
        ("Service Control Manager", 7001) => (
            format!("{} is waiting for something else", name("A service")),
            "It needs another service that is not running.".into(),
        ),
        ("Service Control Manager", 7040) => (
            format!("{} now starts differently", name("A service")),
            "Somebody, or an installer, changed when this service starts.".into(),
        ),
        ("Service Control Manager", 7045) => (
            format!("{} was installed", name("A service")),
            "A new background service was added to this PC.".into(),
        ),
        ("Kernel-Power", 41) => (
            "The PC restarted without shutting down".into(),
            "Windows started and noticed that it had never been shut down. That happens after a power cut, a freeze or a blue screen.".into(),
        ),
        ("Kernel-Power", 42) => ("The PC went to sleep".into(), "It was put to sleep, or did so by itself.".into()),
        ("Kernel-Power", 107) => ("The PC woke up".into(), "It came back from sleep.".into()),
        ("Kernel-Power", 109) | ("Kernel-General", 13) | ("EventLog", 6006) => {
            ("Windows shut down".into(), "A normal shutdown or restart.".into())
        }
        ("Kernel-General", 12) | ("EventLog", 6005) => ("Windows started".into(), "A normal start.".into()),
        ("EventLog", 6008) => (
            "The last shutdown was unexpected".into(),
            "Windows found that it had stopped without closing properly.".into(),
        ),
        ("User32", 1074) => (
            "Somebody restarted or shut down the PC".into(),
            "A person or a program asked for it, so it was planned.".into(),
        ),
        ("WER-SystemErrorReporting", 1001) => (
            "Windows stopped with a blue screen".into(),
            "Windows found an error it could not continue from, and stopped to protect your files.".into(),
        ),
        ("Kernel-Processor-Power", 37) => (
            "The processor was slowed down".into(),
            "The firmware limited its speed, usually because of heat or the power supply.".into(),
        ),
        ("Display", 4101) => (
            "The graphics driver stopped and recovered".into(),
            "The screen may have gone black for a second.".into(),
        ),
        ("disk", 7) => ("A disk has a bad block".into(), "A spot on the drive could not be read.".into()),
        ("disk", 52) => ("A disk predicts its own failure".into(), "The drive's self-check says it may fail soon.".into()),
        ("disk", 51 | 153) => (
            "A disk had to try again".into(),
            "Reading or writing did not work the first time. Once is nothing, often is a sign.".into(),
        ),
        ("Ntfs", 55 | 98) if event.level <= Level::Error => (
            format!("Windows found damage on {}", name("a drive")),
            "The records of where files are stored do not add up.".into(),
        ),
        ("Resource-Exhaustion-Detector", 2004) => (
            "Memory was running out".into(),
            "Windows had almost no memory left to give to apps.".into(),
        ),
        ("WindowsUpdateClient", 19) => (format!("Installed: {}", name("an update")), "The update was installed successfully.".into()),
        ("WindowsUpdateClient", 20) => (format!("Failed: {}", name("an update")), "The update could not be installed. Windows will try again.".into()),
        ("WindowsUpdateClient", 43 | 44) => (format!("Preparing: {}", name("an update")), "Windows started downloading or installing it.".into()),
        ("MsiInstaller", 1033 | 11707) => ("An app was installed".into(), "An installer finished.".into()),
        ("MsiInstaller", 1034 | 11724) => ("An app was removed".into(), "An uninstaller finished.".into()),
        ("PrintService", 316) => ("A printer driver was added or updated".into(), "The software that talks to a printer was replaced.".into()),
        ("TaskScheduler", 100) => (format!("{} started", task()), "A scheduled job began.".into()),
        ("TaskScheduler", 102) => (format!("{} finished", task()), "A scheduled job ended.".into()),
        ("TaskScheduler", 201) => match event.field(&["ResultCode"]) {
            None | Some("0" | "0x0") => (format!("{} finished", task()), "A scheduled job ended, and reported success.".into()),
            Some(code) => (
                format!("{} ended with result {code}", task()),
                "The job ran, but the program it started reported something other than success.".into(),
            ),
        },
        ("WLAN-AutoConfig", 8001) => (format!("Connected to {}", name("Wi-Fi")), "The wireless connection is up.".into()),
        ("WLAN-AutoConfig", 8003) => (format!("Disconnected from {}", name("Wi-Fi")), "The wireless connection ended.".into()),
        ("DNS Client Events", 1014) => (
            format!("{} could not be found", name("An address")),
            "None of the configured servers answered when this PC asked for the address.".into(),
        ),
        ("Windows Defender", 1000) => ("A virus scan started".into(), "Microsoft Defender began checking files.".into()),
        ("Windows Defender", 1001) => ("A virus scan finished".into(), "Microsoft Defender finished checking files.".into()),
        ("Windows Defender", 1116) => (
            "Defender found something".into(),
            "Microsoft Defender detected unwanted software. Open Windows Security to see what it did about it.".into(),
        ),
        ("Windows Defender", 2000) => ("Virus definitions were updated".into(), "Microsoft Defender learned about new threats.".into()),
        (source, code) => {
            let first = event.message.split_once(". ").map_or(event.message.as_str(), |(first, _)| first);
            let title = if first.is_empty() || first.len() > 110 {
                format!("{source} reported event {code}")
            } else {
                first.trim_end_matches('.').to_string()
            };
            (title, "Bazus has no plain explanation for this one. The original text is under Original.".into())
        }
    };
    Words { title, means }
}

/// What well-known processes are for. Anything else is described by what the
/// file says about itself.
pub fn process(name: &str) -> Option<&'static str> {
    Some(match name.to_lowercase().as_str() {
        "system" => "The core of Windows",
        "registry" => "Windows' settings, held in memory",
        "memory compression" => "Squeezes memory that is not in use",
        "smss.exe" | "csrss.exe" | "wininit.exe" | "winlogon.exe" => "Starts Windows and your session",
        "services.exe" => "Starts and watches all services",
        "svchost.exe" => "Holds Windows services. Several at once is normal",
        "lsass.exe" => "Checks passwords when you sign in",
        "dwm.exe" => "Draws your windows on the screen",
        "explorer.exe" => "Desktop, taskbar and folders",
        "searchindexer.exe" | "searchhost.exe" => "Makes searching fast by reading files ahead of time",
        "runtimebroker.exe" => "Checks what store apps are allowed to do",
        "shellexperiencehost.exe" | "startmenuexperiencehost.exe" => "Start menu and notifications",
        "sihost.exe" | "taskhostw.exe" | "ctfmon.exe" => "Small helpers for your session",
        "fontdrvhost.exe" => "Draws fonts safely",
        "audiodg.exe" => "Plays sound",
        "spoolsv.exe" => "Print Spooler, sends documents to printers",
        "msmpeng.exe" => "Microsoft Defender, the built-in antivirus",
        "nissrv.exe" => "Microsoft Defender, checks network traffic",
        "tiworker.exe" | "trustedinstaller.exe" => "Installs Windows updates",
        "wudfhost.exe" => "Runs some device drivers",
        "conhost.exe" | "windowsterminal.exe" => "A terminal window",
        "cmd.exe" | "powershell.exe" | "pwsh.exe" => "Runs commands and scripts",
        "msedge.exe" => "Microsoft Edge, a web browser",
        "msedgewebview2.exe" => "Shows web content inside other apps",
        "chrome.exe" => "Google Chrome, a web browser",
        "firefox.exe" => "Mozilla Firefox, a web browser",
        "onedrive.exe" => "Keeps files in sync with OneDrive",
        "outlook.exe" | "olk.exe" => "Outlook, email and calendar",
        "ms-teams.exe" | "teams.exe" => "Microsoft Teams",
        "winword.exe" => "Microsoft Word",
        "excel.exe" => "Microsoft Excel",
        "bazus.exe" | "bazus-desktop.exe" => "This app",
        _ => return None,
    })
}

/// Ending these would take Windows, or the session, down with them.
pub fn is_essential(name: &str) -> bool {
    matches!(
        name.to_lowercase().as_str(),
        "system"
            | "registry"
            | "memory compression"
            | "smss.exe"
            | "csrss.exe"
            | "wininit.exe"
            | "winlogon.exe"
            | "services.exe"
            | "svchost.exe"
            | "lsass.exe"
            | "dwm.exe"
            | "fontdrvhost.exe"
            | "msmpeng.exe"
            | "bazus.exe"
            | "bazus-desktop.exe"
    )
}
