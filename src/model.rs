//! Domain model for warranty results.

use chrono::{DateTime, Local, NaiveDate};

/// Days ahead that count as "Expiring Soon".
pub const EXPIRING_SOON_DAYS: i64 = 90;

/// Display format: YYYY/MM/DD.
pub const DATE_FMT: &str = "%Y/%m/%d";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarrantyStatus {
    Active,
    Expired,
    Unknown,
}

impl WarrantyStatus {
    pub fn label(self) -> &'static str {
        match self {
            WarrantyStatus::Active => "Active",
            WarrantyStatus::Expired => "Expired",
            WarrantyStatus::Unknown => "Unknown",
        }
    }
}

/// Mutually exclusive bucket used by the dashboard widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bucket {
    Active,
    ExpiringSoon,
    Expired,
    None,
}

/// One entitlement (service level) attached to an asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entitlement {
    pub code: String,
    pub description: String,
    /// INITIAL, EXTENDED, … as reported by Dell.
    pub kind: String,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    /// Original periods (type, start, end) when consecutive periods of the same
    /// service level were merged into this line; empty when not merged.
    pub periods: Vec<(String, Option<NaiveDate>, Option<NaiveDate>)>,
}

impl Entitlement {
    pub fn days_remaining(&self) -> Option<i64> {
        self.end_date.map(|end| (end - WarrantyRecord::today()).num_days())
    }

    pub fn status(&self) -> WarrantyStatus {
        status_for(self.days_remaining())
    }

    pub fn bucket(&self) -> Bucket {
        bucket_for(self.days_remaining())
    }
}

fn status_for(days: Option<i64>) -> WarrantyStatus {
    match days {
        Some(d) if d >= 0 => WarrantyStatus::Active,
        Some(_) => WarrantyStatus::Expired,
        None => WarrantyStatus::Unknown,
    }
}

fn bucket_for(days: Option<i64>) -> Bucket {
    match days {
        Some(d) if d < 0 => Bucket::Expired,
        Some(d) if d <= EXPIRING_SOON_DAYS => Bucket::ExpiringSoon,
        Some(_) => Bucket::Active,
        None => Bucket::None,
    }
}

#[derive(Debug, Clone)]
pub struct WarrantyRecord {
    pub id: u64,
    pub service_tag: String,
    pub model: String,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub service_level: String,
    /// Every entitlement term Dell returned (exact duplicates removed), in
    /// hierarchy order: shown when the row is expanded.
    pub entitlements: Vec<Entitlement>,
    /// Highest-ranked service level as one continuous term (main-row values).
    pub primary: Option<Entitlement>,
    pub ship_date: Option<NaiveDate>,
    pub country: String,
    /// Set when Dell reports the tag as invalid or the lookup failed.
    pub error: Option<String>,
    /// Pretty-printed JSON object Dell returned for this asset (if any).
    pub raw_json: Option<String>,
    pub queried_at: DateTime<Local>,
}

impl WarrantyRecord {
    pub fn today() -> NaiveDate {
        Local::now().date_naive()
    }

    /// Whole days from today until the end date (negative when expired).
    pub fn days_remaining(&self) -> Option<i64> {
        self.end_date.map(|end| (end - Self::today()).num_days())
    }

    pub fn status(&self) -> WarrantyStatus {
        status_for(self.days_remaining())
    }

    pub fn bucket(&self) -> Bucket {
        bucket_for(self.days_remaining())
    }

    pub fn fmt_date(d: Option<NaiveDate>) -> String {
        d.map(|d| d.format(DATE_FMT).to_string()).unwrap_or_else(|| "—".into())
    }

    pub fn start_str(&self) -> String {
        Self::fmt_date(self.start_date)
    }

    pub fn end_str(&self) -> String {
        Self::fmt_date(self.end_date)
    }
}

/// Parse Dell's ISO-8601 timestamps into a calendar date.
///
/// Dell stores coverage boundaries as midnight / 23:59:59 US Central time,
/// expressed in UTC: a start of `2026-12-02T06:00:00Z` is 2026/12/02 00:00 CST
/// and an end of `2029-12-03T05:59:59.000001Z` is 2029/12/02 23:59:59 CST.
/// Converting to America/Chicago (DST-aware) gives the dates Dell's own
/// support site shows; reading the UTC date would push end dates a day late.
pub fn parse_dell_date(s: &str) -> Option<NaiveDate> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Some(dt.with_timezone(&chrono_tz::America::Chicago).date_naive());
    }
    let date_part = s.get(..10)?;
    NaiveDate::parse_from_str(date_part, "%Y-%m-%d").ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    fn rec(end_offset: Option<i64>) -> WarrantyRecord {
        WarrantyRecord {
            id: 1,
            service_tag: "ABC1234".into(),
            model: "PowerEdge R760".into(),
            start_date: None,
            end_date: end_offset.map(|d| WarrantyRecord::today() + Duration::days(d)),
            service_level: String::new(),
            entitlements: Vec::new(),
            primary: None,
            ship_date: None,
            country: String::new(),
            error: None,
            raw_json: None,
            queried_at: Local::now(),
        }
    }

    #[test]
    fn buckets() {
        assert_eq!(rec(Some(-1)).bucket(), Bucket::Expired);
        assert_eq!(rec(Some(0)).bucket(), Bucket::ExpiringSoon);
        assert_eq!(rec(Some(90)).bucket(), Bucket::ExpiringSoon);
        assert_eq!(rec(Some(91)).bucket(), Bucket::Active);
        assert_eq!(rec(None).bucket(), Bucket::None);
        assert_eq!(rec(Some(30)).status(), WarrantyStatus::Active);
    }

    #[test]
    fn dates() {
        // CDT (summer, UTC-5) and CST (winter, UTC-6) boundaries.
        assert_eq!(parse_dell_date("2021-06-01T05:00:00Z"), NaiveDate::from_ymd_opt(2021, 6, 1));
        assert_eq!(parse_dell_date("2022-05-21T04:59:59.999Z"), NaiveDate::from_ymd_opt(2022, 5, 20));
        assert_eq!(parse_dell_date("2026-12-02T06:00:00Z"), NaiveDate::from_ymd_opt(2026, 12, 2));
        assert_eq!(parse_dell_date("2029-12-03T05:59:59.000001Z"), NaiveDate::from_ymd_opt(2029, 12, 2));
        assert_eq!(parse_dell_date("2027-03-14T00:00:00"), NaiveDate::from_ymd_opt(2027, 3, 14));
        assert_eq!(WarrantyRecord::fmt_date(NaiveDate::from_ymd_opt(2027, 3, 14)), "2027/03/14");
    }
}
