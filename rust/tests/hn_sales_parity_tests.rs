//! HN sales parity (Stage 5 Task 5): the generated HN sales catalog
//! matches the captured baseline canonically.

use catalog_application::{WorkbookReader, engine::build_sales};
use catalog_domain::{Country, XmlDocument};
use catalog_infrastructure::{CalamineReader, canonicalize, compare, to_xml_string};
use std::path::Path;

const HN_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/source/source.xlsx"
);
const HN_SALES_BASELINE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/current-generated/HN-cargaX-sales.xml"
);

/// Reads the baseline the way the repository stores it (CRLF checkout → LF),
/// the same contract `ni_sales_parity_tests.rs` uses.
fn as_repository_text(xml: &str) -> String {
    xml.replace("\r\n", "\n")
}

fn generated_sales() -> String {
    let workbook = CalamineReader.read(Path::new(HN_SOURCE)).unwrap();
    let (root, _findings) = build_sales(&workbook, catalog_countries::spec(Country::Hn)).unwrap();
    to_xml_string(&XmlDocument {
        declaration: true,
        root,
    })
}

#[test]
fn generated_hn_sales_matches_the_approved_baseline_canonically() {
    let generated = as_repository_text(&generated_sales());
    let baseline = as_repository_text(&std::fs::read_to_string(HN_SALES_BASELINE).unwrap());
    let report = compare(
        &canonicalize(&generated).unwrap(),
        &canonicalize(&baseline).unwrap(),
    );
    // Keep the failure readable: a full dump hides the first real cause.
    let shown: Vec<String> = report
        .differences
        .iter()
        .take(10)
        .map(|d| format!("{d:?}"))
        .collect();
    assert!(
        report.equal,
        "{} differences; first {}: {}",
        report.differences.len(),
        shown.len().min(report.differences.len()),
        shown.join("\n")
    );
}
