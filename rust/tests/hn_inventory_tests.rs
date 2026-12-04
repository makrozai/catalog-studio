//! HN inventory parity (Stage 5 Task 7): the generated HN inventory matches
//! the captured baseline canonically, seeded with the reference's fixed
//! allocation and in the reference's minimal record shape.

use catalog_application::{
    WorkbookReader, engine::build_inventory, engine::inventory_records, engine::rows_normalized,
};
use catalog_domain::{Country, XmlDocument};
use catalog_infrastructure::{CalamineReader, canonicalize, compare, to_xml_string};
use std::path::Path;

const HN_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/source/source.xlsx"
);
const HN_INVENTORY_BASELINE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/current-generated/HN-cargaX-inventory.xml"
);

/// Reads the baseline the way the repository stores it (CRLF checkout → LF).
fn as_repository_text(xml: &str) -> String {
    xml.replace("\r\n", "\n")
}

fn generated_inventory() -> String {
    let workbook = CalamineReader.read(Path::new(HN_SOURCE)).unwrap();
    let canonical = catalog_countries::canonical::CANONICAL_TABS;
    let mut rows = rows_normalized(workbook.sheet(canonical[0]).unwrap());
    rows.extend(rows_normalized(workbook.sheet(canonical[1]).unwrap()));
    let rules = catalog_countries::rules_for(Country::Hn);
    let records = inventory_records(&rows, rules);
    to_xml_string(&XmlDocument {
        declaration: true,
        root: build_inventory(&records, rules),
    })
}

#[test]
fn generated_hn_inventory_matches_the_baseline_canonically() {
    let generated = as_repository_text(&generated_inventory());
    let baseline = as_repository_text(&std::fs::read_to_string(HN_INVENTORY_BASELINE).unwrap());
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
fn new_records_are_seeded_with_the_reference_allocation() {
    // `hn_core_pricebook_inventory.py:39,93-97`: every priced SKU gets the
    // fixed INVENTARIO_ALLOCATION with perpetual=false, in the minimal shape
    // the baseline carries (no ats/on-order/turnover).
    let generated = generated_inventory();
    assert!(generated.contains("<default-instock>false</default-instock>"));
    assert!(generated.contains("<description>HN Inventory List</description>"));
    assert!(generated.contains("list-id=\"HN_ecomm_inventory\""));
    assert!(!generated.contains("<ats>"));
    assert!(!generated.contains("<turnover>"));
    let records = generated.matches("<record ").count();
    assert!(records > 0);
    assert_eq!(
        records,
        generated.matches("<allocation>1000</allocation>").count(),
        "every record carries the fixed allocation"
    );
}
