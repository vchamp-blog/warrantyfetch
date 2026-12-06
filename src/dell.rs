//! Dell Premier/TechDirect warranty API client (OAuth2 client-credentials).
//!
//! Security notes:
//! * HTTPS only, TLS 1.2+ via rustls, certificates validated against the OS trust
//!   store (works with corporate TLS-inspection CAs that IT has deployed).
//! * Client secret and bearer token are held in `SecretString` and are never logged.
//! * Tokens live in memory only and are refreshed shortly before expiry.

use std::time::{Duration, Instant};

use chrono::Local;
use log::{debug, info, warn};
use reqwest::blocking::Client;
use reqwest::header::{ACCEPT, RETRY_AFTER};
use reqwest::StatusCode;
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;

use crate::model::{parse_dell_date, WarrantyRecord};

const TOKEN_URL: &str = "https://apigtwb2c.us.dell.com/auth/oauth/v2/token";
const WARRANTY_URL: &str = "https://apigtwb2c.us.dell.com/PROD/sbil/eapi/v5/asset-entitlements";
/// Dell accepts up to 100 service tags per request.
pub const BATCH_SIZE: usize = 100;
const MAX_RETRIES: u32 = 3;
const MAX_BODY_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum DellError {
    #[error("Client ID and Client Secret are not configured. Open Settings to add them.")]
    MissingCredentials,
    #[error("Authentication failed ({0}). Check your Client ID and Client Secret.")]
    Auth(StatusCode),
    #[error("Dell API returned HTTP {status}: {message}")]
    Http { status: StatusCode, message: String },
    #[error("Network error: {0}")]
    Network(String),
    #[error("Unexpected response from Dell: {0}")]
    Decode(String),
}

impl From<reqwest::Error> for DellError {
    fn from(e: reqwest::Error) -> Self {
        // Include the underlying cause chain (DNS, TLS, proxy...) so users can act on it.
        // The URL is stripped; ours never carry secrets anyway.
        let e = e.without_url();
        let mut msg = e.to_string();
        let mut src = std::error::Error::source(&e);
        while let Some(s) = src {
            msg.push_str(": ");
            msg.push_str(&s.to_string());
            src = s.source();
        }
        DellError::Network(msg)
    }
}

#[derive(Clone)]
pub struct Credentials {
    pub client_id: String,
    pub client_secret: SecretString,
}

