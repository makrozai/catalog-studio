//! Sales-deletion engine (S1 + S2): the common port of
//! `legacy/HN/hn_eliminar_sales.py:18-66`.
//!
//! HN is reference-proven against the captured baseline in
//! `fixtures/hn/deletion/`. NI has no legacy deletion script, so its
//! expectations are computed inside the tests from the two inputs —
//! engine-proven, not reference-proven.

use catalog_application::engine::{DeletionError, build_deletion, deletion_file_name};
use catalog_domain::{XmlDocument, XmlNode};
use catalog_infrastructure::{canonicalize, compare, parse_xml, to_xml_string};
use std::collections::{HashMap, HashSet};

// The tracked, byte-identical copy of `STAGINGSTORE/backup_storefront_HN.xml`:
// the original is gitignored (.gitignore:23) and absent in fresh clones/CI,
// while `hn_merge_tests`' manifest test proves the copy matches it byte for
// byte **when the original is present (a local working copy)**; CI verifies
// the copy structurally. Same document, CI-safe path.
const HN_OLD_EXPORT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/merge-baseline/backup_storefront_HN.xml"
);
const HN_CURRENT_SALES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/current-generated/HN-cargaX-sales.xml"
);
const HN_DELETION_BASELINE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/deletion/HN-cargaX-sales-ELIMINAR.xml"
);
const NI_OLD_EXPORT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/merge-baseline/backup_25-11-26_storefront_NI.xml"
);
const NI_CURRENT_SALES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/current-generated/NI-cargaX-sales.xml"
);

const CATALOG_NAMESPACE: &str = "http://www.demandware.com/xml/impex/catalog/2006-10-31";

/// Reads repository text: git checks these fixtures out with CRLF, so both
/// sides of a canonical comparison are read as the repository stores them
/// (see `hn_pricebook_tests.rs` for the full rationale).
fn as_repository_text(xml: &str) -> String {
    xml.replace("\r\n", "\n")
}

fn read_catalog(path: &str) -> XmlNode {
    let text = as_repository_text(&std::fs::read_to_string(path).unwrap());
    parse_xml(&text).unwrap()
}

fn attribute(node: &XmlNode, key: &str) -> Option<String> {
    node.attributes
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.clone())
}

/// `<catalog>` with the namespace and id every input document declares.
fn catalog(catalog_id: &str, children: Vec<XmlNode>) -> XmlNode {
    let mut root = XmlNode::new("catalog");
    root.attr("xmlns", CATALOG_NAMESPACE);
    root.attr("catalog-id", catalog_id);
    for child in children {
        root.child(child);
    }
    root
}

/// A `<category>` element; `parent` adds the `<parent>` text child.
fn category(id: &str, parent: Option<&str>) -> XmlNode {
    let mut node = XmlNode::new("category");
    node.attr("category-id", id);
    if let Some(parent) = parent {
        node.child(XmlNode::text_node("parent", parent));
    }
    node
}

/// A self-closing `<category-assignment>` element.
fn assignment(category_id: &str, product_id: &str) -> XmlNode {
    let mut node = XmlNode::new("category-assignment");
    node.attr("category-id", category_id);
    node.attr("product-id", product_id);
    node
}

