// ═══════════════════════════════════════════════════════════════════════
//  bazus · recorder / log_xml
//  Windows hands over log entries as XML. This reads them.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! It lives outside the `windows` folder because reading text needs no
//! Windows, and that way it is tested on every machine that builds Bazus.

#![cfg_attr(not(windows), allow(dead_code))]

use std::collections::BTreeMap;

use bazus_model::{Event, Level, Moment, DAY, HOUR, MINUTE, SECOND};
use roxmltree::{Document, Node};

pub struct Entry {
    pub record: u64,
    pub event: Event,
}

/// Returns `None` for anything malformed. One bad entry must not stop a log.
pub fn parse(xml: &str) -> Option<Entry> {
    let document = Document::parse(xml).ok()?;
    let root = document.root_element();
    let system = child(root, "System")?;
    let text = |name| child(system, name).and_then(|n| n.text()).map(str::trim);

    let provider = child(system, "Provider")?;
    let source = provider.attribute("Name").or_else(|| provider.attribute("EventSourceName"))?;
    let level = match text("Level")? {
        "1" => Level::Critical,
        "2" => Level::Error,
        "3" => Level::Warning,
        _ => Level::Info,
    };
    Some(Entry {
        record: text("EventRecordID")?.parse().ok()?,
        event: Event {
            at: timestamp(child(system, "TimeCreated")?.attribute("SystemTime")?)?,
            source: short(source),
            code: text("EventID")?.parse().ok()?,
            channel: text("Channel").unwrap_or_default().into(),
            level,
            message: String::new(),
            fields: fields(root),
        },
    })
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|n| n.tag_name().name() == name)
}

fn short(provider: &str) -> String {
    match provider.strip_prefix("Microsoft-Windows-").unwrap_or(provider) {
        // Event Viewer shows this one under another name, and that is the
        // name people search for.
        "DNS-Client" => "DNS Client Events".into(),
        name => name.into(),
    }
}

/// Collects the values from `EventData`, or from `UserData`, where providers
/// wrap them in an element of their own invention.
fn fields(root: Node) -> BTreeMap<String, String> {
    /// Some entries attach whole memory dumps as text. Nobody reads those.
    const LONGEST: usize = 400;
    let mut fields = BTreeMap::new();
    let mut add = |name: String, node: Node| {
        let value: String = node.text().unwrap_or_default().trim().chars().take(LONGEST).collect();
        fields.insert(name, value);
    };
    if let Some(data) = child(root, "EventData") {
        let values = data.children().filter(|n| n.tag_name().name() == "Data");
        for (place, node) in values.enumerate() {
            add(node.attribute("Name").map_or_else(|| place.to_string(), str::to_string), node);
        }
    } else if let Some(data) = child(root, "UserData").and_then(|u| u.first_element_child()) {
        for node in data.children().filter(Node::is_element) {
            add(node.tag_name().name().to_string(), node);
        }
    }
    fields
}

/// Reads `2026-03-02T14:06:00.1234567Z`.
///
/// Counting days from a calendar date takes one well-known formula, which is
/// less to carry around than a date library.
fn timestamp(text: &str) -> Option<Moment> {
    let (date, time) = text.trim_end_matches('Z').split_once('T')?;
    let mut date = date.splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (year, month, day) = (date.next()??, date.next()??, date.next()??);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let mut time = time.splitn(3, ':');
    let (hour, minute) = (time.next()?.parse::<i64>().ok()?, time.next()?.parse::<i64>().ok()?);
    let seconds: f64 = time.next()?.parse().ok()?;

    // Start the year in March, so the leap day falls at its very end.
    let shifted = year - i64::from(month <= 2);
    let era = shifted.div_euclid(400);
    let year_of_era = shifted.rem_euclid(400);
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    Some(days * DAY + hour * HOUR + minute * MINUTE + (seconds * SECOND as f64) as Moment)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERVICE_CRASH: &str = r#"
        <Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'>
          <System>
            <Provider Name='Service Control Manager' Guid='{555908d1}' EventSourceName='Service Control Manager'/>
            <EventID Qualifiers='49152'>7034</EventID><Level>2</Level>
            <TimeCreated SystemTime='2026-03-02T14:06:00.5004567Z'/>
            <EventRecordID>88123</EventRecordID><Channel>System</Channel>
          </System>
          <EventData><Data Name='param1'>Print Spooler</Data><Data Name='param2'>1</Data></EventData>
        </Event>"#;

    #[test]
    fn a_service_crash() {
        let entry = parse(SERVICE_CRASH).unwrap();
        assert_eq!(entry.record, 88_123);
        assert_eq!(entry.event.code, 7034);
        assert_eq!(entry.event.level, Level::Error);
        assert_eq!(entry.event.subject(), Some("Print Spooler"));
        assert_eq!(entry.event.at, 1_772_460_360_500);
    }

    #[test]
    fn unnamed_values_are_numbered() {
        let xml = SERVICE_CRASH.replace("Name='param1'", "").replace("Name='param2'", "");
        let event = parse(&xml).unwrap().event;
        assert_eq!(event.field(&["0"]), Some("Print Spooler"));
        assert_eq!(event.field(&["1"]), Some("1"));
    }

    #[test]
    fn the_prefix_nobody_needs_is_gone() {
        let xml =
            SERVICE_CRASH.replace("Name='Service Control Manager'", "Name='Microsoft-Windows-Kernel-Power'");
        assert_eq!(parse(&xml).unwrap().event.source, "Kernel-Power");
        let xml =
            SERVICE_CRASH.replace("Name='Service Control Manager'", "Name='Microsoft-Windows-DNS-Client'");
        assert_eq!(parse(&xml).unwrap().event.source, "DNS Client Events");
    }

    #[test]
    fn dates_survive_leap_years() {
        assert_eq!(timestamp("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(timestamp("2024-02-29T12:00:00.000Z"), Some(1_709_208_000_000));
        assert_eq!(timestamp("2000-03-01T00:00:00Z"), Some(951_868_800_000));
        assert_eq!(timestamp("2026-13-01T00:00:00Z"), None);
    }

    #[test]
    fn nonsense_is_skipped() {
        assert!(parse("<Event>").is_none());
        assert!(parse("<Event><System/></Event>").is_none());
    }
}
