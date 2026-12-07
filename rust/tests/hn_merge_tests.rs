//! HN merge (S3): the country-aware merge flow over the HN inputs, pinned to
//! the captured baselines in `fixtures/hn/merge-baseline/`.
//!
//! The merge engine folds staging values into the generated documents and is
//! structurally country-agnostic; what varies per country is configuration:
//! the inputs' `catalog-id`s that identify the country through `Rules`, the
//! output names, and the manifest country. The NI suites keep their exact
//! bytes: NI inputs derive `Country::Ni` and therefore the same names the
//! parity suites pin.

use catalog_application::merge_review::{Decision, EntityId, MergeReview, MergeSource};
use catalog_application::{
    ArtifactInputs, MergeInputs, XmlReader, merge_approve_all, merge_manual, merge_preview,
};
use catalog_domain::{ArtifactReport, Country, MergeReport, XmlDocument, XmlNode, to_xml_string};
use catalog_infrastructure::{XmlFileReader, canonicalize, compare, parse_xml};
use std::path::{Path, PathBuf};

/// The merge run date the captured baselines record (the same verification
/// run NI's approved `NI-2026-12-01-*` outputs came from).
const FECHA: &str = "2026-12-01";

const CLEAN_MASTER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/current-generated/HN-cargaX-master.xml"
);
const CLEAN_SALES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/current-generated/HN-cargaX-sales.xml"
);
const BASE_MASTER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/merge-baseline/back_master_HN.xml"
);
const BASE_SALES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/merge-baseline/backup_storefront_HN.xml"
);
const CLEAN_LIST_BOOK: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/current-generated/HN-cargaX-pricebook-HNL_list_price.xml"
);
const CLEAN_SALE_BOOK: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/current-generated/HN-cargaX-pricebook-HNL_sale_price.xml"
);
const CLEAN_INVENTORY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/current-generated/HN-cargaX-inventory.xml"
);
const APPROVED_MASTER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/merge-baseline/HN-2026-12-01-master.xml"
);
const APPROVED_SALES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/merge-baseline/HN-2026-12-01-sales.xml"
);
const APPROVED_REPORT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/merge-baseline/reporte-staging.json"
);
const FIXTURE_MANIFEST: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/merge-baseline/manifest.json"
);
const MANUAL_MASTER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/merge-baseline/manual/HN-2026-12-01-master.xml"
);
const MANUAL_SALES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/merge-baseline/manual/HN-2026-12-01-sales.xml"
);
const MANUAL_REPORT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/merge-baseline/manual/reporte-staging.json"
);
const STAGING_MASTER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../STAGINGSTORE/back_master_HN.xml"
);
const STAGING_SALES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../STAGINGSTORE/backup_storefront_HN.xml"
);
const FIXTURE_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/hn/merge-baseline");

/// Reads repository text: git checks text fixtures out with CRLF, so both
/// sides of every canonical comparison are read as the repository stores
/// them (the rationale in `merge_parity_tests.rs`).
fn as_repository_text(xml: &str) -> String {
    xml.replace("\r\n", "\n")
}

fn inputs() -> MergeInputs {
    MergeInputs {
        generated_master: PathBuf::from(CLEAN_MASTER),
        generated_sales: PathBuf::from(CLEAN_SALES),
        baseline_master: PathBuf::from(BASE_MASTER),
        baseline_sales: PathBuf::from(BASE_SALES),
        artifacts: None,
    }
}

fn assert_canonically_equal(ours: &str, approved_path: &str) {
    let left = canonicalize(&as_repository_text(ours)).unwrap();
    let right = canonicalize(&as_repository_text(
        &std::fs::read_to_string(approved_path).unwrap(),
    ))
    .unwrap();
    let report = compare(&left, &right);
    let shown: Vec<String> = report
        .differences
        .iter()
        .take(5)
        .map(|d| format!("{d:?}"))
        .collect();
    assert!(report.equal, "differences: {}", shown.join("; "));
}

