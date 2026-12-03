//! HN workbook inspection (Stage 5 Task 3): the real HN source inspects
//! clean under the HN spec, with its four data tabs found by name.

use catalog_application::{InspectWorkbook, ProgressEvent};
use catalog_domain::Country;
use catalog_infrastructure::CalamineReader;
use std::path::Path;

const HN_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/source/source.xlsx"
);

#[test]
fn the_hn_source_workbook_inspects_clean_under_the_hn_spec() {
    let reader = CalamineReader;
    let report = InspectWorkbook::run(
        &reader,
        catalog_countries::spec(Country::Hn),
        Path::new(HN_SOURCE),
        &mut Vec::<ProgressEvent>::new(),
    )
    .unwrap_or_else(|err| panic!("HN inspection failed: {err:?}"));
    assert!(
        !report.has_errors(),
        "unexpected errors: {:?}",
        report.codes()
    );
    // The HN source carries three working tabs before its four data tabs
    // (`hn_core_cabecera_master_sales.py:70-75`); each extra sheet is an
    // ignored Info-level finding. Nothing else may appear: a spec change
    // that introduces a warning or error fails here.
    assert!(
        report
            .findings
            .iter()
            .all(|finding| finding.code == "TAB_EXTRA"
                && finding.severity == catalog_domain::Severity::Info),
        "unexpected findings: {:?}",
        report
            .findings
            .iter()
            .map(|finding| (&finding.code, finding.severity))
            .collect::<Vec<_>>()
    );
}
