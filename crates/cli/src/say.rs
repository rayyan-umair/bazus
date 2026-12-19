// ═══════════════════════════════════════════════════════════════════════
//  bazus · cli / say
//  Findings as text, for people who live in a terminal.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::io::{IsTerminal, Write};

use bazus_engine::differences::Difference;
use bazus_model::{Confidence, Finding, Moment, Role};
use jiff::{tz::TimeZone, Timestamp};

pub fn time(at: Moment) -> String {
    Timestamp::from_millisecond(at)
        .map_or("?".into(), |t| t.to_zoned_datetime(TimeZone::system()).strftime("%d %b %H:%M").to_string())
}

/// Log text and case files come from elsewhere. Control characters in them
/// could move the cursor and rewrite what a person sees.
pub fn safe(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// Printing normally panics when the reader has gone away, and `| more` goes
/// away all the time.
fn print(text: &str) {
    let _ = std::io::stdout().write_all(text.as_bytes());
}

pub fn findings(findings: &[Finding]) {
    let colour = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
    if findings.is_empty() {
        return print("Nothing went wrong that Bazus can see.\n");
    }
    print(&findings.iter().map(|f| describe(f, colour)).collect::<Vec<_>>().join("\n"));
}

pub fn differences(found: &[Difference]) {
    if found.is_empty() {
        return print("The two PCs have the same drivers, apps, services and settings.\n");
    }
    let mut text = format!("{} differences, the most telling first.\n\n", found.len());
    for d in found {
        let value = |v: &Option<String>| v.as_deref().map_or("not there".to_string(), safe);
        text += &format!(
            "{} ({})\n  here:  {}\n  there: {}\n",
            safe(&d.subject),
            d.kind.word(),
            value(&d.here),
            value(&d.there)
        );
        if let Some(headline) = &d.suspected_of {
            text += &format!("  already suspected of: {}\n", safe(headline));
        }
    }
    print(&text);
}

fn describe(finding: &Finding, colour: bool) -> String {
    let paint = |code: &str, text: &str| match colour {
        true => format!("\x1b[{code}m{text}\x1b[0m"),
        false => text.to_string(),
    };
    let sure = match finding.confidence {
        Confidence::Likely => paint("33", "Likely cause"),
        Confidence::Possible => paint("33", "Possible cause"),
        Confidence::Unknown => paint("36", "Not enough evidence"),
    };
    let mut text = format!("{}\n", paint("1", &safe(&finding.headline)));
    text += &format!("  {sure}: {}\n  {}\n", safe(&finding.cause), safe(&finding.why));
    for piece in &finding.evidence {
        let mark = if piece.role == Role::Cause { paint("33", "●") } else { "·".into() };
        text += &format!("    {mark} {}  {}  ({})\n", time(piece.at), safe(&piece.what), safe(&piece.source));
    }
    text + &format!("  Try: {}\n", safe(&finding.next_step))
}

#[cfg(test)]
mod tests {
    #[test]
    fn log_text_cannot_drive_the_terminal() {
        assert!(!super::safe("ok\x1b[2J\r\ngone").chars().any(char::is_control));
    }
}

#[cfg(test)]
mod time_tests {
    #[test]
    fn a_moment_reads_as_day_month_and_time() {
        let text = super::time(1_765_000_000_000);
        let parts: Vec<&str> = text.split(' ').collect();
        assert_eq!(parts.len(), 3, "{text}");
        assert_eq!(parts[0].len(), 2, "{text}");
        assert_eq!(parts[2].len(), 5, "{text}");
        assert_eq!(super::time(i64::MAX), "?");
    }
}