/// A fresh scratch root outside the worktree, unique per test label.
fn temp_root(label: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("hn-merge-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn write_doc(path: &Path, root: &XmlNode) {
    let body = to_xml_string(&XmlDocument {
        declaration: true,
        root: root.clone(),
    });
    std::fs::write(path, body).unwrap();
}

/// A minimal `<catalog>` carrying `catalog-id`, the attribute the country
/// lookup matches against every known country's `Rules`.
fn catalog_doc(catalog_id: &str) -> XmlNode {
    let mut root = XmlNode::new("catalog");
    root.attr(
        "xmlns",
        "http://www.demandware.com/xml/impex/catalog/2006-10-31",
    );
    root.attr("catalog-id", catalog_id);
    root
}

fn attr_of<'a>(node: &'a XmlNode, key: &str) -> Option<&'a str> {
    node.attributes
        .iter()
        .find(|(candidate, _)| candidate == key)
        .map(|(_, value)| value.as_str())
}

fn child_named<'a>(node: &'a XmlNode, name: &str) -> Option<&'a XmlNode> {
    node.children.iter().find(|child| child.name == name)
}

/// The first descendant with `name` in document order.
fn descendant<'a>(root: &'a XmlNode, name: &str) -> Option<&'a XmlNode> {
    let mut queue: Vec<&XmlNode> = vec![root];
    let mut next = 0;
    while next < queue.len() {
        let node = queue[next];
        next += 1;
        if node.name == name {
            return Some(node);
        }
        queue.extend(node.children.iter());
    }
    None
}

/// Mutable counterpart of [`descendant`].
fn descendant_mut<'a>(root: &'a mut XmlNode, name: &str) -> Option<&'a mut XmlNode> {
    if root.name == name {
        return Some(root);
    }
    for child in root.children.iter_mut() {
        if let Some(found) = descendant_mut(child, name) {
            return Some(found);
        }
    }
    None
}

