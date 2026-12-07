//! HN sales parity (Stage 5 Task 5): the generated HN sales catalog
//! matches the captured baseline canonically.

use catalog_application::{WorkbookReader, engine::build_sales};
use catalog_domain::{Country, XmlDocument, XmlNode};
use catalog_infrastructure::{CalamineReader, canonicalize, compare, parse_xml, to_xml_string};
use std::path::Path;

const HN_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/source/source.xlsx"
);
const HN_SALES_BASELINE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/current-generated/HN-cargaX-sales.xml"
);

/// Reads the baseline the way the repository stores it (CRLF checkout → LF),
/// the same contract `ni_sales_parity_tests.rs` uses.
fn as_repository_text(xml: &str) -> String {
    xml.replace("\r\n", "\n")
}

fn generated_sales() -> String {
    let workbook = CalamineReader.read(Path::new(HN_SOURCE)).unwrap();
    let (root, _findings) = build_sales(&workbook, catalog_countries::spec(Country::Hn)).unwrap();
    to_xml_string(&XmlDocument {
        declaration: true,
        root,
    })
}

#[test]
fn generated_hn_sales_matches_the_approved_baseline_canonically() {
    let generated = as_repository_text(&generated_sales());
    let baseline = as_repository_text(&std::fs::read_to_string(HN_SALES_BASELINE).unwrap());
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

fn attr_value<'a>(node: &'a XmlNode, key: &str) -> Option<&'a str> {
    node.attributes
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn category_node<'a>(root: &'a XmlNode, id: &str) -> Option<&'a XmlNode> {
    root.children
        .iter()
        .find(|node| node.name == "category" && attr_value(node, "category-id") == Some(id))
}

fn child_text<'a>(node: &'a XmlNode, name: &str) -> Option<&'a str> {
    node.children
        .iter()
        .find(|child| child.name == name)
        .map(|child| child.text.as_str())
}

fn has_assignment(root: &XmlNode, category: &str, product: &str) -> bool {
    root.children.iter().any(|node| {
        node.name == "category-assignment"
            && attr_value(node, "category-id") == Some(category)
            && attr_value(node, "product-id") == Some(product)
    })
}

/// Every distinct FILT_MARCA brand becomes a root-level category and its
/// products link to it — prepago/pospago rows under both id spaces the
/// family passes use (PRODUCT_CODE_TELV2 and ITEM_CODE).
#[test]
fn brand_categories_from_filt_marca_are_root_level_and_linked() {
    let root = parse_xml(&generated_sales()).unwrap();
    let expected = [
        "alcatel", "apple", "deco", "eccos", "honor", "motorola", "samsung", "tcl", "xiaomi", "zte",
    ];
    for brand in expected {
        let category =
            category_node(&root, brand).unwrap_or_else(|| panic!("missing brand category {brand}"));
        assert_eq!(
            child_text(category, "parent"),
            Some("root"),
            "{brand} must hang from root"
        );
    }
    // First branded row of the source: FILT_MARCA=Samsung, ITEM_CODE=I02.7033.373,
    // PRODUCT_CODE_TELV2=I.7033.373, TIPO=PREPAGO.
    assert!(
        has_assignment(&root, "samsung", "I.7033.373"),
        "TELV2 id must link to samsung"
    );
    assert!(
        has_assignment(&root, "samsung", "I02.7033.373"),
        "ITEM_CODE id must link to samsung"
    );
}
