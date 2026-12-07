use catalog_application::{WorkbookReader, engine::build_sales};
use catalog_domain::{Country, XmlDocument, XmlNode};
use catalog_infrastructure::{CalamineReader, canonicalize, compare, parse_xml, to_xml_string};
use std::path::Path;

const NI_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/source/source.xlsx"
);
const NI_SALES_BASELINE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/current-generated/NI-cargaX-sales.xml"
);

/// Reads repository text: git checks the baseline out with CRLF while `rustc`
/// normalises CRLF in source literals to LF, so both sides are compared as the
/// repository stores them (see the master parity test for the full rationale).
fn as_repository_text(xml: &str) -> String {
    xml.replace("\r\n", "\n")
}

fn generated_sales() -> String {
    let workbook = CalamineReader.read(Path::new(NI_SOURCE)).unwrap();
    let (root, _findings) = build_sales(&workbook, catalog_countries::spec(Country::Ni)).unwrap();
    to_xml_string(&XmlDocument {
        declaration: true,
        root,
    })
}

#[test]
fn generated_sales_matches_the_approved_baseline_canonically() {
    let generated = as_repository_text(&generated_sales());
    let baseline = as_repository_text(&std::fs::read_to_string(NI_SALES_BASELINE).unwrap());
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
fn sales_carries_no_staging_content() {
    let generated = generated_sales();
    assert!(!generated.to_lowercase().contains("staging"));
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
        "alcatel", "apple", "cervino", "dell", "deco", "eccos", "honor", "lg", "motorola",
        "samsung", "xiaomi", "zte",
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
    // First POSPAGO row of the source: FILT_MARCA=ZTE, ITEM_CODE=I01.9622.467,
    // PRODUCT_CODE_TELV2=I.9622.467.
    assert!(
        has_assignment(&root, "zte", "I.9622.467"),
        "TELV2 id must link to zte"
    );
    assert!(
        has_assignment(&root, "zte", "I01.9622.467"),
        "ITEM_CODE id must link to zte"
    );
}
