//! The logs export (DEC-066): the account's whole year of stored requests as
//! NDJSON, one JSON object per line. Pure: the read Worker lists R2 under the
//! account's folder and feeds each object's text through `line`.

use crate::audit;
use serde_json::Value;

/// Objects fetched from R2 per listing page. Each one is read and sent before
/// the next, so memory stays at one object plus one page of keys.
pub const PAGE: u32 = 100;

/// `Content-Type` of the export.
pub const CONTENT_TYPE: &str = "application/x-ndjson";

/// The file name the browser saves it as, by the day it was made.
pub fn file_name(day: &str) -> String {
    format!("fnchain-logs-{day}.ndjson")
}

/// One line of the export from a stored object: the object without the account
/// id (the caller already is that account), on a single line, ending in `\n`.
/// `None` for text that is not a JSON object, so one damaged object cannot
/// break the file.
pub fn line(stored: &str) -> Option<Vec<u8>> {
    let v: Value = serde_json::from_str(stored).ok()?;
    if !v.is_object() {
        return None;
    }
    let mut out = serde_json::to_vec(&audit::public(v)).ok()?;
    out.push(b'\n');
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_compact_json_ending_in_a_newline_without_the_account() {
        let stored = "{\n  \"request_id\": \"req_a\",\n  \"account_id\": \"acc_1\",\n  \"request\": {\"body\": {\"text\": \"a\\nb\"}}\n}";
        let l = line(stored).unwrap_or_default();
        let text = String::from_utf8(l).unwrap_or_default();
        assert!(text.ends_with('\n'));
        assert_eq!(
            text.matches('\n').count(),
            1,
            "newlines in a body stay escaped"
        );
        let v: Value = serde_json::from_str(text.trim_end()).unwrap_or_default();
        assert_eq!(v["request_id"], "req_a");
        assert_eq!(v["request"]["body"]["text"], "a\nb");
        assert!(v.get("account_id").is_none());
    }

    #[test]
    fn a_file_is_one_object_per_line() {
        let a = line(r#"{"request_id":"req_a"}"#).unwrap_or_default();
        let b = line(r#"{"request_id":"req_b"}"#).unwrap_or_default();
        let file = [a, b].concat();
        let rows: Vec<Value> = String::from_utf8(file)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1]["request_id"], "req_b");
    }

    #[test]
    fn damaged_or_non_object_text_is_skipped() {
        for bad in ["", "not json", "[1]", "\"x\"", "null"] {
            assert_eq!(line(bad), None, "{bad}");
        }
    }

    #[test]
    fn file_name_has_the_day() {
        assert_eq!(file_name("2026-12-06"), "fnchain-logs-2026-12-06.ndjson");
        assert_eq!(CONTENT_TYPE, "application/x-ndjson");
    }
}