fn assert_canonical(generated: &str, baseline_path: &str) {
    let baseline = as_repository_text(&std::fs::read_to_string(baseline_path).unwrap());
    let report = compare(
        &canonicalize(&as_repository_text(generated)).unwrap(),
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
fn generated_hn_deletion_matches_the_captured_baseline_canonically() {
    let old = read_catalog(HN_OLD_EXPORT);
    let current = read_catalog(HN_CURRENT_SALES);
    let root = build_deletion(&old, &current).unwrap();

    // The reference run recorded in `fixtures/hn/deletion/manifest.json`:
    // "361 asignaciones y 359 categorias a eliminar".
    let categories = root
        .children
        .iter()
        .filter(|node| node.name == "category")
        .count();
    let assignments = root
        .children
        .iter()
        .filter(|node| node.name == "category-assignment")
        .count();
    assert_eq!(
        (assignments, categories),
        (361, 359),
        "reference run counts from the manifest"
    );

    let generated = to_xml_string(&XmlDocument {
        declaration: true,
        root,
    });
    assert_canonical(&generated, HN_DELETION_BASELINE);
}

#[test]
fn a_current_category_hanging_from_a_doomed_one_is_refused_without_a_document() {
    // "keep" survives in both documents, so only "doomed" is selected for
    // deletion — and the current sales still has "hanging" pointing at it.
    let old = catalog(
        "T_catalog",
        vec![category("keep", None), category("doomed", Some("keep"))],
    );
    let current = catalog(
        "T_catalog",
        vec![category("keep", None), category("hanging", Some("doomed"))],
    );

    // An `Err` is the refusal: no document exists to write, mirroring the
    // reference's `sys.exit` before `escribir` (`hn_eliminar_sales.py:48-50`).
    let error: DeletionError = build_deletion(&old, &current).unwrap_err();
    assert_eq!(error.code(), "HANGING_CATEGORIES");
    let shown = error.to_string();
    assert!(
        shown.contains("categorias vigentes cuelgan de categorias a borrar"),
        "{shown}"
    );
    assert!(shown.contains("'hanging'"), "{shown}");
}

#[test]
fn categories_are_emitted_children_first_then_by_id_and_assignments_last() {
    // Old export: "childcat" hangs from "parentcat"; "apple"/"parentcat"/
    // "zebra" are all depth 1 and must sort by id (not document order —
    // "zebra" is written first on purpose). Current sales keeps only "root",
    // so every other category is doomed and the guard must not fire.
    let old = catalog(
        "T_catalog",
        vec![
            category("root", None),
            category("zebra", Some("root")),
            category("apple", Some("root")),
            category("parentcat", Some("root")),
            category("childcat", Some("parentcat")),
            assignment("zebra", "sku-z"),
            assignment("childcat", "sku-c"),
            assignment("parentcat", "sku-p"),
            assignment("root", "sku-r"),
        ],
    );
    let current = catalog(
        "T_catalog",
        vec![category("root", None), assignment("root", "sku-r")],
    );

    let root = build_deletion(&old, &current).unwrap();
    assert_eq!(attribute(&root, "catalog-id").as_deref(), Some("T_catalog"));

    let emitted: Vec<(&str, String, Option<String>)> = root
        .children
        .iter()
        .map(|node| {
            (
                node.name.as_str(),
                attribute(node, "category-id").unwrap_or_default(),
                attribute(node, "product-id"),
            )
        })
        .collect();

    // Depth 2 first (child before parent), then depth 1 by id ascending,
    // then the assignment set difference sorted by (category-id, product-id);
    // every `<category>` precedes every `<category-assignment>` (XSD order).
    assert_eq!(
        emitted,
        vec![
            ("category", "childcat".to_string(), None),
            ("category", "apple".to_string(), None),
            ("category", "parentcat".to_string(), None),
            ("category", "zebra".to_string(), None),
            (
                "category-assignment",
                "childcat".to_string(),
                Some("sku-c".to_string())
            ),
            (
                "category-assignment",
                "parentcat".to_string(),
                Some("sku-p".to_string())
            ),
            (
                "category-assignment",
                "zebra".to_string(),
                Some("sku-z".to_string())
            ),
        ]
    );

    // Categories carry exactly their id — no `parent` attribute leaks out.
    for node in root.children.iter().filter(|node| node.name == "category") {
        assert_eq!(
            node.attributes,
            vec![("category-id".to_string(), node.attributes[0].1.clone())],
            "a category must carry only category-id"
        );
        assert_eq!(node.attributes[0].0, "category-id");
    }
}

/// The test-side mirror of `leer` (`hn_eliminar_sales.py:18-22`): category
/// id → parent text, and the assignment pairs, both from direct children.
fn categories_of(root: &XmlNode) -> HashMap<String, Option<String>> {
    root.children
        .iter()
        .filter(|node| node.name == "category")
        .filter_map(|node| {
            let id = attribute(node, "category-id")?;
            let parent = node
                .children
                .iter()
                .find(|child| child.name == "parent")
                .map(|child| child.text.clone());
            Some((id, parent))
        })
        .collect()
}

fn assignments_of(root: &XmlNode) -> HashSet<(String, String)> {
    root.children
        .iter()
        .filter(|node| node.name == "category-assignment")
        .filter_map(|node| {
            let category_id = attribute(node, "category-id")?;
            let product_id = attribute(node, "product-id")?;
            Some((category_id, product_id))
        })
        .collect()
}

/// The test-side mirror of `profundidad` (`hn_eliminar_sales.py:25-31`):
/// parent hops in the old export's graph while the chain stays defined and
/// acyclic.
fn depth_of(start: &str, categories: &HashMap<String, Option<String>>) -> usize {
    let mut levels = 0;
    let mut seen: HashSet<String> = HashSet::new();
    let mut current = start.to_string();
    while let Some(parent) = categories.get(&current) {
        let Some(parent) = parent else { break };
        if parent.is_empty() || !seen.insert(current.clone()) {
            break;
        }
        current = parent.clone();
        levels += 1;
    }
    levels
}

#[test]
fn ni_deletion_matches_independent_set_differences_and_ordering() {
    // No legacy NI deletion script exists (`legacy/NI/` has no `*eliminar*`), so
    // NI's expectations are derived here from the two inputs by hand:
    // this test is engine-proven, not reference-proven.
    let old = read_catalog(NI_OLD_EXPORT);
    let current = read_catalog(NI_CURRENT_SALES);
    let root = build_deletion(&old, &current).unwrap();

    // Independent set difference: old categories absent from the current
    // sales, ordered by descending depth in the old export's parent graph
    // and then id ascending.
    let old_categories = categories_of(&old);
    let current_categories = categories_of(&current);
    let mut expected_categories: Vec<String> = old_categories
        .keys()
        .filter(|id| !current_categories.contains_key(id.as_str()))
        .cloned()
        .collect();
    expected_categories.sort_by(|left, right| {
        depth_of(right, &old_categories)
            .cmp(&depth_of(left, &old_categories))
            .then_with(|| left.cmp(right))
    });

    // Independent assignment set difference, sorted by (category-id,
    // product-id) — the tuple order the reference's `sorted` produces.
    let mut expected_assignments: Vec<(String, String)> = assignments_of(&old)
        .difference(&assignments_of(&current))
        .cloned()
        .collect();
    expected_assignments.sort();

    // The engine's output contains exactly those elements in that order.
    let emitted_categories: Vec<String> = root
        .children
        .iter()
        .filter(|node| node.name == "category")
        .map(|node| attribute(node, "category-id").unwrap_or_default())
        .collect();
    let emitted_assignments: Vec<(String, String)> = root
        .children
        .iter()
        .filter(|node| node.name == "category-assignment")
        .map(|node| {
            (
                attribute(node, "category-id").unwrap_or_default(),
                attribute(node, "product-id").unwrap_or_default(),
            )
        })
        .collect();

    assert!(
        !expected_categories.is_empty(),
        "the NI pair must actually select categories"
    );
    assert!(
        !expected_assignments.is_empty(),
        "the NI pair must actually select assignments"
    );
    assert_eq!(emitted_categories, expected_categories);
    assert_eq!(emitted_assignments, expected_assignments);

    // XSD order: every `<category>` precedes every `<category-assignment>`.
    let first_assignment = root
        .children
        .iter()
        .position(|node| node.name == "category-assignment")
        .expect("the engine must emit assignments");
    let last_category = root
        .children
        .iter()
        .rposition(|node| node.name == "category")
        .expect("the engine must emit categories");
    assert!(last_category < first_assignment);

    // The document carries the old export's catalog id.
    assert_eq!(
        attribute(&root, "catalog-id").as_deref(),
        attribute(&old, "catalog-id").as_deref()
    );
}

#[test]
fn an_old_export_without_a_catalog_id_is_refused() {
    let old = XmlNode::new("catalog");
    let current = catalog("T_catalog", vec![category("root", None)]);

    let error: DeletionError = build_deletion(&old, &current).unwrap_err();
    assert_eq!(error.code(), "MISSING_CATALOG_ID");
}

#[test]
fn the_output_file_name_follows_the_reference_pattern() {
    // `hn_eliminar_sales.py:57`: `<prefijo>-sales-ELIMINAR.xml`.
    assert_eq!(
        deletion_file_name("HN-cargaX"),
        "HN-cargaX-sales-ELIMINAR.xml"
    );
    assert_eq!(
        deletion_file_name("NI-cargaX"),
        "NI-cargaX-sales-ELIMINAR.xml"
    );
}
