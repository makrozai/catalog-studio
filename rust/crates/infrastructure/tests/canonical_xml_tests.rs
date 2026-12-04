use catalog_domain::DifferenceKind;
use catalog_infrastructure::{canonicalize, compare};

const NI_MASTER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../fixtures/ni/current-generated/NI-cargaX-master.xml"
);

#[test]
fn identical_ni_baseline_compares_equal_to_itself() {
    let xml = std::fs::read_to_string(NI_MASTER).unwrap();
    let left = canonicalize(&xml).unwrap();
    let right = canonicalize(&xml).unwrap();
    let report = compare(&left, &right);
    assert!(report.equal);
    assert!(report.differences.is_empty());
}

#[test]
fn attribute_order_and_comments_do_not_create_differences() {
    let a = canonicalize("<r><e b=\"2\" a=\"1\"/><!-- note --></r>").unwrap();
    let b = canonicalize("<r>\n  <e a=\"1\" b=\"2\"/>\n</r>").unwrap();
    assert!(compare(&a, &b).equal);
}

#[test]
fn a_changed_value_reports_one_difference_with_a_path() {
    let a = canonicalize("<r><p><price>100</price></p></r>").unwrap();
    let b = canonicalize("<r><p><price>101</price></p></r>").unwrap();
    let report = compare(&a, &b);
    assert!(!report.equal);
    assert_eq!(report.differences.len(), 1);
    assert_eq!(report.differences[0].kind, DifferenceKind::TextValue);
    assert_eq!(report.differences[0].left, "100");
    assert_eq!(report.differences[0].right, "101");
    assert_eq!(report.differences[0].path, "/r/p/price");
}

#[test]
fn missing_and_extra_elements_are_reported_separately() {
    let a = canonicalize("<r><a/></r>").unwrap();
    let b = canonicalize("<r><a/><b/></r>").unwrap();
    let report = compare(&a, &b);
    assert_eq!(report.differences.len(), 1);
    assert_eq!(report.differences[0].kind, DifferenceKind::ExtraElement);
    assert_eq!(report.differences[0].path, "/r/b");

    let missing = compare(&b, &a);
    assert_eq!(missing.differences.len(), 1);
    assert_eq!(missing.differences[0].kind, DifferenceKind::MissingElement);
    assert_eq!(missing.differences[0].path, "/r/b");
}
