//! HN clean bundle contract (Stage 5 verification correction): the enabled
//! HN run reports the price/stock warnings the plan's 5B gate names, records
//! the real country and input, emits exactly the six baseline files, and is
//! deterministic across runs.

use catalog_application::{Artifacts, CleanBundle, GenerateCleanCatalog};
use catalog_domain::{Country, Severity};
use catalog_infrastructure::CalamineReader;
use std::path::Path;

const HN_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/source/source.xlsx"
);

/// The six files of `fixtures/hn/current-generated/`, sorted.
const SIX_FILES: [&str; 6] = [
    "HN-cargaX-inventory.xml",
    "HN-cargaX-master.xml",
    "HN-cargaX-phonepricingmatrix.xml",
    "HN-cargaX-pricebook-HNL_list_price.xml",
    "HN-cargaX-pricebook-HNL_sale_price.xml",
    "HN-cargaX-sales.xml",
];

fn run() -> CleanBundle {
    GenerateCleanCatalog::run_with(
        &CalamineReader,
        catalog_countries::spec(Country::Hn),
        Path::new(HN_SOURCE),
        "run-1",
        Artifacts::Enabled,
        None,
    )
    .unwrap()
}

#[test]
fn a_supplied_image_cache_disables_the_unavailable_warning() {
    // With verification data supplied the run has the verified image groups,
    // so the network check is no longer reported as unavailable (5E).
    let cache: std::collections::HashMap<String, bool> = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../fixtures/hn/HN-imagenes-cache.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let existence = catalog_application::engine::ImageExistence::from_cache(cache);
    let bundle = GenerateCleanCatalog::run_with(
        &CalamineReader,
        catalog_countries::spec(Country::Hn),
        Path::new(HN_SOURCE),
        "run-2",
        Artifacts::Enabled,
        Some(&existence),
    )
    .unwrap();
    let codes: Vec<&str> = bundle.findings.findings.iter().map(|f| f.code).collect();
    assert!(
        !codes.contains(&"IMAGE_VERIFICATION_UNAVAILABLE"),
        "the warning is for missing verification data, codes: {codes:?}"
    );
    assert!(codes.contains(&"PRICE_NOT_COVERED"), "codes: {codes:?}");
}

#[test]
fn the_enabled_hn_run_reports_the_reference_warnings() {
    // The reference prints `AVISO: N SKU sin precio ...`
    // (`hn_core_pricebook_inventory.py:105-106`); the flow reports the same
    // condition as PRICE_NOT_COVERED (plan 5B gate: "and warnings").
    let bundle = run();
    let price = bundle
        .findings
        .findings
        .iter()
        .find(|finding| finding.code == "PRICE_NOT_COVERED")
        .expect("unpriced products are reported");
    assert!(
        matches!(price.severity, Severity::Warning),
        "PRICE_NOT_COVERED is a warning: {price:?}"
    );
}

#[test]
fn the_enabled_hn_run_reports_exactly_the_expected_findings() {
    // The complete finding set of the enabled HN run: the pre-existing
    // duplicate ITEM_CODEs in the HN sheet (25, data the read-only fixtures
    // keep untouched), the unavailable network verification (roadmap 5E),
    // and the reference's unpriced-SKU AVISO. NI's sheet-driven allocation
    // wording is deliberately absent — HN always seeds 1000
    // (`hn_core_pricebook_inventory.py:95`), so the NI-policy note and
    // INVENTORY_ALLOCATION_ABSENT finding apply to NI only.
    let bundle = run();
    let mut counts: std::collections::BTreeMap<&str, usize> = Default::default();
    for finding in &bundle.findings.findings {
        *counts.entry(finding.code).or_default() += 1;
    }
    assert_eq!(
        counts,
        std::collections::BTreeMap::from([
            ("IMAGE_VERIFICATION_UNAVAILABLE", 1),
            ("PRICE_NOT_COVERED", 1),
            ("ROW_DUPLICATE_ITEM", 25),
        ]),
        "the HN findings gate covers every code the run may emit"
    );
}

#[test]
fn the_enabled_hn_run_records_the_real_input_and_the_six_baseline_files() {
    let bundle = run();
    assert!(
        matches!(bundle.manifest.country, Country::Hn),
        "the manifest records the real country"
    );
    assert!(
        bundle.manifest.inputs[0].ends_with("source.xlsx"),
        "the manifest records the real input path: {:?}",
        bundle.manifest.inputs
    );
    assert!(
        !bundle
            .manifest
            .notes
            .iter()
            .any(|note| note.contains("inventory-allocation")),
        "HN seeds a fixed allocation, so NI's sheet-driven note must not appear: {:?}",
        bundle.manifest.notes
    );
    let mut names: Vec<&str> = bundle
        .files
        .iter()
        .map(|(name, _)| name.as_str())
        .chain(bundle.artifacts.iter().map(|(name, _)| name.as_str()))
        .collect();
    names.sort_unstable();
    assert_eq!(
        names, SIX_FILES,
        "files plus artifacts are exactly the baseline set"
    );
}

#[test]
fn two_enabled_hn_runs_produce_identical_bytes() {
    // The manifest's `created_at` is the only time-dependent value and is
    // deliberately not compared.
    let first = run();
    let second = run();
    assert_eq!(
        first.files, second.files,
        "the catalog files are deterministic"
    );
    assert_eq!(
        first.artifacts, second.artifacts,
        "the artifacts are deterministic"
    );
}
