//! The `dateTime` attribute type ([RFC 7643 §2.3.5]).
//!
//! [RFC 7643 §2.3.5]: https://www.rfc-editor.org/rfc/rfc7643#section-2.3.5

use jiff::Timestamp;

/// Returns the instant of an `xsd:dateTime` text, such as
/// `2011-05-13T04:42:34Z`, or `None` when the text is not one.
pub(crate) fn parse_date_time(text: &str) -> Option<Timestamp> {
    // RFC 7643 §2.3.5: "A date time format has no case sensitivity".
    let text = text.to_ascii_uppercase();
    if !has_xsd_shape(&text) {
        return None;
    }
    // RFC 7643 §2.3.5 asks for an xsd:dateTime, whose second is below 60 and
    // whose offset is at most 14 hours. The parser reads a second of 60 as 59.
    let second = text.split_once('T').and_then(|(_, time)| time.get(6..8));
    if second == Some("60") {
        return None;
    }
    // Not in RFC 7643: a text without an offset is read in UTC, so that the
    // result does not depend on the time zone of the server (conformance:
    // date-time-without-offset-in-utc).
    let with_offset = match text.strip_suffix('Z') {
        Some(local) => format!("{local}+00:00"),
        None if has_offset(&text) => text,
        None => format!("{text}+00:00"),
    };
    let time = jiff::fmt::strtime::parse("%Y-%m-%dT%H:%M:%S%.f%:z", with_offset).ok()?;
    if time.offset()?.seconds().abs() > 14 * 3600 {
        return None;
    }
    time.to_timestamp().ok()
}

// Returns whether a text has the shape of an `xsd:dateTime`:
// `-?YYYY-MM-DDThh:mm:ss(.s*)?(Z|(+|-)hh:mm)?`, where the year has four
// digits or more. The values of the fields are not checked.
fn has_xsd_shape(text: &str) -> bool {
    let shape: String = text
        .chars()
        .map(|c| if c.is_ascii_digit() { '9' } else { c })
        .collect();
    let shape = shape.strip_prefix('-').unwrap_or(&shape);
    let year = shape.chars().take_while(|&c| c == '9').count();
    let Some(rest) = shape
        .get(year..)
        .filter(|_| year >= 4)
        .and_then(|rest| rest.strip_prefix("-99-99T99:99:99"))
    else {
        return false;
    };
    // The parser refuses a dot without digits.
    let zone = rest
        .strip_prefix('.')
        .map_or(rest, |fraction| fraction.trim_start_matches('9'));
    matches!(zone, "" | "Z" | "+99:99" | "-99:99")
}

// Returns whether the time of an `xsd:dateTime` text ends with an offset,
// such as `+02:00`.
fn has_offset(text: &str) -> bool {
    text.split_once('T')
        .is_some_and(|(_, time)| time.contains(['+', '-']))
}

#[cfg(test)]
mod tests;
