use catalog_domain::{CellValue, Country, Severity, Workbook, Worksheet};
use std::path::PathBuf;

fn cell(raw: &str) -> CellValue {
    if raw.is_empty() {
        CellValue::Empty
    } else {
        CellValue::Text(raw.to_string())
    }
}

/// An in-memory workbook whose headers come from the NI spec, with one data
/// row per sheet. This crate must not depend on infrastructure, so fixtures
/// are exercised from `rust/tests/inspection_tests.rs` instead.
fn full_ni_workbook() -> Workbook {
    let spec = catalog_countries::spec(Country::Ni);
    let sheets = spec
        .required_columns
        .iter()
        .map(|(tab, columns)| Worksheet {
            name: (*tab).to_string(),
            rows: vec![
                columns.iter().map(|column| cell(column)).collect(),
                columns.iter().map(|_| cell("x")).collect(),
            ],
        })
        .collect();
    Workbook {
        source_path: PathBuf::from("in-memory.xlsx"),
        sheets,
    }
}

#[test]
fn missing_tab_is_reported_with_sheet_and_consequence() {
    let mut workbook = full_ni_workbook();
    workbook
        .sheets
        .retain(|sheet| sheet.name != "CATEGORY_SALES");
    let report =
        catalog_application::inspect_structure(&workbook, catalog_countries::spec(Country::Ni));
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.code == "TAB_MISSING")
        .expect("TAB_MISSING");
    assert_eq!(finding.severity, Severity::Error);
    assert_eq!(finding.location.sheet, "CATEGORY_SALES");
    assert_eq!(finding.country, Some(Country::Ni));
    assert!(!finding.consequence.is_empty());
    assert!(!finding.remediation.is_empty());
}

#[test]
fn missing_required_column_names_the_sheet_and_column() {
    let mut workbook = full_ni_workbook();
    let sheet = workbook
        .sheets
        .iter_mut()
        .find(|sheet| sheet.name == "price_master_claroni")
        .unwrap();
    sheet.rows[0].retain(|cell| cell.as_str() != "LIST_PRICE");
    let report =
        catalog_application::inspect_structure(&workbook, catalog_countries::spec(Country::Ni));
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.code == "COLUMN_MISSING")
        .expect("COLUMN_MISSING");
    assert_eq!(finding.location.sheet, "price_master_claroni");
    assert_eq!(finding.location.column.as_deref(), Some("LIST_PRICE"));
}

#[test]
fn empty_sheet_is_a_warning_not_an_error() {
    let mut workbook = full_ni_workbook();
    let sheet = workbook
        .sheets
        .iter_mut()
        .find(|sheet| sheet.name == "PLANES POSTPAGO")
        .unwrap();
    sheet.rows.truncate(1);
    let report =
        catalog_application::inspect_structure(&workbook, catalog_countries::spec(Country::Ni));
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.code == "SHEET_EMPTY" && finding.severity == Severity::Warning)
    );
    assert!(!report.has_errors());
}

#[test]
fn a_complete_workbook_has_no_error_findings() {
    let report = catalog_application::inspect_structure(
        &full_ni_workbook(),
        catalog_countries::spec(Country::Ni),
    );
    assert!(
        !report.has_errors(),
        "unexpected errors: {:?}",
        report.codes()
    );
}