impl Credentials {
    pub fn is_complete(&self) -> bool {
        !self.client_id.trim().is_empty() && !self.client_secret.expose_secret().trim().is_empty()
    }
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default = "default_expiry")]
    expires_in: u64,
}
fn default_expiry() -> u64 {
    3600
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AssetEntitlement {
    #[serde(default)]
    service_tag: Option<String>,
    #[serde(default)]
    product_line_description: Option<String>,
    #[serde(default)]
    system_description: Option<String>,
    #[serde(default)]
    ship_date: Option<String>,
    #[serde(default)]
    country_code: Option<String>,
    #[serde(default)]
    invalid: bool,
    #[serde(default)]
    entitlements: Vec<Entitlement>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entitlement {
    #[serde(default)]
    service_level_code: Option<String>,
    #[serde(default)]
    entitlement_type: Option<String>,
    #[serde(default)]
    start_date: Option<String>,
    #[serde(default)]
    end_date: Option<String>,
    #[serde(default)]
    service_level_description: Option<String>,
}

struct CachedToken {
    token: SecretString,
    expires_at: Instant,
}

pub struct DellClient {
    http: Client,
    creds: Credentials,
    token: Option<CachedToken>,
}

impl DellClient {
    pub fn new(creds: Credentials) -> Result<Self, DellError> {
        if !creds.is_complete() {
            return Err(DellError::MissingCredentials);
        }
        let http = Client::builder()
            .https_only(true)
            .tls_version_min(reqwest::tls::Version::TLS_1_2)
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(60))
            .user_agent(concat!("WarrantyFetch/", env!("CARGO_PKG_VERSION")))
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Ok(Self { http, creds, token: None })
    }

    fn token(&mut self) -> Result<SecretString, DellError> {
        if let Some(t) = &self.token {
            if Instant::now() < t.expires_at {
                return Ok(t.token.clone());
            }
        }
        info!("Requesting OAuth token from Dell");
        debug!(
            "POST {TOKEN_URL} | headers: Accept: application/json, Content-Type: application/x-www-form-urlencoded | form: client_id={}, client_secret={}, grant_type=client_credentials",
            mask_id(self.creds.client_id.trim()),
            REDACTED
        );
        let started = Instant::now();
        let form = [
            ("client_id", self.creds.client_id.trim()),
            ("client_secret", self.creds.client_secret.expose_secret().trim()),
            ("grant_type", "client_credentials"),
        ];
        let resp = self.http.post(TOKEN_URL).header(ACCEPT, "application/json").form(&form).send()?;
        let status = resp.status();
        log_response_head("token", status, resp.headers(), started);
        let bytes = resp.bytes()?;
        debug!("Token response body ({} bytes): {}", bytes.len(), redact_body(&bytes));
        if !status.is_success() {
            warn!("Token request failed: HTTP {status}");
            return Err(DellError::Auth(status));
        }
        let body: TokenResponse = serde_json::from_slice(&bytes).map_err(|e| DellError::Decode(e.to_string()))?;
        // Refresh 2 minutes early to avoid using a token that expires mid-flight.
        let ttl = body.expires_in.saturating_sub(120).max(30);
        let token = SecretString::from(body.access_token);
        self.token = Some(CachedToken { token: token.clone(), expires_at: Instant::now() + Duration::from_secs(ttl) });
        info!("OAuth token acquired (valid ~{}s)", body.expires_in);
        Ok(token)
    }

    /// Validate credentials by requesting a token.
    pub fn test_connection(&mut self) -> Result<(), DellError> {
        self.token = None;
        self.token().map(|_| ())
    }

    /// Query warranty data for any number of tags (batched by 100).
    /// Records come back with `id == 0`; the UI assigns ids.
    pub fn lookup(&mut self, tags: &[String]) -> Result<Vec<WarrantyRecord>, DellError> {
        let mut out = Vec::with_capacity(tags.len());
        for chunk in tags.chunks(BATCH_SIZE) {
            let assets = self.fetch_chunk(chunk)?;
            let mut found = std::collections::HashSet::new();
            for a in assets {
                let rec = value_to_record(a);
                found.insert(rec.service_tag.clone());
                out.push(rec);
            }
            // Dell silently omits some unknown tags; surface them explicitly.
            for t in chunk.iter().filter(|t| !found.contains(*t)) {
                out.push(error_record(t, "No record returned by Dell", 0));
            }
        }
        Ok(out)
    }

    fn fetch_chunk(&mut self, chunk: &[String]) -> Result<Vec<serde_json::Value>, DellError> {
        let joined = chunk.join(",");
        let mut attempt = 0;
        let mut reauthed = false;
        loop {
            attempt += 1;
            let token = self.token()?;
            debug!(
                "GET {WARRANTY_URL}?servicetags={joined} | {} tag(s), attempt {attempt} | headers: Accept: application/json, Authorization: Bearer {REDACTED}",
                chunk.len()
            );
            let started = Instant::now();
            let resp = self
                .http
                .get(WARRANTY_URL)
                .query(&[("servicetags", joined.as_str())])
                .header(ACCEPT, "application/json")
                .bearer_auth(token.expose_secret())
                .send();

            let resp = match resp {
                Ok(r) => r,
                Err(e) if attempt < MAX_RETRIES && (e.is_timeout() || e.is_connect()) => {
                    warn!("Transient network error, retrying: {}", e.without_url());
                    std::thread::sleep(backoff(attempt));
                    continue;
                }
                Err(e) => return Err(e.into()),
            };

            let status = resp.status();
            log_response_head("asset-entitlements", status, resp.headers(), started);
            if status == StatusCode::UNAUTHORIZED && !reauthed {
                warn!("Token rejected (401); refreshing once");
                self.token = None;
                reauthed = true;
                continue;
            }
            if (status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error()) && attempt < MAX_RETRIES {
                let wait = resp
                    .headers()
                    .get(RETRY_AFTER)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<u64>().ok())
                    .map(|s| Duration::from_secs(s.min(30)))
                    .unwrap_or_else(|| backoff(attempt));
                warn!("HTTP {status}; retrying in {}s", wait.as_secs());
                std::thread::sleep(wait);
                continue;
            }
            if !status.is_success() {
                let text = resp.text().unwrap_or_default();
                debug!("Error body: {}", redact_body(text.as_bytes()));
                let message: String = text.chars().take(300).collect();
                return Err(DellError::Http { status, message });
            }
            let bytes = resp.bytes()?;
            if bytes.len() > MAX_BODY_BYTES {
                return Err(DellError::Decode("response too large".into()));
            }
            debug!("Response body ({} bytes): {}", bytes.len(), redact_body(&bytes));
            return serde_json::from_slice(&bytes).map_err(|e| DellError::Decode(e.to_string()));
        }
    }
}

