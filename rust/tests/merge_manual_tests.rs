//! Manual merge use cases (Stage 4B Task 4): the preview, the manual apply
//! with its `UNRESOLVED` guard, and the decision record in the report.

use catalog_application::merge_review::{Decision, EntityId, MergeReview, MergeSource};
use catalog_application::{
    ArtifactInputs, MergeInputs, XmlReader, merge_approve_all, merge_manual, merge_output_prefix,
    merge_preview, merge_preview_with_country,
};
use catalog_domain::{Country, XmlDocument, XmlNode, to_xml_string};
use catalog_infrastructure::{XmlFileReader, parse_xml};
use std::path::{Path, PathBuf};

const CLEAN_MASTER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/current-generated/NI-cargaX-master.xml"
);
const CLEAN_SALES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/current-generated/NI-cargaX-sales.xml"
);
const BASE_MASTER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/merge-baseline/backup_25-11-26_master_NI.xml"
);
const BASE_SALES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/merge-baseline/backup_25-11-26_storefront_NI.xml"
);
const HN_CLEAN_MASTER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/current-generated/HN-cargaX-master.xml"
);
const HN_CLEAN_SALES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/current-generated/HN-cargaX-sales.xml"
);
const HN_BASE_MASTER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/merge-baseline/back_master_HN.xml"
);
const HN_BASE_SALES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/merge-baseline/backup_storefront_HN.xml"
);

/// The four catalog fixture inputs (the pair that reproduces the approved
/// merge baseline), without artifacts.
fn catalog_inputs() -> MergeInputs {
    MergeInputs {
        generated_master: PathBuf::from(CLEAN_MASTER),
        generated_sales: PathBuf::from(CLEAN_SALES),
        baseline_master: PathBuf::from(BASE_MASTER),
        baseline_sales: PathBuf::from(BASE_SALES),
        artifacts: None,
    }
}

/// The four HN catalog fixture inputs, without artifacts.
fn hn_inputs() -> MergeInputs {
    MergeInputs {
        generated_master: PathBuf::from(HN_CLEAN_MASTER),
        generated_sales: PathBuf::from(HN_CLEAN_SALES),
        baseline_master: PathBuf::from(HN_BASE_MASTER),
        baseline_sales: PathBuf::from(HN_BASE_SALES),
        artifacts: None,
    }
}

#[test]
fn the_preview_derives_the_output_prefix_from_the_inputs_country() {
    // R3-derived-prefix-coverage: the pushed Salida/Resumen prefix must be
    // tied to the country the preview derives from its inputs, never a
    // silent NI default. Real HN fixtures -> HN rules prefix; NI -> NI.
    let (_, ni) = merge_preview_with_country(&XmlFileReader, &catalog_inputs()).unwrap();
    assert_eq!(ni, Country::Ni);
    assert_eq!(merge_output_prefix(ni), "NI-cargaX");

    let (_, hn) = merge_preview_with_country(&XmlFileReader, &hn_inputs()).unwrap();
    assert_eq!(hn, Country::Hn);
    assert_eq!(merge_output_prefix(hn), "HN-cargaX");
}

/// A minimal `<pricebooks>` document with one amount per table.
fn pricebook(tables: &[(&str, &str)]) -> XmlNode {
    let mut root = XmlNode::new("pricebooks");
    root.attr(
        "xmlns",
        "http://www.demandware.com/xml/impex/pricebook/2006-10-31",
    );
    let mut book = XmlNode::new("pricebook");
    let mut header = XmlNode::new("header");
    header.attr("pricebook-id", "ni-test");
    header.child(XmlNode::text_node("currency", "NIO"));
    book.child(header);
    let mut tables_node = XmlNode::new("price-tables");
    for &(product_id, amount) in tables {
        let mut table = XmlNode::new("price-table");
        table.attr("product-id", product_id);
        let mut amount_node = XmlNode::text_node("amount", amount);
        amount_node.attr("quantity", "1");
        table.child(amount_node);
        tables_node.child(table);
    }
    book.child(tables_node);
    root.child(book);
    root
}

/// A minimal `<inventory>` document with one record per entry.
fn inventory(records: &[(&str, Option<&str>)]) -> XmlNode {
    let mut root = XmlNode::new("inventory");
    root.attr(
        "xmlns",
        "http://www.demandware.com/xml/impex/inventory/2007-05-31",
    );
    let mut list = XmlNode::new("inventory-list");
    let mut header = XmlNode::new("header");
    header.attr("list-id", "ni-test");
    header.child(XmlNode::text_node("default-instock", "true"));
    list.child(header);
    let mut records_node = XmlNode::new("records");
    for &(product_id, allocation) in records {
        let mut node = XmlNode::new("record");
        node.attr("product-id", product_id);
        if let Some(value) = allocation {
            node.child(XmlNode::text_node("allocation", value));
            node.child(XmlNode::text_node("ats", value));
        }
        node.child(XmlNode::text_node("perpetual", "false"));
        records_node.child(node);
    }
    list.child(records_node);
    root.child(list);
    root
}

