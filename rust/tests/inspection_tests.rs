use catalog_application::{InspectWorkbook, ProgressEvent};
use catalog_domain::Country;
use catalog_infrastructure::CalamineReader;
use std::path::Path;

const NI_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/source/source.xlsx"
);

#[test]
fn ni_fixture_passes_structure_inspection_end_to_end() {
    let reader = CalamineReader;
    let report = InspectWorkbook::run(
        &reader,
        catalog_countries::spec(Country::Ni),
        Path::new(NI_SOURCE),
        &mut Vec::<ProgressEvent>::new(),
    )
    .unwrap();
    assert!(
        !report.has_errors(),
        "unexpected errors: {:?}",
        report.codes()
    );
}
