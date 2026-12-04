use catalog_application::{WorkbookReader, engine::build_master};
use catalog_domain::{Country, XmlDocument};
use catalog_infrastructure::{CalamineReader, canonicalize, compare, to_xml_string};
use std::path::Path;

const NI_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/source/source.xlsx"
);
const NI_MASTER_BASELINE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/current-generated/NI-cargaX-master.xml"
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

fn generated_master() -> String {
    let workbook = CalamineReader.read(Path::new(NI_SOURCE)).unwrap();
    // `None` = no image-verification cache (the offline default). This
    // argument arrived with the Stage 5 Task 1 rules threading - the one
    // mechanical NI-test edit no ledger ruling named, recorded in the
    // Stage 5 verification report's advisories.
    let (root, _findings) =
        build_master(&workbook, catalog_countries::spec(Country::Ni), None).unwrap();
    to_xml_string(&XmlDocument {
        declaration: true,
        root,
    })
}

#[test]
fn generated_master_matches_the_approved_baseline_canonically() {
    let generated = as_repository_text(&generated_master());
    let baseline = as_repository_text(&std::fs::read_to_string(NI_MASTER_BASELINE).unwrap());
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

#[test]
fn images_use_the_internal_location_convention() {
    // NI runs with IMAGE_EXTERNAL_BASE_URL and IMAGE_CHECK_BASE_URL unset, so
    // the header carries <internal-location> and only the fixed convention
    // groups are emitted, with no IMAGE_UNVERIFIED finding.
    let generated = generated_master();
    assert!(generated.contains("<internal-location base-path=\"/\"/>"));
    assert!(!generated.contains("<external-location>"));
    assert!(generated.contains("<image-group view-type=\"large\">"));
    assert!(generated.contains("_1_312x400.jpg"));
}

#[test]
fn master_carries_no_staging_content() {
    let generated = generated_master();
    assert!(!generated.to_lowercase().contains("staging"));
}
