use time::{Date, OffsetDateTime, format_description::FormatItem, macros::format_description};

const DATE_FORMAT: &[FormatItem<'static>] = format_description!("[year]-[month]-[day]");
const HOUR_FORMAT: &[FormatItem<'static>] =
    format_description!("[year]-[month]-[day]T[hour]:00:00Z");

pub fn parse_date(value: &str) -> Option<Date> {
    Date::parse(value, DATE_FORMAT).ok()
}

pub fn format_date(value: Date) -> String {
    value
        .format(DATE_FORMAT)
        .expect("formatting a valid calendar date cannot fail")
}

pub fn format_hour(value: OffsetDateTime) -> String {
    value
        .format(HOUR_FORMAT)
        .expect("formatting a valid timestamp cannot fail")
}

pub fn format_rfc3339(value: OffsetDateTime) -> String {
    value
        .format(&time::format_description::well_known::Rfc3339)
        .expect("formatting a valid timestamp as RFC 3339 cannot fail")
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn dates_parse_and_format_as_iso_calendar_dates() {
        let date = parse_date("2026-12-02").unwrap();
        assert_eq!(format_date(date), "2026-12-02");
        assert!(parse_date("2026-02-30").is_none());
    }

    #[test]
    fn timestamps_keep_rfc3339_json_format() {
        let timestamp = OffsetDateTime::parse(
            "2026-12-02T03:04:05Z",
            &time::format_description::well_known::Rfc3339,
        )
        .unwrap();
        assert_eq!(format_rfc3339(timestamp), "2026-12-02T03:04:05Z");
    }
}
