//! Approve-all merge parity against the approved NI baseline.
//!
//! Canonical parity is the gate (Global Constraints): the reference
//! serializer differs from ours in indentation width, declaration format,
//! and self-closing spacing, so byte equality is excluded for parity. Byte
//! stability is still asserted for our own output in
//! `repeated_merges_are_byte_stable`.

use catalog_application::{MergeInputs, merge_approve_all};
use catalog_infrastructure::{XmlFileReader, canonicalize, compare};
use std::path::PathBuf;

const CLEAN_MASTER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/current-generated/NI-cargaX-master.xml"
);
const CLEAN_SALES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/current-generated/NI-cargaX-sales.xml"
);
const BASE_MASTER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/merge-baseline/backup_25-11-26_master_NI.xml"
);
const BASE_SALES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/merge-baseline/backup_25-11-26_storefront_NI.xml"
);
const APPROVED_MASTER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/current-generated/NI-2026-12-01-master.xml"
);
const APPROVED_SALES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/current-generated/NI-2026-12-01-sales.xml"
);
const APPROVED_REPORT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/merge-baseline/reporte-staging.json"
);

/// Reads the baseline the way the repository stores it.
///
/// Git checks this text file out with CRLF (`core.autocrlf`), which rewrites
/// newlines *inside* text nodes too — the datasheet HTML among them — while
/// `rustc` normalises CRLF in source literals back to LF. The XML equivalence
/// contract compares repository content, so both documents are read as LF
/// before canonicalisation.
fn as_repository_text(xml: &str) -> String {
    xml.replace("\r\n", "\n")
}

fn inputs() -> MergeInputs {
    MergeInputs {
        generated_master: PathBuf::from(CLEAN_MASTER),
        generated_sales: PathBuf::from(CLEAN_SALES),
        baseline_master: PathBuf::from(BASE_MASTER),
        baseline_sales: PathBuf::from(BASE_SALES),
        artifacts: None,
    }
}

fn assert_canonically_equal(ours: &str, approved_path: &str) {
    let left = canonicalize(&as_repository_text(ours)).unwrap();
    let right = canonicalize(&as_repository_text(
        &std::fs::read_to_string(approved_path).unwrap(),
    ))
    .unwrap();
    let report = compare(&left, &right);
    let shown: Vec<String> = report
        .differences
        .iter()
        .take(5)
        .map(|d| format!("{d:?}"))
        .collect();
    assert!(report.equal, "differences: {}", shown.join("; "));
}

#[test]
fn approve_all_master_matches_the_approved_baseline_canonically() {
    let bundle = merge_approve_all(&XmlFileReader, &inputs(), "2026-12-01", "run-1").unwrap();
    let (name, body) = &bundle.files[0];
    assert_eq!(name, "NI-2026-12-01-master.xml");
    assert_canonically_equal(body, APPROVED_MASTER);
}

#[test]
fn approve_all_sales_matches_the_approved_baseline_canonically() {
    let bundle = merge_approve_all(&XmlFileReader, &inputs(), "2026-12-01", "run-1").unwrap();
    let (name, body) = &bundle.files[1];
    assert_eq!(name, "NI-2026-12-01-sales.xml");
    assert_canonically_equal(body, APPROVED_SALES);
}

#[test]
fn the_decision_report_matches_the_approved_report_values() {
    let bundle = merge_approve_all(&XmlFileReader, &inputs(), "2026-12-01", "run-1").unwrap();
    let approved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(APPROVED_REPORT).unwrap()).unwrap();
    let ours = serde_json::to_value(&bundle.report).unwrap();
    assert_eq!(ours, approved);
}

#[test]
fn the_bundle_contains_only_the_two_importable_files() {
    let bundle = merge_approve_all(&XmlFileReader, &inputs(), "2026-12-01", "run-1").unwrap();
    assert_eq!(bundle.files.len(), 2);
    assert_eq!(bundle.artifacts.len(), 0);
    assert_eq!(
        bundle.manifest.outputs,
        ["NI-2026-12-01-master.xml", "NI-2026-12-01-sales.xml"]
    );
}

#[test]
fn repeated_merges_are_byte_stable() {
    let first = merge_approve_all(&XmlFileReader, &inputs(), "2026-12-01", "run-1").unwrap();
    let second = merge_approve_all(&XmlFileReader, &inputs(), "2026-12-01", "run-1").unwrap();
    assert_eq!(first.files, second.files);
    assert_eq!(first.report, second.report);
}

#[test]
fn a_missing_input_is_reported_not_guessed() {
    let mut inputs = inputs();
    inputs.baseline_master = PathBuf::from("does-not-exist.xml");
    let err = merge_approve_all(&XmlFileReader, &inputs, "2026-12-01", "run-1").unwrap_err();
    assert_eq!(err.code(), "MISSING_INPUT");
}