/// Count of direct children of the first descendant named `container`.
fn count_in(root: &XmlNode, container: &str, element: &str) -> usize {
    descendant(root, container)
        .map(|node| node.children.iter().filter(|c| c.name == element).count())
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Country derivation: names, manifest country, and the explicit error paths
// ---------------------------------------------------------------------------

#[test]
fn approve_all_names_every_output_for_the_hn_country() {
    let bundle = merge_approve_all(&XmlFileReader, &inputs(), FECHA, "run-1").unwrap();
    let names: Vec<String> = bundle.files.iter().map(|(name, _)| name.clone()).collect();
    assert_eq!(
        names,
        ["HN-2026-12-01-master.xml", "HN-2026-12-01-sales.xml"]
    );
    assert_eq!(
        bundle.manifest.outputs,
        ["HN-2026-12-01-master.xml", "HN-2026-12-01-sales.xml"]
    );
}

#[test]
fn the_manifest_records_the_real_hn_country() {
    let bundle = merge_approve_all(&XmlFileReader, &inputs(), FECHA, "run-1").unwrap();
    assert_eq!(bundle.manifest.country, Country::Hn);
    assert_eq!(bundle.manifest.flow, "merge");
}

#[test]
fn an_unknown_catalog_id_is_an_explicit_error_instead_of_a_silent_fallback() {
    let dir = temp_root("unknown");
    write_doc(
        &dir.join("gen-master.xml"),
        &catalog_doc("XX_master_catalog"),
    );
    write_doc(
        &dir.join("gen-sales.xml"),
        &catalog_doc("XX_catalog_storefront"),
    );
    write_doc(
        &dir.join("base-master.xml"),
        &catalog_doc("XX_master_catalog"),
    );
    write_doc(
        &dir.join("base-sales.xml"),
        &catalog_doc("XX_catalog_storefront"),
    );

    let err = merge_approve_all(
        &XmlFileReader,
        &MergeInputs {
            generated_master: dir.join("gen-master.xml"),
            generated_sales: dir.join("gen-sales.xml"),
            baseline_master: dir.join("base-master.xml"),
            baseline_sales: dir.join("base-sales.xml"),
            artifacts: None,
        },
        FECHA,
        "run-1",
    )
    .unwrap_err();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(err.code(), "UNKNOWN_CATALOG");
    assert!(
        err.message().contains("XX_master_catalog"),
        "the message names the offending id: {}",
        err.message()
    );
}

#[test]
fn staging_and_generated_inputs_must_belong_to_the_same_country() {
    let dir = temp_root("mismatch");
    write_doc(
        &dir.join("gen-master.xml"),
        &catalog_doc("NI_master_catalog"),
    );
    write_doc(
        &dir.join("gen-sales.xml"),
        &catalog_doc("NI_catalog_storefront"),
    );
    write_doc(
        &dir.join("base-master.xml"),
        &catalog_doc("HN_master_catalog"),
    );
    write_doc(
        &dir.join("base-sales.xml"),
        &catalog_doc("HN_catalog_storefront"),
    );

    let err = merge_approve_all(
        &XmlFileReader,
        &MergeInputs {
            generated_master: dir.join("gen-master.xml"),
            generated_sales: dir.join("gen-sales.xml"),
            baseline_master: dir.join("base-master.xml"),
            baseline_sales: dir.join("base-sales.xml"),
            artifacts: None,
        },
        FECHA,
        "run-1",
    )
    .unwrap_err();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(err.code(), "COUNTRY_MISMATCH");
}

// ---------------------------------------------------------------------------
// Artifact phase coverage for HN (the PhonePricingMatrix is NOT part of the
// merge: it is regenerated from the Sheet and never staged, so no merge input
// or output ever names it).
// ---------------------------------------------------------------------------

/// A copy of `path` written to `dir`/`name` whose first comparable value (a
/// price amount) is replaced by a sentinel — the baseline side of exactly
/// one price update per book.
fn baseline_variant(path: &str, dir: &Path, name: &str) -> PathBuf {
    let mut root = XmlFileReader.read(&PathBuf::from(path)).unwrap();
    let sentinel_applied = set_first(&mut root, "price-table", "amount", "1.00");
    assert!(sentinel_applied, "{name}: no comparable value in {path}");
    let target = dir.join(name);
    write_doc(&target, &root);
    target
}

/// Replaces the text of the first `value_name` child of the first
/// `container_name` descendant — one deterministic difference per document.
fn set_first(root: &mut XmlNode, container_name: &str, value_name: &str, value: &str) -> bool {
    let Some(container) = descendant_mut(root, container_name) else {
        return false;
    };
    let Some(node) = container
        .children
        .iter_mut()
        .find(|child| child.name == value_name)
    else {
        return false;
    };
    node.text = value.to_string();
    true
}

/// The six artifact inputs: the real HN generated files as the clean side,
/// sentinel variants of the same files as the price-book staging side (one
/// price differs per book), and the clean inventory as its own baseline —
/// the stock policy below rewrites it regardless of input values.
fn hn_artifact_inputs(dir: &Path) -> ArtifactInputs {
    ArtifactInputs {
        clean_list: PathBuf::from(CLEAN_LIST_BOOK),
        clean_sale: PathBuf::from(CLEAN_SALE_BOOK),
        clean_inventory: PathBuf::from(CLEAN_INVENTORY),
        baseline_list: baseline_variant(CLEAN_LIST_BOOK, dir, "baseline-list.xml"),
        baseline_sale: baseline_variant(CLEAN_SALE_BOOK, dir, "baseline-sale.xml"),
        baseline_inventory: PathBuf::from(CLEAN_INVENTORY),
    }
}

#[test]
fn the_artifact_phase_covers_the_hn_price_books_and_inventory() {
    let dir = temp_root("artifacts");
    let mut merge_inputs = inputs();
    merge_inputs.artifacts = Some(hn_artifact_inputs(&dir));
    let bundle = merge_approve_all(&XmlFileReader, &merge_inputs, FECHA, "run-1").unwrap();

    // Names mirror NI's pattern with the HN country prefix.
    let names: Vec<String> = bundle
        .artifacts
        .iter()
        .map(|(name, _)| name.clone())
        .collect();
    assert_eq!(
        names,
        [
            "HN-2026-12-01-pricebook-list.xml",
            "HN-2026-12-01-pricebook-sale.xml",
            "HN-2026-12-01-inventory.xml"
        ]
    );
    assert_eq!(bundle.manifest.artifacts, names);
    // Four catalog paths plus the six artifact paths.
    assert_eq!(bundle.manifest.inputs.len(), 10);
    // The catalog contract stays two importable files.
    assert_eq!(bundle.files.len(), 2);

    let rules = catalog_countries::rules_for(Country::Hn);

    // The merged list book keeps the HN header — id and currency — byte for
    // byte: only `<price-tables>` entries change.
    let list = parse_xml(&bundle.artifacts[0].1).unwrap();
    let list_header = child_named(child_named(&list, "pricebook").unwrap(), "header").unwrap();
    assert_eq!(
        attr_of(list_header, "pricebook-id"),
        Some(rules.pricebook_list)
    );
    assert_eq!(rules.pricebook_list, "HNL_list_price");
    assert_eq!(
        child_named(list_header, "currency").map(|n| n.text.as_str()),
        Some(rules.currency)
    );
    assert_eq!(rules.currency, "HNL");

    let sale = parse_xml(&bundle.artifacts[1].1).unwrap();
    let sale_header = child_named(child_named(&sale, "pricebook").unwrap(), "header").unwrap();
    assert_eq!(
        attr_of(sale_header, "pricebook-id"),
        Some(rules.pricebook_sale)
    );
    assert_eq!(rules.pricebook_sale, "HNL_sale_price");

    let inventory = parse_xml(&bundle.artifacts[2].1).unwrap();
    let inventory_header =
        child_named(child_named(&inventory, "inventory-list").unwrap(), "header").unwrap();
    assert_eq!(
        attr_of(inventory_header, "list-id"),
        Some(rules.inventory_list)
    );
    assert_eq!(rules.inventory_list, "HN_ecomm_inventory");

    // The sentinel amount of the baseline side must be gone: the output's
    // first table equals the sheet's table for the same product.
    let clean_list = XmlFileReader.read(&PathBuf::from(CLEAN_LIST_BOOK)).unwrap();
    let clean_first = descendant(&clean_list, "price-table").unwrap();
    let output_first = descendant(&list, "price-table").unwrap();
    assert_eq!(
        attr_of(output_first, "product-id"),
        attr_of(clean_first, "product-id")
    );
    assert_eq!(
        child_named(output_first, "amount"),
        child_named(clean_first, "amount")
    );

    // Counters: one price update per book (the sentinels), zero additions
    // (clean and baseline hold the same products). The inventory side runs
    // the approved stock policy — `allocation` is mirrored into `ats`, and
    // the HN record shape never carries `ats`, so every stocked record is
    // rewritten to gain the mirrored child while records without stock are
    // byte-preserved.
    let report = bundle.report.artifacts.as_ref().expect("artifact report");
    let artifacts = merge_inputs.artifacts.as_ref().unwrap();
    let baseline_list = XmlFileReader.read(&artifacts.baseline_list).unwrap();
    let baseline_sale = XmlFileReader.read(&artifacts.baseline_sale).unwrap();
    let baseline_inventory = XmlFileReader.read(&artifacts.baseline_inventory).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let tables = count_in(&baseline_list, "price-tables", "price-table")
        + count_in(&baseline_sale, "price-tables", "price-table");
    let records = descendant(&baseline_inventory, "records")
        .map(|node| {
            node.children
                .iter()
                .filter(|child| child.name == "record")
                .count()
        })
        .unwrap_or(0);
    let stocked = descendant(&baseline_inventory, "records")
        .map(|node| {
            node.children
                .iter()
                .filter(|child| {
                    child.name == "record" && child_named(child, "allocation").is_some()
                })
                .count()
        })
        .unwrap_or(0);
    assert_eq!(
        *report,
        ArtifactReport {
            precios_actualizados: 2,
            precios_agregados: 0,
            precios_preservados: (tables - 2) as u64,
            stock_actualizados: stocked as u64,
            stock_agregados: 0,
            stock_preservados: (records - stocked) as u64,
        }
    );

    // The stock policy's observable effect on the HN shape: the first
    // record's `ats` mirrors its `allocation` in the output.
    let first_record = descendant(&inventory, "record").unwrap();
    assert_eq!(
        child_named(first_record, "ats").map(|n| n.text.as_str()),
        child_named(first_record, "allocation").map(|n| n.text.as_str())
    );
}

// ---------------------------------------------------------------------------
// Baseline capture (manual, approval-gated)
// ---------------------------------------------------------------------------

/// The report as the repository stores it: pretty JSON plus a newline.
fn report_json(report: &MergeReport) -> String {
    format!("{}\n", serde_json::to_string_pretty(report).unwrap())
}

/// Captured files are stored like every other repository fixture: uniformly
/// CRLF (git checks text out with `core.autocrlf=true`), so the bytes — and
/// therefore the manifest's sha256 — survive a fresh checkout unchanged.
fn repository_text(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// The scripted manual decision, deterministic by construction: approve
/// everything, then reject the first staging `images` change of the master
/// (preview order — the products are visited in sorted id order). Returns
/// the review and the rejected change's entity.
fn scripted_review() -> (MergeReview, EntityId) {
    let changes = merge_preview(&XmlFileReader, &inputs()).unwrap();
    let target = changes
        .iter()
        .find(|change| change.source == MergeSource::Master && change.attribute == "images")
        .expect("the HN inputs propose a staging images change")
        .clone();
    let mut review = MergeReview::new(changes);
    review.set_global(Decision::Approved);
    review.set_attribute(&target.entity.key(), &target.attribute, Decision::Rejected);
    (review, target.entity)
}

/// Regenerates the captured baselines in `fixtures/hn/merge-baseline/`.
/// Ignored on purpose: these are NEW baselines presented for business
/// approval — the roadmap requires approval, not preservation of a
/// pre-existing HN merge implementation — so the normal suite only ever
/// reads them. Run explicitly after an engine change with
/// `cargo test --manifest-path rust/Cargo.toml --test hn_merge_tests -- --ignored capture`
/// and re-present every changed output for approval.
#[test]
#[ignore = "baseline capture is manual and approval-gated"]
fn capture_the_hn_merge_baselines() {
    let fixture_dir = PathBuf::from(FIXTURE_DIR);

    // The staging inputs, copied in byte-for-byte from the read-only
    // STAGINGSTORE (the manifest pins their sha256).
    std::fs::copy(STAGING_MASTER, fixture_dir.join("back_master_HN.xml")).unwrap();
    std::fs::copy(STAGING_SALES, fixture_dir.join("backup_storefront_HN.xml")).unwrap();

    // Approve-all outputs, its decision report, and the manual variant.
    let bundle = merge_approve_all(&XmlFileReader, &inputs(), FECHA, "run-1").unwrap();
    for (name, body) in &bundle.files {
        std::fs::write(fixture_dir.join(name), repository_text(body)).unwrap();
    }
    std::fs::write(
        fixture_dir.join("reporte-staging.json"),
        repository_text(&report_json(&bundle.report)),
    )
    .unwrap();

    let (review, _) = scripted_review();
    let manual = merge_manual(&XmlFileReader, &inputs(), FECHA, "run-1", &review).unwrap();
    let manual_dir = fixture_dir.join("manual");
    std::fs::create_dir_all(&manual_dir).unwrap();
    for (name, body) in &manual.files {
        std::fs::write(manual_dir.join(name), repository_text(body)).unwrap();
    }
    std::fs::write(
        manual_dir.join("reporte-staging.json"),
        repository_text(&report_json(&manual.report)),
    )
    .unwrap();
}

// ---------------------------------------------------------------------------
// Captured approve-all baseline
// ---------------------------------------------------------------------------

#[test]
fn approve_all_master_matches_the_captured_baseline_canonically() {
    let bundle = merge_approve_all(&XmlFileReader, &inputs(), FECHA, "run-1").unwrap();
    assert_eq!(bundle.files[0].0, "HN-2026-12-01-master.xml");
    assert_canonically_equal(&bundle.files[0].1, APPROVED_MASTER);
}

#[test]
fn approve_all_sales_matches_the_captured_baseline_canonically() {
    let bundle = merge_approve_all(&XmlFileReader, &inputs(), FECHA, "run-1").unwrap();
    assert_eq!(bundle.files[1].0, "HN-2026-12-01-sales.xml");
    assert_canonically_equal(&bundle.files[1].1, APPROVED_SALES);
}

#[test]
fn the_decision_report_matches_the_captured_report_values() {
    let bundle = merge_approve_all(&XmlFileReader, &inputs(), FECHA, "run-1").unwrap();
    let captured: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(APPROVED_REPORT).unwrap()).unwrap();
    assert_eq!(serde_json::to_value(&bundle.report).unwrap(), captured);
    // Approve-all carries no decision record — the captured shape proves it.
    assert!(captured.get("decisions").is_none());
}

/// The FILT_MARCA rule in the merged output: every brand is a root-level
/// category and products link to it. HN linked none before this feature
/// (its baseline parents — e.g. `samsung` under `celulares` — never passed
/// the merge's parent gate).
#[test]
fn merged_sales_links_products_to_root_brand_categories() {
    let bundle = merge_approve_all(&XmlFileReader, &inputs(), FECHA, "run-1").unwrap();
    let merged = parse_xml(&bundle.files[1].1).unwrap();
    let brands = [
        "alcatel", "apple", "deco", "eccos", "honor", "motorola", "samsung", "tcl", "xiaomi", "zte",
    ];
    for brand in brands {
        let category = merged
            .children
            .iter()
            .find(|node| {
                node.name == "category"
                    && node
                        .attributes
                        .iter()
                        .any(|(k, v)| k == "category-id" && v == brand)
            })
            .unwrap_or_else(|| panic!("missing brand category {brand}"));
        let parent = category
            .children
            .iter()
            .find(|child| child.name == "parent")
            .map(|child| child.text.as_str());
        assert_eq!(parent, Some("root"), "{brand} must hang from root");
        let linked = merged.children.iter().any(|node| {
            node.name == "category-assignment"
                && node
                    .attributes
                    .iter()
                    .any(|(k, v)| k == "category-id" && v == brand)
        });
        assert!(linked, "no product links to {brand} in the merged sales");
    }
}

/// Structural counts and invariants, asserted independently of the
/// canonical comparison: set identities against the two inputs plus the
/// pinned totals of this fixture pair.
#[test]
fn the_merged_structure_is_pinned_independently() {
    let bundle = merge_approve_all(&XmlFileReader, &inputs(), FECHA, "run-1").unwrap();
    let merged_master = parse_xml(&bundle.files[0].1).unwrap();
    let merged_sales = parse_xml(&bundle.files[1].1).unwrap();
    let clean_master = XmlFileReader.read(&PathBuf::from(CLEAN_MASTER)).unwrap();
    let clean_sales = XmlFileReader.read(&PathBuf::from(CLEAN_SALES)).unwrap();
    let staging_sales = XmlFileReader.read(&PathBuf::from(BASE_SALES)).unwrap();

    // Pinned totals of this fixture pair.
    let products = count_in(&merged_master, "catalog", "product");
    let categories = count_in(&merged_sales, "catalog", "category");
    let assignments = count_in(&merged_sales, "catalog", "category-assignment");
    assert_eq!((products, categories, assignments), (155, 391, 293));

    // The merge never adds or removes products: the output's product set is
    // the generated set (the staging master's 147 products are all in it).
    assert_eq!(products, count_in(&clean_master, "catalog", "product"));

    // Approve-all categories = generated ∪ staging, exactly.
    let expected_categories: std::collections::HashSet<String> = category_ids(&clean_sales)
        .chain(category_ids(&staging_sales))
        .collect();
    assert_eq!(
        category_ids(&merged_sales).collect::<std::collections::HashSet<_>>(),
        expected_categories
    );
    assert_eq!(expected_categories.len(), 391);

    // Approve-all assignments = the generated set exactly: every staging
    // assignment names a product outside the merged master or a category the
    // generated file already carries as a pair, so the reference rules add
    // none (the report's `asignaciones_de_staging` stays empty).
    let expected_assignments: std::collections::HashSet<(String, String)> =
        assignment_pairs(&clean_sales).collect();
    assert_eq!(
        assignment_pairs(&merged_sales).collect::<std::collections::HashSet<_>>(),
        expected_assignments
    );
    assert_eq!(expected_assignments.len(), 293);

    // No dangling assignment, and the XSD order holds: every
    // `<category-assignment>` sits after the last `<category>`.
    let category_ids_merged = category_ids(&merged_sales).collect::<std::collections::HashSet<_>>();
    let last_category = merged_sales
        .children
        .iter()
        .rposition(|child| child.name == "category")
        .unwrap();
    for (index, child) in merged_sales.children.iter().enumerate() {
        if child.name != "category-assignment" {
            continue;
        }
        assert!(index > last_category, "assignment before the categories");
        let cid = attr_of(child, "category-id").unwrap_or_default();
        assert!(
            category_ids_merged.contains(cid),
            "assignment to unknown category {cid}"
        );
    }
}

/// The merged sales' `<category>` ids, in document order.
fn category_ids(root: &XmlNode) -> impl Iterator<Item = String> + '_ {
    root.children
        .iter()
        .filter(|child| child.name == "category")
        .filter_map(|child| attr_of(child, "category-id").map(String::from))
}

