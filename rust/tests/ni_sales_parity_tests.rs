use catalog_application::{WorkbookReader, engine::build_sales};
use catalog_domain::{Country, XmlDocument};
use catalog_infrastructure::{CalamineReader, canonicalize, compare, to_xml_string};
use std::path::Path;

const NI_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/source/source.xlsx"
);
const NI_SALES_BASELINE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/current-generated/NI-cargaX-sales.xml"
);

/// Reads repository text: git checks the baseline out with CRLF while `rustc`
/// normalises CRLF in source literals to LF, so both sides are compared as the
/// repository stores them (see the master parity test for the full rationale).
fn as_repository_text(xml: &str) -> String {
    xml.replace("\r\n", "\n")
}

fn generated_sales() -> String {
    let workbook = CalamineReader.read(Path::new(NI_SOURCE)).unwrap();
    let (root, _findings) = build_sales(&workbook, catalog_countries::spec(Country::Ni)).unwrap();
    to_xml_string(&XmlDocument {
        declaration: true,
        root,
    })
}

#[test]
fn generated_sales_matches_the_approved_baseline_canonically() {
    let generated = as_repository_text(&generated_sales());
    let baseline = as_repository_text(&std::fs::read_to_string(NI_SALES_BASELINE).unwrap());
    let report = compare(
        &canonicalize(&generated).unwrap(),
        &canonicalize(&baseline).unwrap(),
    );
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

#[test]
fn sales_carries_no_staging_content() {
    let generated = generated_sales();
    assert!(!generated.to_lowercase().contains("staging"));
}