// ------------------------------------------------------------ redaction

const REDACTED: &str = "[REDACTED]";
const SENSITIVE_KEYS: &[&str] = &["token", "secret", "password", "authorization", "cookie", "apikey", "api_key"];
const SENSITIVE_HEADERS: &[&str] = &["authorization", "set-cookie", "cookie", "proxy-authorization"];
const MAX_LOGGED_BODY: usize = 1024 * 1024;

/// Show enough of the client ID to identify which key is in use, never the whole value.
fn mask_id(id: &str) -> String {
    let n = id.chars().count();
    if n <= 8 {
        return "*".repeat(n);
    }
    let head: String = id.chars().take(4).collect();
    let tail: String = id.chars().skip(n - 2).collect();
    format!("{head}{}{tail}", "*".repeat(n - 6))
}

/// JSON keys whose values are redacted: access_token, refresh_token, client_secret, …
/// (`token_type`, `expires_in` and similar metadata stay visible).
fn is_sensitive_key(k: &str) -> bool {
    let k = k.to_ascii_lowercase();
    k.ends_with("token") || SENSITIVE_KEYS.iter().any(|s| *s != "token" && k.contains(s))
}

/// Conservative check for free text: anything mentioning a credential word.
fn text_may_hold_secret(t: &str) -> bool {
    let t = t.to_ascii_lowercase();
    SENSITIVE_KEYS.iter().any(|s| t.contains(s))
}

fn redact_value(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Object(map) => {
            for (k, val) in map.iter_mut() {
                if is_sensitive_key(k) {
                    *val = serde_json::Value::String(REDACTED.into());
                } else {
                    redact_value(val);
                }
            }
        }
        serde_json::Value::Array(a) => a.iter_mut().for_each(redact_value),
        _ => {}
    }
}

/// Body as loggable text with sensitive JSON fields replaced. Non-JSON bodies are
/// logged only if they contain nothing that looks like a credential.
pub(crate) fn redact_body(bytes: &[u8]) -> String {
    match serde_json::from_slice::<serde_json::Value>(bytes) {
        Ok(mut v) => {
            redact_value(&mut v);
            let s = v.to_string();
            if s.len() > MAX_LOGGED_BODY {
                let mut end = MAX_LOGGED_BODY;
                while !s.is_char_boundary(end) {
                    end -= 1;
                }
                format!("{}… [truncated, {} bytes total]", &s[..end], s.len())
            } else {
                s
            }
        }
        Err(_) => {
            let text = String::from_utf8_lossy(bytes);
            if text_may_hold_secret(&text) {
                format!("[non-JSON body withheld: {} bytes, may contain credentials]", bytes.len())
            } else {
                text.chars().take(4096).collect()
            }
        }
    }
}

fn log_response_head(what: &str, status: StatusCode, headers: &reqwest::header::HeaderMap, started: Instant) {
    if !log::log_enabled!(log::Level::Debug) {
        return;
    }
    let hdrs: Vec<String> = headers
        .iter()
        .map(|(k, v)| {
            let val = if SENSITIVE_HEADERS.contains(&k.as_str()) { REDACTED.to_string() } else { v.to_str().unwrap_or("<binary>").to_string() };
            format!("{k}: {val}")
        })
        .collect();
    debug!("{what} response: HTTP {status} in {} ms | headers: {}", started.elapsed().as_millis(), hdrs.join(", "));
}

