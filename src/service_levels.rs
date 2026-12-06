//! Reference table and hierarchy of Dell `serviceLevelCode` values.
//!
//! Dell's API normally returns a `serviceLevelDescription` with each code; this
//! table is the fallback when it is missing, supplies category / rank shown in
//! tooltips, and defines which service level is the asset's *primary* one.

pub struct ServiceLevel {
    pub code: &'static str,
    pub description: &'static str,
    pub category: &'static str,
    /// Rank within its category as supplied by Don (1 = best); None = N/A.
    pub rank: Option<u8>,
    /// Overall precedence used to pick the primary level (lower = higher level of
    /// warranty). Support tiers outrank response SLAs, which outrank limited,
    /// diagnostic, supplemental and unverified entitlements. Codes with the same
    /// precedence (e.g. PQ / P+ / PY, all rank 1 ProSupport Plus) tie and are
    /// separated by the latest end date.
    pub precedence: u16,
}

const fn sl(code: &'static str, description: &'static str, category: &'static str, rank: Option<u8>, precedence: u16) -> ServiceLevel {
    ServiceLevel { code, description, category, rank, precedence }
}

pub const SERVICE_LEVELS: &[ServiceLevel] = &[
    sl("PQ", "4 Hour ProSupport Plus Mission Critical", "Support Tier", Some(1), 10),
    sl("P+", "ProSupport Plus Onsite with Technical Support", "Support Tier", Some(1), 10),
    sl("PY", "ProSupport Plus for PCs and Tablets", "Client Support Tier", Some(1), 10),
    sl("PROSUPIT", "ProSupport Technical Support 7x24", "Support Tier", Some(2), 20),
    sl("SV", "Silver Premium Support", "Legacy Support Tier", None, 30),
    sl("S9", "4 Hour 7x24 Onsite Support", "Response SLA", Some(1), 40),
    sl("ND", "Next Business Day Onsite Service", "Response SLA", Some(2), 50),
    sl("NBD", "Next Business Day Onsite Support", "Response SLA", Some(2), 50),
    sl("CB", "Collect and Return", "Response SLA", Some(3), 60),
    sl("POW", "Parts Only Warranty", "Limited Hardware Support", None, 70),
    sl("PHONESUPP", "Limited Technical Phone Support", "Limited Technical Support", None, 80),
    sl("ON", "Onsite Diagnosis Service", "Diagnostic Service", None, 90),
    sl("KK", "Keep Your Hard Drive Service", "Supplemental Service", None, 100),
    sl("CC", "Accidental Damage Protection", "Supplemental Service", None, 100),
    sl("ZL", "Storage Center Core Base", "Storage Entitlement", None, 110),
    sl("PJ", "ProDeploy Basic Client", "Deployment Service", None, 120),
    sl("PR", "Unknown", "Unverified", None, 200),
    sl("KD", "Unknown", "Unverified", None, 200),
    sl("D", "Unknown", "Unverified", None, 200),
    sl("DL", "Unknown", "Unverified", None, 200),
    sl("N/A", "No Valid Warranties Found", "Placeholder", None, 999),
];

/// Precedence for codes missing from the table (ranked just above "Unverified").
pub const UNLISTED_PRECEDENCE: u16 = 190;

pub fn lookup(code: &str) -> Option<&'static ServiceLevel> {
    let code = code.trim();
    SERVICE_LEVELS.iter().find(|s| s.code.eq_ignore_ascii_case(code))
}

pub fn precedence(code: &str) -> u16 {
    lookup(code).map(|s| s.precedence).unwrap_or(UNLISTED_PRECEDENCE)
}

/// Best description for an entitlement: Dell's own text first, then the table.
pub fn describe(code: &str, api_description: &str) -> String {
    let api = api_description.trim();
    if !api.is_empty() {
        return api.to_string();
    }
    match lookup(code) {
        Some(s) if s.description != "Unknown" => s.description.to_string(),
        _ if code.trim().is_empty() => "Unknown service level".to_string(),
        _ => format!("Unknown ({})", code.trim()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lookups() {
        assert_eq!(lookup("p+").unwrap().description, "ProSupport Plus Onsite with Technical Support");
        assert_eq!(describe("KK", ""), "Keep Your Hard Drive Service");
        assert_eq!(describe("KK", "Keep Your Hard Drive"), "Keep Your Hard Drive");
        assert_eq!(describe("ZZ", ""), "Unknown (ZZ)");
        assert_eq!(describe("PR", ""), "Unknown (PR)");
    }

    #[test]
    fn hierarchy() {
        assert!(precedence("P+") < precedence("PROSUPIT"));
        assert!(precedence("PROSUPIT") < precedence("S9"));
        assert!(precedence("S9") < precedence("ND"));
        assert!(precedence("ND") < precedence("ON"));
        assert!(precedence("ON") < precedence("ZZ"));
        assert!(precedence("ZZ") < precedence("PR"));
        assert_eq!(precedence("PQ"), precedence("P+"));
    }
}
