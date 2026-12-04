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
    )
    .unwrap()
}

#[test]
fn the_enabled_hn_run_reports_the_reference_warnings() {
    // The reference prints `AVISO: N SKU sin precio ...`
    // (`hn_core_pricebook_inventory.py:105-106`); the flow reports the same
    // condition as PRICE_NOT_COVERED, plus the empty allocation column as
    // INVENTORY_ALLOCATION_ABSENT (plan 5B gate: "and warnings").
    let bundle = run();
    let codes: Vec<&str> = bundle.findings.findings.iter().map(|f| f.code).collect();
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
    assert!(
        codes.contains(&"INVENTORY_ALLOCATION_ABSENT"),
        "the empty ATTR_LIMITE_INVENTARIO column is reported, codes: {codes:?}"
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