fn backoff(attempt: u32) -> Duration {
    Duration::from_millis(500 * 2u64.pow(attempt))
}

fn error_record(tag: &str, msg: &str, id: u64) -> WarrantyRecord {
    WarrantyRecord {
        id,
        service_tag: tag.to_string(),
        model: String::new(),
        start_date: None,
        end_date: None,
        service_level: String::new(),
        entitlements: Vec::new(),
        primary: None,
        ship_date: None,
        country: String::new(),
        error: Some(msg.to_string()),
        raw_json: None,
        queried_at: Local::now(),
    }
}

fn value_to_record(v: serde_json::Value) -> WarrantyRecord {
    let raw = serde_json::to_string_pretty(&v).ok();
    let mut rec = match serde_json::from_value::<AssetEntitlement>(v) {
        Ok(a) => to_record(a, 0),
        Err(e) => {
            warn!("Could not interpret an asset record: {e}");
            error_record("UNKNOWN", "Unrecognised record format", 0)
        }
    };
    rec.raw_json = raw;
    rec
}

fn to_record(a: AssetEntitlement, id: u64) -> WarrantyRecord {
    let tag = a.service_tag.unwrap_or_default().trim().to_ascii_uppercase();
    if a.invalid {
        return error_record(&tag, "Invalid service tag", id);
    }
    let entitlements = collect_entitlements(&a.entitlements);
    let primary = primary_term(&entitlements);
    let (start, end, level) = match &primary {
        Some(p) => (p.start_date, p.end_date, p.description.clone()),
        None => (None, None, String::new()),
    };
    let model = a
        .product_line_description
        .filter(|s| !s.trim().is_empty())
        .or(a.system_description)
        .unwrap_or_default()
        .trim()
        .to_string();
    WarrantyRecord {
        id,
        service_tag: tag,
        model,
        start_date: start,
        end_date: end,
        service_level: level.trim().to_string(),
        entitlements,
        primary,
        ship_date: a.ship_date.as_deref().and_then(parse_dell_date),
        country: a.country_code.unwrap_or_default(),
        error: if end.is_none() { Some("No entitlements found".into()) } else { None },
        raw_json: None,
        queried_at: Local::now(),
    }
}

/// Normalise Dell's entitlement list for the expanded view:
/// * descriptions resolved (Dell's text, else the code reference table);
/// * exact duplicates dropped (Dell repeats lines per order item);
/// * every term kept separately (INITIAL and EXTENDED stay distinct);
/// * ordered by the service-level hierarchy, then start date.
fn collect_entitlements(list: &[Entitlement]) -> Vec<crate::model::Entitlement> {
    let mut out: Vec<crate::model::Entitlement> = Vec::with_capacity(list.len());
    for e in list {
        let code = e.service_level_code.clone().unwrap_or_default().trim().to_string();
        let ent = crate::model::Entitlement {
            description: crate::service_levels::describe(&code, e.service_level_description.as_deref().unwrap_or_default()),
            code,
            kind: e.entitlement_type.clone().unwrap_or_default().trim().to_string(),
            start_date: e.start_date.as_deref().and_then(parse_dell_date),
            end_date: e.end_date.as_deref().and_then(parse_dell_date),
            periods: Vec::new(),
        };
        if !out.contains(&ent) {
            out.push(ent);
        }
    }
    out.sort_by(|a, b| {
        crate::service_levels::precedence(&a.code)
            .cmp(&crate::service_levels::precedence(&b.code))
            .then_with(|| a.code.to_ascii_uppercase().cmp(&b.code.to_ascii_uppercase()))
            .then(a.start_date.cmp(&b.start_date))
            .then(b.end_date.cmp(&a.end_date))
    });
    out
}

