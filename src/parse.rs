//! Service tag parsing.
//!
//! Accepts free text, pasted lists, TXT and CSV/TSV content. Any mix of commas,
//! semicolons, pipes, tabs, spaces and line breaks is treated as a delimiter.
//! Tokens are trimmed of quotes, upper-cased, validated and de-duplicated while
//! preserving the order the user supplied them in.

use std::collections::HashSet;

/// Dell service tags are 7 alphanumeric characters (legacy assets used 5).
const MIN_LEN: usize = 5;
const MAX_LEN: usize = 7;

/// Column headers commonly found in exported asset lists. These pass the
/// alphanumeric length check, so they are filtered explicitly.
const HEADER_WORDS: &[&str] = &[
    "SERVICE", "SERVICETAG", "SERVICE_TAG", "TAG", "TAGS", "SERIAL", "SERIALS", "ASSET", "ASSETS",
    "DEVICE", "DEVICES", "HOST", "NAME", "MODEL", "SYSTEM", "SERVER", "SERVERS", "ST",
];

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ParseResult {
    /// Valid, unique, upper-cased tags in input order.
    pub tags: Vec<String>,
    /// Tokens that were not valid service tags (shown to the user).
    pub rejected: Vec<String>,
    /// Number of duplicate tags removed.
    pub duplicates: usize,
}

fn is_delimiter(c: char) -> bool {
    matches!(c, ',' | ';' | '|' | '\t' | '\r' | '\n' | ' ' | '\u{feff}') || c.is_whitespace()
}

pub fn is_valid_tag(tag: &str) -> bool {
    (MIN_LEN..=MAX_LEN).contains(&tag.len()) && tag.chars().all(|c| c.is_ascii_alphanumeric())
}

pub fn parse_tags(input: &str) -> ParseResult {
    let mut out = ParseResult::default();
    let mut seen = HashSet::new();

    for raw in input.split(is_delimiter) {
        let token = raw.trim_matches(|c: char| c == '"' || c == '\'' || c == '`').trim();
        if token.is_empty() {
            continue;
        }
        let upper = token.to_ascii_uppercase();
        if HEADER_WORDS.contains(&upper.as_str()) {
            continue;
        }
        if !is_valid_tag(&upper) {
            if out.rejected.len() < 500 {
                // Cap the length shown so a malicious file can't bloat the UI.
                out.rejected.push(token.chars().take(32).collect());
            }
            continue;
        }
        if seen.insert(upper.clone()) {
            out.tags.push(upper);
        } else {
            out.duplicates += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_delimiters() {
        let r = parse_tags("abc1234, DEF5678;GHI9012\tJKL3456\nMNO7890 | PQR1234");
        assert_eq!(r.tags, vec!["ABC1234", "DEF5678", "GHI9012", "JKL3456", "MNO7890", "PQR1234"]);
        assert!(r.rejected.is_empty());
    }

    #[test]
    fn csv_with_header_and_quotes() {
        let r = parse_tags("\u{feff}\"Service Tag\",\"Hostname\"\r\n\"ABC1234\",\"esx-01.corp.local\"\r\n");
        assert_eq!(r.tags, vec!["ABC1234"]);
        assert_eq!(r.rejected, vec!["Hostname", "esx-01.corp.local"]);
    }

    #[test]
    fn dedupes_case_insensitively() {
        let r = parse_tags("abc1234,ABC1234, Abc1234");
        assert_eq!(r.tags, vec!["ABC1234"]);
        assert_eq!(r.duplicates, 2);
    }

    #[test]
    fn rejects_bad_tokens() {
        let r = parse_tags("AB1, TOOLONG123, AB-1234, 12345");
        assert_eq!(r.tags, vec!["12345"]);
        assert_eq!(r.rejected.len(), 3);
    }
}
