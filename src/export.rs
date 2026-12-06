//! CSV / text export.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use chrono::Local;

use crate::model::WarrantyRecord;

const HEADERS: [&str; 10] = [
    "Service Tag", "Model", "Status", "Start Date", "End Date", "Days Remaining", "Service Level", "Ship Date",
    "Country", "Notes",
];

fn row(r: &WarrantyRecord) -> [String; 10] {
    [
        r.service_tag.clone(),
        r.model.clone(),
        r.status().label().to_string(),
        r.start_str(),
        r.end_str(),
        r.days_remaining().map(|d| d.to_string()).unwrap_or_default(),
        r.service_level.clone(),
        WarrantyRecord::fmt_date(r.ship_date),
        r.country.clone(),
        r.error.clone().unwrap_or_default(),
    ]
}

/// Neutralise spreadsheet formula injection (CWE-1236): a cell starting with
/// = + - @ or a control char is prefixed with an apostrophe.
fn csv_safe(s: &str) -> String {
    match s.chars().next() {
        Some('=' | '+' | '-' | '@' | '\t' | '\r') if s.parse::<f64>().is_err() => format!("'{s}"),
        _ => s.to_string(),
    }
}

pub fn to_csv(records: &[WarrantyRecord], path: &Path) -> std::io::Result<()> {
    let mut w = csv::Writer::from_path(path)?;
    w.write_record(HEADERS)?;
    for r in records {
        w.write_record(row(r).iter().map(|c| csv_safe(c)))?;
    }
    w.flush()
}

const LEVEL_HEADERS: [&str; 9] = [
    "Service Tag", "Model", "Service Level Code", "Service Level", "Entitlement Type", "Status", "Start Date", "End Date",
    "Days Remaining",
];

/// One row per service level (entitlement) per tag.
pub fn levels_to_csv(records: &[WarrantyRecord], path: &Path) -> std::io::Result<()> {
    let mut w = csv::Writer::from_path(path)?;
    w.write_record(LEVEL_HEADERS)?;
    for r in records {
        if r.entitlements.is_empty() {
            let row = [r.service_tag.clone(), r.model.clone(), String::new(), r.error.clone().unwrap_or_default(), String::new(), r.status().label().into(), String::new(), String::new(), String::new()];
            w.write_record(row.iter().map(|c| csv_safe(c)))?;
        }
        for e in &r.entitlements {
            let row = [
                r.service_tag.clone(),
                r.model.clone(),
                e.code.clone(),
                e.description.clone(),
                e.kind.clone(),
                e.status().label().to_string(),
                WarrantyRecord::fmt_date(e.start_date),
                WarrantyRecord::fmt_date(e.end_date),
                e.days_remaining().map(|d| d.to_string()).unwrap_or_default(),
            ];
            w.write_record(row.iter().map(|c| csv_safe(c)))?;
        }
    }
    w.flush()
}

pub fn to_text(records: &[WarrantyRecord], path: &Path) -> std::io::Result<()> {
    let rows: Vec<[String; 10]> = records.iter().map(row).collect();
    let mut widths: Vec<usize> = HEADERS.iter().map(|h| h.chars().count()).collect();
    for r in &rows {
        for (i, c) in r.iter().enumerate() {
            widths[i] = widths[i].max(c.chars().count());
        }
    }
    let mut f = BufWriter::new(File::create(path)?);
    writeln!(f, "WarrantyFetch {} - Dell Warranty Report", env!("CARGO_PKG_VERSION"))?;
    writeln!(f, "Generated: {}", Local::now().format("%Y/%m/%d %H:%M:%S %Z"))?;
    writeln!(f, "Devices:   {}", records.len())?;
    writeln!(f)?;
    let line = |cells: &[String]| -> String {
        cells.iter().enumerate().map(|(i, c)| format!("{:<w$}", c, w = widths[i])).collect::<Vec<_>>().join("  ")
    };
    let header: Vec<String> = HEADERS.iter().map(|s| s.to_string()).collect();
    writeln!(f, "{}", line(&header).trim_end())?;
    writeln!(f, "{}", widths.iter().map(|w| "-".repeat(*w)).collect::<Vec<_>>().join("  "))?;
    for r in &rows {
        writeln!(f, "{}", line(r).trim_end())?;
    }

    // Service-level detail per tag.
    if records.iter().any(|r| !r.entitlements.is_empty()) {
        writeln!(f)?;
        writeln!(f, "SERVICE LEVELS")?;
        writeln!(f, "==============")?;
        let cw = records.iter().flat_map(|r| r.entitlements.iter().map(|e| e.code.chars().count())).max().unwrap_or(4).max(4);
        let dw = records.iter().flat_map(|r| r.entitlements.iter().map(|e| e.description.chars().count())).max().unwrap_or(13).max(13);
        let kw = records.iter().flat_map(|r| r.entitlements.iter().map(|e| e.kind.chars().count())).max().unwrap_or(4).max(4);
        for r in records.iter().filter(|r| !r.entitlements.is_empty()) {
            writeln!(f)?;
            writeln!(f, "{}  {}", r.service_tag, r.model)?;
            writeln!(f, "  {:<cw$}  {:<dw$}  {:<kw$}  {:<7}  {:<10}  {:<10}  Days", "Code", "Service Level", "Type", "Status", "Start", "End")?;
            for e in &r.entitlements {
                writeln!(
                    f,
                    "  {:<cw$}  {:<dw$}  {:<kw$}  {:<7}  {:<10}  {:<10}  {}",
                    e.code,
                    e.description,
                    e.kind,
                    e.status().label(),
                    WarrantyRecord::fmt_date(e.start_date),
                    WarrantyRecord::fmt_date(e.end_date),
                    e.days_remaining().map(|d| d.to_string()).unwrap_or_default()
                )?;
            }
        }
    }
    f.flush()
}

#[cfg(test)]
mod tests {
    use super::csv_safe;
    #[test]
    fn injection_guard() {
        assert_eq!(csv_safe("=cmd|' /C calc'!A0"), "'=cmd|' /C calc'!A0");
        assert_eq!(csv_safe("-42"), "-42");
        assert_eq!(csv_safe("PowerEdge"), "PowerEdge");
    }
}