/// Continuous terms per service level: periods of the same code that overlap or
/// run back to back (next start <= previous end + 1 day) become one term with
/// the earliest start and latest end, e.g. a 3-year INITIAL plus a 2-year
/// EXTENDED S9. The source periods are kept in `periods` for tooltips.
fn continuous_terms(list: &[crate::model::Entitlement]) -> Vec<crate::model::Entitlement> {
    let mut sorted: Vec<crate::model::Entitlement> = list.to_vec();
    sorted.sort_by(|a, b| a.code.to_ascii_uppercase().cmp(&b.code.to_ascii_uppercase()).then(a.start_date.cmp(&b.start_date)));
    let mut out: Vec<crate::model::Entitlement> = Vec::with_capacity(sorted.len());
    for e in sorted {
        if let Some(last) = out.last_mut() {
            let same_level = !e.code.is_empty() && last.code.eq_ignore_ascii_case(&e.code);
            let touches = match (last.end_date, e.start_date) {
                (Some(end), Some(start)) => start <= end + chrono::Duration::days(1),
                _ => false,
            };
            if same_level && touches {
                if last.periods.is_empty() {
                    last.periods.push((last.kind.clone(), last.start_date, last.end_date));
                }
                last.periods.push((e.kind.clone(), e.start_date, e.end_date));
                last.start_date = last.start_date.min(e.start_date).or(last.start_date).or(e.start_date);
                if e.end_date > last.end_date {
                    last.end_date = e.end_date;
                }
                if !e.kind.is_empty() && !last.kind.split(" + ").any(|k| k == e.kind) {
                    last.kind = if last.kind.is_empty() { e.kind.clone() } else { format!("{} + {}", last.kind, e.kind) };
                }
                continue;
            }
        }
        out.push(e);
    }
    out
}

/// The asset's primary service level for the main row: the highest-ranked
/// continuous term that is still active today; if none is active, the
/// highest-ranked term overall. Ties on rank go to the latest end date.
pub(crate) fn primary_term(list: &[crate::model::Entitlement]) -> Option<crate::model::Entitlement> {
    let terms: Vec<crate::model::Entitlement> = continuous_terms(list).into_iter().filter(|t| t.end_date.is_some()).collect();
    let best = |candidates: Vec<&crate::model::Entitlement>| -> Option<crate::model::Entitlement> {
        candidates
            .into_iter()
            .min_by(|a, b| {
                crate::service_levels::precedence(&a.code)
                    .cmp(&crate::service_levels::precedence(&b.code))
                    .then(b.end_date.cmp(&a.end_date))
            })
            .cloned()
    };
    let today = WarrantyRecord::today();
    best(terms.iter().filter(|t| t.end_date.is_some_and(|e| e >= today)).collect()).or_else(|| best(terms.iter().collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_secrets() {
        let body = br#"{"access_token":"abc.def.ghi","token_type":"Bearer","expires_in":3600,"nested":{"client_secret":"s3cr3t"}}"#;
        let out = redact_body(body);
        assert!(!out.contains("abc.def.ghi") && !out.contains("s3cr3t"), "{out}");
        assert!(out.contains("Bearer") && out.contains("3600"));
        assert_eq!(mask_id("l7xx1234567890abcd"), "l7xx************cd");
        assert_eq!(mask_id("short"), "*****");
        assert!(redact_body(b"client_secret=abc").contains("withheld"));
    }

    #[test]
    fn keeps_raw_json() {
        let v: serde_json::Value = serde_json::from_str(r#"{"serviceTag":"ABC1234","invalid":false,"entitlements":[{"endDate":"2030-01-01T00:00:00Z"}]}"#).unwrap();
        let r = value_to_record(v);
        assert!(r.raw_json.unwrap().contains("ABC1234"));
    }

    #[test]
    fn builds_tls_client() {
        let c = Credentials { client_id: "id".into(), client_secret: SecretString::from("secret") };
        assert!(DellClient::new(c).is_ok());
        let empty = Credentials { client_id: " ".into(), client_secret: SecretString::from("") };
        assert!(matches!(DellClient::new(empty), Err(DellError::MissingCredentials)));
    }

    /// Live check against Dell with bogus credentials: expects an auth rejection,
    /// proving TLS + routing work. Run with `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn live_bad_credentials_rejected() {
        let c = Credentials { client_id: "invalid".into(), client_secret: SecretString::from("invalid") };
        let err = DellClient::new(c).unwrap().test_connection().unwrap_err();
        assert!(matches!(err, DellError::Auth(_)), "got {err}");
    }

    #[test]
    fn maps_response() {
        let json = r#"[{"id":1,"serviceTag":"abc1234","productLineDescription":"POWEREDGE R740","invalid":false,
            "shipDate":"2019-05-20T00:00:00Z","countryCode":"US",
            "entitlements":[
              {"startDate":"2019-05-21T05:00:00Z","endDate":"2022-05-21T04:59:59.999Z","serviceLevelDescription":"Basic"},
              {"startDate":"2019-05-21T05:00:00Z","endDate":"2027-05-21T04:59:59.999Z","serviceLevelDescription":"ProSupport Plus 4HR"}]},
            {"serviceTag":"BAD0000","invalid":true,"entitlements":[]}]"#;
        let assets: Vec<AssetEntitlement> = serde_json::from_str(json).unwrap();
        let mut it = assets.into_iter();
        let r = to_record(it.next().unwrap(), 1);
        assert_eq!(r.service_tag, "ABC1234");
        assert_eq!(r.model, "POWEREDGE R740");
        assert_eq!(r.start_str(), "2019/05/21");
        assert_eq!(r.end_str(), "2027/05/20");
        assert_eq!(r.service_level, "ProSupport Plus 4HR");
        assert_eq!(r.entitlements.len(), 2);
        assert_eq!(r.entitlements[0].description, "ProSupport Plus 4HR");
        assert_eq!(r.entitlements[1].end_date, chrono::NaiveDate::from_ymd_opt(2022, 5, 20));
        assert!(r.error.is_none());
        let bad = to_record(it.next().unwrap(), 2);
        assert_eq!(bad.error.as_deref(), Some("Invalid service tag"));
    }
}

