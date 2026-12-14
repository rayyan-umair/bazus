// ═══════════════════════════════════════════════════════════════════════
//  bazus · model / span
//  Time, kept deliberately boring.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

/// Milliseconds since 1970, UTC.
///
/// A plain integer sorts, subtracts and survives JSON, SQLite and TypeScript
/// without any conversion. Local time is a display concern, so only the
/// interface ever turns a `Moment` into "14:32".
pub type Moment = i64;

pub const SECOND: Moment = 1_000;
pub const MINUTE: Moment = 60 * SECOND;
pub const HOUR: Moment = 60 * MINUTE;
pub const DAY: Moment = 24 * HOUR;

/// Says how long a stretch of time is the way a person would.
pub fn gap(length: Moment) -> String {
    let length = length.max(0);
    let (amount, unit) = match length {
        l if l < MINUTE => (l / SECOND, "second"),
        l if l < 2 * HOUR => (l / MINUTE, "minute"),
        l if l < 2 * DAY => (l / HOUR, "hour"),
        l => (l / DAY, "day"),
    };
    format!("{amount} {unit}{}", if amount == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaps_read_like_speech() {
        assert_eq!(gap(14 * MINUTE), "14 minutes");
        assert_eq!(gap(MINUTE), "1 minute");
        assert_eq!(gap(90 * MINUTE), "90 minutes");
        assert_eq!(gap(26 * HOUR), "26 hours");
        assert_eq!(gap(9 * DAY), "9 days");
        assert_eq!(gap(-5), "0 seconds");
    }
}