/// The `<category-assignment>` `(category-id, product-id)` pairs.
fn assignment_pairs(root: &XmlNode) -> impl Iterator<Item = (String, String)> + '_ {
    root.children
        .iter()
        .filter(|child| child.name == "category-assignment")
        .filter_map(|child| {
            Some((
                attr_of(child, "category-id")?.to_string(),
                attr_of(child, "product-id")?.to_string(),
            ))
        })
}

// ---------------------------------------------------------------------------
// Scripted manual-decision variant
// ---------------------------------------------------------------------------

/// The `<product>` child with `product-id`.
fn product<'a>(root: &'a XmlNode, pid: &str) -> &'a XmlNode {
    root.children
        .iter()
        .find(|node| node.name == "product" && attr_of(node, "product-id") == Some(pid))
        .unwrap_or_else(|| panic!("product {pid} not found"))
}

#[test]
fn the_scripted_manual_variant_matches_its_captured_outputs() {
    let (review, entity) = scripted_review();
    let bundle = merge_manual(&XmlFileReader, &inputs(), FECHA, "run-1", &review).unwrap();

    // The manual run names its outputs for the HN country too.
    assert_eq!(bundle.files[0].0, "HN-2026-12-01-master.xml");
    assert_eq!(bundle.files[1].0, "HN-2026-12-01-sales.xml");
    assert_eq!(bundle.manifest.country, Country::Hn);

    assert_canonically_equal(&bundle.files[0].1, MANUAL_MASTER);
    assert_canonically_equal(&bundle.files[1].1, MANUAL_SALES);

    let pid = match &entity {
        EntityId::Product(id) => id.clone(),
        EntityId::Category(_) => panic!("images changes belong to products"),
    };

    // The rejection is real: staging proposed a different `<images>` and
    // the output kept the clean (generated) value instead.
    let manual_tree = parse_xml(&bundle.files[0].1).unwrap();
    let clean_tree = XmlFileReader.read(&PathBuf::from(CLEAN_MASTER)).unwrap();
    let staging_tree = XmlFileReader.read(&PathBuf::from(BASE_MASTER)).unwrap();
    let clean_images = child_named(product(&clean_tree, &pid), "images");
    assert_ne!(
        child_named(product(&staging_tree, &pid), "images"),
        clean_images,
        "the fixture pair must actually propose an images change"
    );
    assert_eq!(
        child_named(product(&manual_tree, &pid), "images"),
        clean_images,
        "the rejected change keeps the clean value"
    );

    // The report stops claiming staging won for that product...
    assert!(!bundle.report.master.imagenes_de_staging.contains(&pid));

    // ...and the decision record shows exactly this rejection.
    let record = bundle.report.decisions.as_ref().expect("the manual record");
    assert_eq!(record.mode, "manual");
    assert_eq!(record.global, "approved");
    assert_eq!(
        record.overrides,
        [catalog_domain::AttributeDecision {
            entity: format!("product:{pid}"),
            attribute: "images".to_string(),
            action: "rejected".to_string(),
        }]
    );
    let rejected = record
        .resolved
        .iter()
        .filter(|entry| entry.decision == "rejected")
        .collect::<Vec<_>>();
    assert_eq!(rejected.len(), 1, "the script rejects exactly one change");
    assert_eq!(rejected[0].entity, format!("product:{pid}"));
    assert_eq!(rejected[0].attribute, "images");

    // The captured manual report equals ours value for value.
    let captured: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(MANUAL_REPORT).unwrap()).unwrap();
    assert_eq!(serde_json::to_value(&bundle.report).unwrap(), captured);
}