#[cfg(test)]
mod entitlement_tests {
    use super::*;

    #[test]
    fn merges_duplicates_and_uses_code_table() {
        let json = r#"{"serviceTag":"ABC1234","invalid":false,"entitlements":[
            {"serviceLevelCode":"KK","startDate":"2023-01-01T18:00:00Z","endDate":"2028-01-01T18:00:00Z","entitlementType":"EXTENDED"},
            {"serviceLevelCode":"KK","startDate":"2023-01-01T18:00:00Z","endDate":"2028-01-01T18:00:00Z","entitlementType":"EXTENDED"},
            {"serviceLevelCode":"ND","serviceLevelDescription":"Next Business Day","startDate":"2023-01-01T18:00:00Z","endDate":"2024-01-01T18:00:00Z","entitlementType":"INITIAL"}]}"#;
        let r = value_to_record(serde_json::from_str(json).unwrap());
        // Exact duplicate KK removed; ND outranks KK in the hierarchy.
        assert_eq!(r.entitlements.len(), 2);
        assert_eq!(r.entitlements[0].code, "ND");
        assert_eq!(r.entitlements[1].description, "Keep Your Hard Drive Service");
        assert_eq!(r.entitlements[1].kind, "EXTENDED");
        // ND expired in 2024, so the active KK term becomes the primary level.
        assert_eq!(r.primary.as_ref().unwrap().code, "KK");
        assert_eq!(r.end_str(), "2028/01/01");
    }

    #[test]
    fn prefers_highest_rank_and_joins_back_to_back_terms() {
        let json = r#"{"serviceTag":"ABC1234","invalid":false,"entitlements":[
            {"serviceLevelCode":"ON","startDate":"2026-12-02T06:00:00Z","endDate":"2033-12-03T05:59:59Z","entitlementType":"INITIAL"},
            {"serviceLevelCode":"S9","startDate":"2029-12-03T06:00:00Z","endDate":"2031-12-03T05:59:59Z","entitlementType":"EXTENDED"},
            {"serviceLevelCode":"S9","startDate":"2026-12-02T06:00:00Z","endDate":"2029-12-03T05:59:59Z","entitlementType":"INITIAL"},
            {"serviceLevelCode":"PROSUPIT","startDate":"2026-12-02T06:00:00Z","endDate":"2028-12-03T05:59:59Z","entitlementType":"INITIAL"}]}"#;
        let r = value_to_record(serde_json::from_str(json).unwrap());
        let p = r.primary.as_ref().unwrap();
        assert_eq!(p.code, "PROSUPIT", "support tier outranks response SLA and diagnosis");
        assert_eq!(r.start_str(), "2026/12/02");
        assert_eq!(r.end_str(), "2028/12/02");
        // Expanded view keeps both S9 terms separately, in hierarchy order.
        let codes: Vec<&str> = r.entitlements.iter().map(|e| e.code.as_str()).collect();
        assert_eq!(codes, vec!["PROSUPIT", "S9", "S9", "ON"]);

        // Without the support tier, S9's two terms form one continuous term.
        let json2 = json.replace("PROSUPIT", "ZZZ");
        let r2 = value_to_record(serde_json::from_str(&json2).unwrap());
        let p2 = r2.primary.as_ref().unwrap();
        assert_eq!(p2.code, "S9");
        assert_eq!((r2.start_str().as_str(), r2.end_str().as_str()), ("2026/12/02", "2031/12/02"));
        assert_eq!(p2.kind, "INITIAL + EXTENDED");
        assert_eq!(p2.periods.len(), 2);
    }

}