/// Six synthetic artifact files in `dir`, so all four merge sources run.
fn artifact_inputs(dir: &Path) -> ArtifactInputs {
    std::fs::create_dir_all(dir).unwrap();
    let write = |name: &str, root: &XmlNode| -> PathBuf {
        let path = dir.join(name);
        let body = to_xml_string(&XmlDocument {
            declaration: true,
            root: root.clone(),
        });
        std::fs::write(&path, body).unwrap();
        path
    };
    ArtifactInputs {
        clean_list: write(
            "clean-list.xml",
            &pricebook(&[("A", "100.00"), ("B", "150.00")]),
        ),
        clean_sale: write("clean-sale.xml", &pricebook(&[("A", "95.00")])),
        clean_inventory: write("clean-inventory.xml", &inventory(&[("A", Some("500"))])),
        baseline_list: write(
            "baseline-list.xml",
            &pricebook(&[("A", "100.00"), ("B", "200.00")]),
        ),
        baseline_sale: write("baseline-sale.xml", &pricebook(&[("A", "90.00")])),
        baseline_inventory: write("baseline-inventory.xml", &inventory(&[("A", Some("1000"))])),
    }
}

fn product<'a>(root: &'a XmlNode, pid: &str) -> &'a XmlNode {
    root.children
        .iter()
        .find(|c| c.name == "product" && attr_of(c, "product-id") == Some(pid))
        .unwrap_or_else(|| panic!("product {pid} not found"))
}

fn attr_of<'a>(node: &'a XmlNode, key: &str) -> Option<&'a str> {
    node.attributes
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn child_opt<'a>(node: &'a XmlNode, name: &str) -> Option<&'a XmlNode> {
    node.children.iter().find(|c| c.name == name)
}

