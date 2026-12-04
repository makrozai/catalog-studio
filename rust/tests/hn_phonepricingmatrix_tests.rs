//! HN PhonePricingMatrix parity (Stage 5 Task 8): the sheet-built custom
//! objects match the captured baseline canonically, and every object carries
//! the provisional-source marking the reference's warning requires
//! (`legacy/HN/hn_core_phone_pricing.py:1-9`: Vlocity stays the official source and
//! the sheet amounts are not the official prices).

use catalog_application::{Artifacts, GenerateCleanCatalog, WorkbookReader};
use catalog_domain::Country;
use catalog_infrastructure::{CalamineReader, canonicalize, compare, parse_xml};
use std::path::Path;

const HN_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/source/source.xlsx"
);
const HN_PPM_BASELINE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/current-generated/HN-cargaX-phonepricingmatrix.xml"
);

/// Reads the baseline the way the repository stores it (CRLF checkout → LF).
fn as_repository_text(xml: &str) -> String {
    xml.replace("\r\n", "\n")
}

fn generated() -> String {
    let workbook = CalamineReader.read(Path::new(HN_SOURCE)).unwrap();
    catalog_application::engine::build_phone_pricing(
        &workbook,
        catalog_countries::rules_for(Country::Hn),
    )
    .unwrap()
}

#[test]
fn generated_hn_phonepricingmatrix_matches_the_baseline_canonically() {
    // Canonical comparison drops comments (`xml_canonical.rs:95`), so the
    // per-object provisional markers do not affect this parity.
    let generated = as_repository_text(&generated());
    let baseline = as_repository_text(&std::fs::read_to_string(HN_PPM_BASELINE).unwrap());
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
fn sheet_generated_objects_are_marked_provisional() {
    // `hn_core_phone_pricing.py:1-9`: the script builds these objects from
    // the Sheet while Vlocity has no HN SKUs yet, and states the amounts are
    // NOT the official ones. The clean run must therefore label every object
    // it generated as provisional and claim no official price anywhere.
    let bundle = GenerateCleanCatalog::run_with(
        &CalamineReader,
        catalog_countries::spec(Country::Hn),
        Path::new(HN_SOURCE),
        "run-1",
        Artifacts::Enabled,
        None,
    )
    .unwrap();
    let (_, body) = bundle
        .artifacts
        .iter()
        .find(|(name, _)| name.ends_with("phonepricingmatrix.xml"))
        .expect("the HN clean bundle emits the phone pricing matrix");

    let objects = body.matches("<custom-object ").count();
    let markers = body.matches("PROVISIONAL:").count();
    assert!(objects > 0, "the matrix carries objects");
    assert_eq!(
        objects, markers,
        "every sheet-generated object carries the provisional marker"
    );
    assert!(
        body.contains("hn_core_phone_pricing.py:1-9"),
        "the marker cites the reference's warning"
    );

    // Nothing in the emitted data claims to be an official price: the parsed
    // attributes (comments are dropped by the parser) hold no official claim.
    let root = parse_xml(body).unwrap();
    let mut checked = 0;
    for object in root
        .children
        .iter()
        .filter(|node| node.name == "custom-object")
    {
        for attribute in object.children.iter() {
            checked += 1;
            let claim = format!(
                "{} {}",
                attribute
                    .attributes
                    .iter()
                    .find(|(id, _)| id == "attribute-id")
                    .map(|(_, value)| value.as_str())
                    .unwrap_or(""),
                attribute.text
            )
            .to_lowercase();
            assert!(
                !claim.contains("official") && !claim.contains("oficial"),
                "no attribute may claim an official price, found {claim:?}"
            );
        }
    }
    assert!(checked > 0, "every object carries attributes");

    // The manifest repeats the marking for the run record.
    assert!(
        bundle
            .manifest
            .notes
            .iter()
            .any(|note| note.contains("phonepricingmatrix") && note.contains("provisional")),
        "the manifest note marks the matrix provisional: {:?}",
        bundle.manifest.notes
    );
}

#[test]
fn only_hn_names_the_phone_pricing_matrix() {
    // NI's bundle must never gain this file: the reference notes NI's matrix
    // comes from the Vlocity job (`hn_core_phone_pricing.py:6-9`).
    let hn = catalog_countries::bundle_names(catalog_countries::rules_for(Country::Hn));
    assert_eq!(
        hn.phone_pricing.as_deref(),
        Some("HN-cargaX-phonepricingmatrix.xml")
    );
    let ni = catalog_countries::bundle_names(catalog_countries::rules_for(Country::Ni));
    assert!(ni.phone_pricing.is_none(), "NI never emits the matrix");
}