#[cfg(test)]
mod sample_response_tests {
    use super::*;

    /// Example response shape (fictional service tag and dates).
    const SAMPLE: &str = r#"{"countryCode":"US","duplicated":false,"entitlements":[
        {"endDate":"2028-12-03T05:59:59.000001Z","entitlementType":"INITIAL","itemNumber":"711-7202","serviceLevelCode":"S9","serviceLevelDescription":"4 Hour 7x24 Onsite Support","serviceLevelGroup":5,"startDate":"2025-12-02T06:00:00Z"},
        {"endDate":"2030-12-03T05:59:59.000001Z","entitlementType":"INITIAL","itemNumber":"711-7151","serviceLevelCode":"ON","serviceLevelDescription":"Onsite Diagnosis Service","serviceLevelGroup":8,"startDate":"2025-12-02T06:00:00Z"},
        {"endDate":"2030-12-03T05:59:59.000001Z","entitlementType":"INITIAL","itemNumber":"711-7211","serviceLevelCode":"P+","serviceLevelDescription":"ProSupport Plus Onsite with Technical Support","serviceLevelGroup":8,"startDate":"2025-12-02T06:00:00Z"},
        {"endDate":"2030-12-03T05:59:59.000001Z","entitlementType":"EXTENDED","itemNumber":"711-7200","serviceLevelCode":"S9","serviceLevelDescription":"4 Hour 7x24 Onsite Support","serviceLevelGroup":5,"startDate":"2028-12-03T06:00:00Z"}],
        "id":1234567890,"invalid":false,"localChannel":"00","orderBuid":11,"productCode":"AB123","productFamily":null,"productId":null,
        "productLineDescription":"POWEREDGE R760","productLobDescription":"PowerEdge","serviceTag":"1A2B3C4","shipDate":"2025-12-02T06:00:00Z","systemDescription":null}"#;

    #[test]
    fn sample_maps_to_hierarchy() {
        let r = value_to_record(serde_json::from_str(SAMPLE).unwrap());
        assert_eq!(r.service_tag, "1A2B3C4");
        assert_eq!(r.model, "POWEREDGE R760");
        assert_eq!(r.start_str(), "2025/12/02");
        assert_eq!(r.end_str(), "2030/12/02");
        assert_eq!(r.ship_date, chrono::NaiveDate::from_ymd_opt(2025, 12, 2));
        let lv: Vec<(&str, &str, String, String)> = r
            .entitlements
            .iter()
            .map(|e| (e.code.as_str(), e.kind.as_str(), WarrantyRecord::fmt_date(e.start_date), WarrantyRecord::fmt_date(e.end_date)))
            .collect();
        assert_eq!(
            lv,
            vec![
                ("P+", "INITIAL", "2025/12/02".into(), "2030/12/02".into()),
                ("S9", "INITIAL", "2025/12/02".into(), "2028/12/02".into()),
                ("S9", "EXTENDED", "2028/12/03".into(), "2030/12/02".into()),
                ("ON", "INITIAL", "2025/12/02".into(), "2030/12/02".into()),
            ]
        );
        let p = r.primary.as_ref().unwrap();
        assert_eq!(p.code, "P+");
        assert_eq!(r.service_level, "ProSupport Plus Onsite with Technical Support");
    }
}
