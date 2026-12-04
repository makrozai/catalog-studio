//! HN master parity (Stage 5 Task 4): the generated HN master matches the
//! captured baseline canonically, the header carries the external location
//! the baseline shows, and the clean flow marks HN's network-bound image
//! verification as unavailable (roadmap 5E) without touching NI.

use catalog_application::{
    GenerateCleanCatalog, WorkbookReader, engine::ImageExistence, engine::build_master,
};
use catalog_domain::{Country, Severity, XmlDocument};
use catalog_infrastructure::{CalamineReader, canonicalize, compare, to_xml_string};
use std::collections::HashMap;
use std::path::Path;

const HN_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/source/source.xlsx"
);
const NI_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/source/source.xlsx"
);
const HN_MASTER_BASELINE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/current-generated/HN-cargaX-master.xml"
);
/// The image-verification cache captured with the baseline (see the report of
/// the task that promoted it): `path -> exists`, the data
/// `legacy/HN/hn_core_master_sales.py:101-133` would have fetched over the network.
/// The test reads data, never the network.
const HN_IMAGE_CACHE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/HN-imagenes-cache.json"
);

/// Reads the baseline the way the repository stores it (CRLF checkout → LF),
/// the same contract `ni_master_parity_tests.rs` uses.
fn as_repository_text(xml: &str) -> String {
    xml.replace("\r\n", "\n")
}

/// The verification existence data of the run that produced the baseline.
fn image_existence() -> ImageExistence {
    let raw = std::fs::read_to_string(HN_IMAGE_CACHE).expect("promoted image cache fixture");
    let cache: HashMap<String, bool> = serde_json::from_str(&raw).expect("valid cache JSON");
    assert!(!cache.is_empty(), "the cache must carry verification data");
    ImageExistence::from_cache(cache)
}

fn generated_master() -> String {
    let workbook = CalamineReader.read(Path::new(HN_SOURCE)).unwrap();
    let existence = image_existence();
    let (root, _findings) = build_master(
        &workbook,
        catalog_countries::spec(Country::Hn),
        Some(&existence),
    )
    .unwrap();
    to_xml_string(&XmlDocument {
        declaration: true,
        root,
    })
}

#[test]
fn generated_hn_master_matches_the_approved_baseline_canonically() {
    let generated = as_repository_text(&generated_master());
    let baseline = as_repository_text(&std::fs::read_to_string(HN_MASTER_BASELINE).unwrap());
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
fn the_hn_header_carries_the_external_location_with_both_urls() {
    let generated = generated_master();
    let url = catalog_countries::rules::HN_RULES
        .image_external_url
        .unwrap();
    assert!(generated.contains("<external-location>"));
    assert!(!generated.contains("<internal-location"));
    // The reference writes the same url into http-url and https-url.
    assert!(
        generated.matches(url).count() >= 2,
        "expected both url children to carry {url}"
    );
}

#[test]
fn the_clean_flow_marks_image_verification_unavailable_for_hn_only() {
    // Roadmap 5E: HN's rules carry an image-check url the clean flow never
    // calls, so the gap is reported explicitly instead of attempted; NI's
    // rules carry none and must gain no finding (the NI allowed-code suites
    // pin that half independently).
    let hn = GenerateCleanCatalog::run(
        &CalamineReader,
        catalog_countries::spec(Country::Hn),
        Path::new(HN_SOURCE),
        "run-hn",
    )
    .expect("the HN clean flow must run offline");
    let unavailable: Vec<_> = hn
        .findings
        .findings
        .iter()
        .filter(|finding| finding.code == "IMAGE_VERIFICATION_UNAVAILABLE")
        .collect();
    assert_eq!(
        unavailable.len(),
        1,
        "exactly one explicit finding, got {:?}",
        hn.findings.codes()
    );
    let finding = unavailable[0];
    assert_eq!(finding.severity, Severity::Warning);
    assert_eq!(finding.flow, Some("generate"));
    assert_eq!(finding.country, Some(Country::Hn));
    assert!(
        finding.consequence.contains("convention"),
        "the consequence must state the fallback: {}",
        finding.consequence
    );

    let ni = GenerateCleanCatalog::run(
        &CalamineReader,
        catalog_countries::spec(Country::Ni),
        Path::new(NI_SOURCE),
        "run-ni",
    )
    .expect("the NI clean flow must run");
    assert!(
        !ni.findings
            .codes()
            .contains(&"IMAGE_VERIFICATION_UNAVAILABLE"),
        "NI gained a finding: {:?}",
        ni.findings.codes()
    );
}