// ---------------------------------------------------------------------------
// The fixture manifest presented for approval
// ---------------------------------------------------------------------------

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

#[test]
fn the_fixture_manifest_records_the_approved_baselines() {
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(FIXTURE_MANIFEST).unwrap()).unwrap();
    assert_eq!(manifest["schema"], "fixture-directory-manifest/v1");
    assert_eq!(manifest["country"], "HN");
    assert_eq!(manifest["artifact_kind"], "merge-baseline");

    // The reference block records the full approval contract: engine-produced
    // baselines (never presented as preservation of a legacy implementation),
    // originally up for business review and approved by the owner on
    // 2026-12-03 with both observed outcomes accepted.
    let approval = manifest["reference"]["approval"].as_str().unwrap();
    assert!(
        approval.contains("APPROVED by the business owner"),
        "{approval}"
    );
    assert!(approval.contains("business review"), "{approval}");
    assert!(approval.contains("not preservation"), "{approval}");

    // Every recorded sha256 is well-formed...
    for entry in manifest["inputs"]
        .as_array()
        .expect("recorded inputs")
        .iter()
        .chain(manifest["files"].as_array().expect("recorded files"))
    {
        assert!(is_sha256(entry["sha256"].as_str().unwrap()));
    }

    // The manifest's sizes were captured from a Windows working copy
    // (CRLF, core.autocrlf=true); a fresh clone checks the same content
    // out as LF, and untracked originals keep whatever convention they
    // were created with. Accept the recorded size in either convention.
    // Known residual (accepted, advisory R4-3): a recorded size stale by
    // exactly the newline count matches the alternate convention, and the
    // manifest sha256 values are provenance records verified for format
    // only - they are convention-specific, so this size check is the
    // content gate that works in both checkout worlds.
    fn size_matches(raw: &[u8], recorded: u64) -> bool {
        let len = raw.len() as u64;
        if len == recorded {
            return true;
        }
        let crlf_pairs = raw.windows(2).filter(|pair| *pair == b"\r\n").count() as u64;
        if len - crlf_pairs == recorded {
            return true;
        }
        let bare_lf = raw
            .iter()
            .enumerate()
            .filter(|(index, byte)| **byte == b'\n' && (*index == 0 || raw[*index - 1] != b'\r'))
            .count() as u64;
        len + bare_lf == recorded
    }

    // ...every input is one of the four sources, and the two copied staging
    // inputs are byte-identical to the read-only originals.
    let fixture_dir = PathBuf::from(FIXTURE_DIR);
    let repo_root = fixture_dir.join("..").join("..").join("..");
    let mut input_paths: Vec<String> = Vec::new();
    for entry in manifest["inputs"].as_array().unwrap() {
        let path = entry["path"].as_str().unwrap().to_string();
        input_paths.push(path.clone());
        let source = repo_root.join(&path);
        // The STAGINGSTORE originals are deliberately gitignored local
        // artifacts (.gitignore:23): a fresh clone (CI) carries only the
        // byte-identical tracked copies in the fixture directory, which the
        // files[] pass below existence- and size-verifies. When the originals
        // are present (a working copy), prove the copies match them byte
        // for byte.
        let bytes = match std::fs::read(&source) {
            Ok(bytes) => bytes,
            // Only a genuinely absent original may skip: the STAGINGSTORE
            // originals are gitignored (.gitignore:23) and absent in fresh
            // clones by design.
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
            // Any other read failure (permissions, transient I/O) must stay
            // loud, like the baseline unwrap did.
            Err(err) => panic!("reading recorded input {path}: {err}"),
        };
        assert!(
            size_matches(&bytes, entry["bytes"].as_u64().unwrap()),
            "recorded size for {path}"
        );
        if path.starts_with("STAGINGSTORE/") {
            let copied = fixture_dir.join(source.file_name().unwrap());
            assert_eq!(
                std::fs::read(&copied).unwrap(),
                bytes,
                "the in-fixture copy must match {path}"
            );
        }
    }
    assert_eq!(
        input_paths,
        [
            "STAGINGSTORE/back_master_HN.xml",
            "STAGINGSTORE/backup_storefront_HN.xml",
            "fixtures/hn/current-generated/HN-cargaX-master.xml",
            "fixtures/hn/current-generated/HN-cargaX-sales.xml"
        ]
    );

    // Every recorded file exists in the fixture directory with the
    // recorded byte size, and the list is exactly the captured set.
    let mut recorded: Vec<String> = Vec::new();
    for entry in manifest["files"].as_array().unwrap() {
        let path = entry["path"].as_str().unwrap().to_string();
        recorded.push(path.clone());
        let bytes = std::fs::read(fixture_dir.join(&path)).unwrap();
        assert!(
            size_matches(&bytes, entry["bytes"].as_u64().unwrap()),
            "recorded size for {path}"
        );
    }
    assert_eq!(
        recorded,
        [
            "back_master_HN.xml",
            "backup_storefront_HN.xml",
            "HN-2026-12-01-master.xml",
            "HN-2026-12-01-sales.xml",
            "reporte-staging.json",
            "manual/HN-2026-12-01-master.xml",
            "manual/HN-2026-12-01-sales.xml",
            "manual/reporte-staging.json"
        ]
    );

    // The pinned structure the approval decision rides on.
    let counts = &manifest["reference"]["counts"];
    assert_eq!(counts["master_products"], 155);
    assert_eq!(counts["sales_categories"], 391);
    assert_eq!(counts["sales_assignments"], 293);
    assert_eq!(counts["staging_categories_added"], 352);
    assert_eq!(counts["staging_assignments_added"], 0);
    assert_eq!(counts["images_changes_rejected_manual"], 1);
}