#[test]
fn manual_all_approved_reproduces_approve_all_byte_for_byte() {
    let dir = std::env::temp_dir().join(format!("ni-manual-parity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut inputs = catalog_inputs();
    inputs.artifacts = Some(artifact_inputs(&dir));

    let reference = merge_approve_all(&XmlFileReader, &inputs, "run-1").unwrap();

    let changes = merge_preview(&XmlFileReader, &inputs).unwrap();
    let mut review = MergeReview::new(changes);
    review.set_global(Decision::Approved);
    let manual = merge_manual(&XmlFileReader, &inputs, "run-1", &review).unwrap();

    let _ = std::fs::remove_dir_all(&dir);

    // The importable files — and the merged artifacts — are byte-identical.
    assert_eq!(reference.files, manual.files);
    assert_eq!(reference.artifacts, manual.artifacts);

    // The reports differ only by the manual record.
    let mut manual_report = serde_json::to_value(&manual.report).unwrap();
    assert!(
        manual_report
            .as_object_mut()
            .unwrap()
            .remove("decisions")
            .is_some()
    );
    assert_eq!(
        serde_json::to_value(&reference.report).unwrap(),
        manual_report
    );

    // The manifests differ only by created_at (two separate runs).
    let mut reference_manifest = serde_json::to_value(&reference.manifest).unwrap();
    let mut manual_manifest = serde_json::to_value(&manual.manifest).unwrap();
    for manifest in [&mut reference_manifest, &mut manual_manifest] {
        manifest.as_object_mut().unwrap().remove("created_at");
    }
    assert_eq!(reference_manifest, manual_manifest);
}

#[test]
fn a_rejected_change_preserves_the_pre_merge_value_and_the_report_explains_it() {
    let changes = merge_preview(&XmlFileReader, &catalog_inputs()).unwrap();
    let target = changes
        .iter()
        .find(|change| change.source == MergeSource::Master && change.attribute == "images")
        .expect("the fixtures propose an images change")
        .clone();
    let pid = match &target.entity {
        EntityId::Product(id) => id.clone(),
        EntityId::Category(_) => panic!("images changes belong to products"),
    };

    let mut review = MergeReview::new(changes);
    // Approve everything, then reject this one change — the manual flow the
    // guard above requires to be complete.
    review.set_global(Decision::Approved);
    review.set_attribute(&target.entity.key(), &target.attribute, Decision::Rejected);
    let bundle = merge_manual(&XmlFileReader, &catalog_inputs(), "run-1", &review).unwrap();

    // The output keeps the clean <images> for that product...
    let manual_tree = parse_xml(&bundle.files[0].1).unwrap();
    let clean_tree = XmlFileReader.read(&PathBuf::from(CLEAN_MASTER)).unwrap();
    assert_eq!(
        child_opt(product(&manual_tree, &pid), "images"),
        child_opt(product(&clean_tree, &pid), "images"),
    );

    // ...the report stops claiming staging's won...
    assert!(!bundle.report.master.imagenes_de_staging.contains(&pid));

    // ...and the record lists the rejection.
    let record = bundle.report.decisions.as_ref().expect("the manual record");
    let resolved = record
        .resolved
        .iter()
        .find(|entry| entry.entity == format!("product:{pid}") && entry.attribute == "images")
        .expect("the rejection is recorded");
    assert_eq!(resolved.decision, "rejected");
}

#[test]
fn merge_manual_refuses_unresolved_decisions_with_unresolved() {
    let changes = merge_preview(&XmlFileReader, &catalog_inputs()).unwrap();
    assert!(!changes.is_empty());
    // Everything pending: nothing may be written.
    let review = MergeReview::new(changes);
    let error = merge_manual(&XmlFileReader, &catalog_inputs(), "run-1", &review).unwrap_err();
    assert_eq!(error.code(), "UNRESOLVED");
}

#[test]
fn the_decision_record_is_the_only_manual_report_difference() {
    let reference = merge_approve_all(&XmlFileReader, &catalog_inputs(), "run-1").unwrap();

    let changes = merge_preview(&XmlFileReader, &catalog_inputs()).unwrap();
    let mut review = MergeReview::new(changes);
    review.set_global(Decision::Approved);
    let manual = merge_manual(&XmlFileReader, &catalog_inputs(), "run-1", &review).unwrap();

    // Approve-all has no record at all.
    let reference_value = serde_json::to_value(&reference.report).unwrap();
    assert!(reference_value.get("decisions").is_none());

    // The manual report carries exactly the record's five fields, and the
    // global default resolved every change.
    let record = manual.report.decisions.as_ref().expect("the manual record");
    assert_eq!(record.mode, "manual");
    assert_eq!(record.global, "approved");
    assert!(record.entities.is_empty());
    assert!(record.overrides.is_empty());
    assert!(!record.resolved.is_empty());
    assert!(
        record
            .resolved
            .iter()
            .all(|entry| entry.decision == "approved")
    );

    // ...inside the same two-file bundle: the record adds no output.
    assert_eq!(manual.files.len(), 2);
    assert_eq!(manual.files[0].0, "NI-cargaX-master.xml");
    assert_eq!(manual.files[1].0, "NI-cargaX-sales.xml");
}

#[test]
fn merge_preview_lists_the_changes_in_document_order_and_is_repeatable() {
    let dir = std::env::temp_dir().join(format!("ni-manual-preview-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut inputs = catalog_inputs();
    inputs.artifacts = Some(artifact_inputs(&dir));

    let first = merge_preview(&XmlFileReader, &inputs).unwrap();
    let second = merge_preview(&XmlFileReader, &inputs).unwrap();
    let _ = std::fs::remove_dir_all(&dir);

    assert!(!first.is_empty());
    // Two runs over the same inputs produce the same list, order included.
    assert_eq!(first, second);

    // Every merge source is represented (the two price books are separate
    // sources), and every (entity key, attribute) pair is unique — the
    // decision contract the review's maps rely on.
    for source in [
        MergeSource::Master,
        MergeSource::Sales,
        MergeSource::PricebookList,
        MergeSource::PricebookSale,
        MergeSource::Inventory,
    ] {
        assert!(
            first.iter().any(|change| change.source == source),
            "no change from {:?}",
            source
        );
    }
    let mut keys: Vec<String> = first
        .iter()
        .map(|change| format!("{}|{}", change.entity.key(), change.attribute))
        .collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), first.len());
}

#[test]
fn merge_preview_reports_missing_inputs() {
    let mut inputs = catalog_inputs();
    inputs.generated_master = std::env::temp_dir().join("definitely-missing-stage4b.xml");
    let error = merge_preview(&XmlFileReader, &inputs).unwrap_err();
    assert_eq!(error.code(), "MISSING_INPUT");
}

#[test]
fn merge_manual_reads_nothing_while_any_decision_is_pending() {
    // 4B review minor: the UNRESOLVED guard was pinned as an error but not
    // as ordering - this spy proves the guard runs before the first read.
    struct CountingReader {
        reads: std::cell::Cell<usize>,
    }
    impl XmlReader for CountingReader {
        fn read(&self, path: &Path) -> Result<XmlNode, catalog_domain::ReadError> {
            self.reads.set(self.reads.get() + 1);
            XmlFileReader.read(path)
        }
    }

    let changes = merge_preview(&XmlFileReader, &catalog_inputs()).unwrap();
    let reader = CountingReader {
        reads: std::cell::Cell::new(0),
    };
    let review = MergeReview::new(changes);
    let error = merge_manual(&reader, &catalog_inputs(), "run-1", &review).unwrap_err();
    assert_eq!(error.code(), "UNRESOLVED");
    assert_eq!(
        reader.reads.get(),
        0,
        "the UNRESOLVED guard runs before any read"
    );
}
