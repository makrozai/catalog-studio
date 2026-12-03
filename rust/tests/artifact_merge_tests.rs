//! NI price book and inventory merge tests.
//!
//! The reference Python has no pricebook/inventory merge to mirror, so the
//! synthetic tests pin the approved behavior
//! (`docs/audit/2026-12-02-ni-pricebook-inventory-baseline.md:77-91`), and one
//! integration test runs the merge over the real Sheet and BM fixtures.

use catalog_application::engine::artifact_merge::{
    InventoryCounts, PricebookCounts, merge_inventory, merge_inventory_decided, merge_pricebook,
    merge_pricebook_decided,
};
use catalog_application::engine::{INVENTORY_LIST_ID, LIST_PRICEBOOK_ID, SALE_PRICEBOOK_ID};
use catalog_application::merge_review::{
    Decision, DecisionJournal, EntityId, LoggedChange, MergeSource, ProposedChange,
};
use catalog_application::{ArtifactInputs, MergeInputs, XmlReader, merge_approve_all};
use catalog_countries::rules;
use catalog_domain::{ArtifactReport, XmlDocument, XmlNode, to_xml_string};
use catalog_infrastructure::XmlFileReader;
use std::path::{Path, PathBuf};

const NI_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/source/source.xlsx"
);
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
const BM_LIST: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/current-bm/ni-list-price-1-12-2026.xml"
);
const BM_SALE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/current-bm/ni-sale-price-1-12-2026.xml"
);
const BM_INVENTORY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/current-bm/ni-inventory-1-12-2026.xml"
);

const PRICEBOOK_NS: &str = "http://www.demandware.com/xml/impex/pricebook/2006-10-31";
const INVENTORY_NS: &str = "http://www.demandware.com/xml/impex/inventory/2007-05-31";
const TIMESTAMP: &str = "2025-11-12T22:34:13.000Z";

// ---------------------------------------------------------------------------
// Synthetic builders
// ---------------------------------------------------------------------------

/// `<pricebooks>` with one header and `tables` as `(product-id, amount)`.
fn pricebook(header_id: &str, tables: &[(&str, &str)]) -> XmlNode {
    let mut root = XmlNode::new("pricebooks");
    root.attr("xmlns", PRICEBOOK_NS);

    let mut book = XmlNode::new("pricebook");
    let mut header = XmlNode::new("header");
    header.attr("pricebook-id", header_id);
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

/// One inventory record. `timestamp: None` mirrors the clean shape (never a
/// fabricated timestamp); the BM baseline always carries one.
struct Record<'a> {
    product_id: &'a str,
    allocation: Option<&'a str>,
    timestamp: Option<&'a str>,
    perpetual: &'a str,
    ats: &'a str,
}

fn baseline_record<'a>(
    product_id: &'a str,
    allocation: Option<&'a str>,
    ats: &'a str,
    perpetual: &'a str,
) -> Record<'a> {
    Record {
        product_id,
        allocation,
        timestamp: Some(TIMESTAMP),
        perpetual,
        ats,
    }
}

fn clean_record<'a>(
    product_id: &'a str,
    allocation: Option<&'a str>,
    ats: &'a str,
    perpetual: &'a str,
) -> Record<'a> {
    Record {
        product_id,
        allocation,
        timestamp: None,
        perpetual,
        ats,
    }
}

/// `<inventory>` with the baseline record child order: `allocation`,
/// `allocation-timestamp`, `perpetual`, `preorder-backorder-handling`, `ats`,
/// `on-order`, `turnover`.
fn inventory(records: &[Record<'_>]) -> XmlNode {
    let mut root = XmlNode::new("inventory");
    root.attr("xmlns", INVENTORY_NS);

    let mut list = XmlNode::new("inventory-list");
    let mut header = XmlNode::new("header");
    header.attr("list-id", INVENTORY_LIST_ID);
    header.child(XmlNode::text_node("default-instock", "true"));
    list.child(header);

    let mut records_node = XmlNode::new("records");
    for record in records {
        let mut node = XmlNode::new("record");
        node.attr("product-id", record.product_id);
        if let Some(allocation) = record.allocation {
            node.child(XmlNode::text_node("allocation", allocation));
        }
        if let Some(timestamp) = record.timestamp {
            node.child(XmlNode::text_node("allocation-timestamp", timestamp));
        }
        node.child(XmlNode::text_node("perpetual", record.perpetual));
        node.child(XmlNode::text_node("preorder-backorder-handling", "none"));
        node.child(XmlNode::text_node("ats", record.ats));
        node.child(XmlNode::text_node("on-order", "0"));
        node.child(XmlNode::text_node("turnover", "0"));
        records_node.child(node);
    }
    list.child(records_node);

    root.child(list);
    root
}

// ---------------------------------------------------------------------------
// Lookup helpers (the containers are grandchildren, so `by_id` does not reach)
// ---------------------------------------------------------------------------

fn child<'a>(node: &'a XmlNode, name: &str) -> Option<&'a XmlNode> {
    node.children.iter().find(|c| c.name == name)
}

fn attr_of<'a>(node: &'a XmlNode, key: &str) -> Option<&'a str> {
    node.attributes
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn price_tables(doc: &XmlNode) -> Option<&XmlNode> {
    child(doc, "pricebook").and_then(|book| child(book, "price-tables"))
}

fn records_of(doc: &XmlNode) -> Option<&XmlNode> {
    child(doc, "inventory-list").and_then(|list| child(list, "records"))
}

fn table_of<'a>(doc: &'a XmlNode, product_id: &str) -> Option<&'a XmlNode> {
    price_tables(doc)?
        .children
        .iter()
        .find(|c| c.name == "price-table" && attr_of(c, "product-id") == Some(product_id))
}

fn record_of<'a>(doc: &'a XmlNode, product_id: &str) -> Option<&'a XmlNode> {
    records_of(doc)?
        .children
        .iter()
        .find(|c| c.name == "record" && attr_of(c, "product-id") == Some(product_id))
}

fn amount_of(table: &XmlNode) -> &str {
    child(table, "amount")
        .map(|node| node.text.as_str())
        .unwrap_or("")
}

fn child_text<'a>(node: &'a XmlNode, name: &str) -> &'a str {
    child(node, name).map(|c| c.text.as_str()).unwrap_or("")
}

fn table_count(doc: &XmlNode) -> usize {
    price_tables(doc)
        .map(|tables| {
            tables
                .children
                .iter()
                .filter(|c| c.name == "price-table")
                .count()
        })
        .unwrap_or(0)
}

fn record_count(doc: &XmlNode) -> usize {
    records_of(doc)
        .map(|records| {
            records
                .children
                .iter()
                .filter(|c| c.name == "record")
                .count()
        })
        .unwrap_or(0)
}

fn table_ids(doc: &XmlNode) -> Vec<String> {
    price_tables(doc)
        .map(|tables| {
            tables
                .children
                .iter()
                .filter(|c| c.name == "price-table")
                .filter_map(|c| attr_of(c, "product-id").map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

fn record_ids(doc: &XmlNode) -> Vec<String> {
    records_of(doc)
        .map(|records| {
            records
                .children
                .iter()
                .filter(|c| c.name == "record")
                .filter_map(|c| attr_of(c, "product-id").map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Synthetic merge behavior
// ---------------------------------------------------------------------------

#[test]
fn a_differing_sheet_price_updates_the_baseline_amount() {
    let baseline = pricebook(LIST_PRICEBOOK_ID, &[("A", "100.00"), ("B", "200.00")]);
    let clean = pricebook(LIST_PRICEBOOK_ID, &[("A", "100.00"), ("B", "150.00")]);

    let (merged, counts) = merge_pricebook(&clean, &baseline);

    assert_eq!(amount_of(table_of(&merged, "A").unwrap()), "100.00");
    assert_eq!(amount_of(table_of(&merged, "B").unwrap()), "150.00");
    assert_eq!(counts.actualizados, 1);
    assert_eq!(counts.agregados, 0);
    assert_eq!(counts.preservados, 1);
}

#[test]
fn an_equal_sheet_price_leaves_the_baseline_record_untouched() {
    let baseline = pricebook(LIST_PRICEBOOK_ID, &[("A", "100.00"), ("B", "200.00")]);
    let clean = pricebook(LIST_PRICEBOOK_ID, &[("A", "100.00")]);

    let (merged, counts) = merge_pricebook(&clean, &baseline);

    // Nothing differed, so the merged document equals the baseline exactly.
    assert_eq!(merged, baseline);
    assert_eq!(counts.actualizados, 0);
    assert_eq!(counts.preservados, 2);
    assert_eq!(counts.agregados, 0);
}

#[test]
fn sheet_products_missing_from_the_baseline_are_appended() {
    let baseline = pricebook(LIST_PRICEBOOK_ID, &[("A", "100.00")]);
    let clean = pricebook(
        LIST_PRICEBOOK_ID,
        &[("A", "100.00"), ("D", "400.00"), ("E", "500.00")],
    );

    let (merged, counts) = merge_pricebook(&clean, &baseline);

    // Appended at the end of price-tables, in clean-file order.
    assert_eq!(table_ids(&merged), ["A", "D", "E"]);
    assert_eq!(amount_of(table_of(&merged, "D").unwrap()), "400.00");
    assert_eq!(counts.agregados, 2);
    assert_eq!(counts.actualizados, 0);
    assert_eq!(counts.preservados, 1);
}

#[test]
fn baseline_only_products_are_preserved_byte_for_byte() {
    let baseline = pricebook(LIST_PRICEBOOK_ID, &[("A", "100.00"), ("LEGACY", "42.00")]);
    let clean = pricebook(LIST_PRICEBOOK_ID, &[("A", "100.00")]);

    let (merged, counts) = merge_pricebook(&clean, &baseline);

    let before = table_of(&baseline, "LEGACY").unwrap();
    let after = table_of(&merged, "LEGACY").unwrap();
    assert_eq!(after, before);
    assert_eq!(counts.preservados, 2);
    assert_eq!(counts.actualizados, 0);
}

#[test]
fn headers_and_roots_are_never_touched() {
    // A distinctive baseline header; the clean book carries a different one.
    let baseline = pricebook(LIST_PRICEBOOK_ID, &[("A", "100.00")]);
    let header = child(&baseline, "pricebook")
        .and_then(|book| child(book, "header"))
        .unwrap()
        .clone();
    let baseline_root_attrs = baseline.attributes.clone();

    let clean = pricebook("OTHER_pricebook", &[("A", "999.99")]);

    let (merged, _counts) = merge_pricebook(&clean, &baseline);

    let merged_header = child(&merged, "pricebook")
        .and_then(|book| book.children.iter().find(|c| c.name == "header"))
        .unwrap();
    assert_eq!(merged_header, &header);
    assert_eq!(merged.name, baseline.name);
    assert_eq!(merged.attributes, baseline_root_attrs);
    // The Sheet's value still landed in the tables.
    assert_eq!(amount_of(table_of(&merged, "A").unwrap()), "999.99");
}

#[test]
fn inventory_allocation_is_updated_when_the_sheet_provides_one() {
    let baseline = inventory(&[
        baseline_record("R1", Some("1000"), "1000", "false"),
        baseline_record("R2", None, "0", "false"),
    ]);
    let clean = inventory(&[
        clean_record("R1", Some("500"), "500", "false"),
        clean_record("R2", Some("250"), "250", "false"),
    ]);

    let (merged, counts) = merge_inventory(&clean, &baseline);

    let r1 = record_of(&merged, "R1").unwrap();
    assert_eq!(child_text(r1, "allocation"), "500");
    assert_eq!(child_text(r1, "ats"), "500");
    assert_eq!(child_text(r1, "perpetual"), "false");
    // The baseline timestamp is metadata and survives the update.
    assert_eq!(child_text(r1, "allocation-timestamp"), TIMESTAMP);

    // R2's baseline record lacked <allocation>: it is inserted before the
    // timestamp, keeping the record child order.
    let r2 = record_of(&merged, "R2").unwrap();
    let names: Vec<&str> = r2.children.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "allocation",
            "allocation-timestamp",
            "perpetual",
            "preorder-backorder-handling",
            "ats",
            "on-order",
            "turnover"
        ]
    );
    assert_eq!(child_text(r2, "allocation"), "250");
    assert_eq!(child_text(r2, "ats"), "250");
    assert_eq!(child_text(r2, "allocation-timestamp"), TIMESTAMP);

    assert_eq!(counts.actualizados, 2);
    assert_eq!(counts.preservados, 0);
}

#[test]
fn inventory_allocation_is_preserved_when_the_sheet_stock_is_empty() {
    let baseline = inventory(&[baseline_record("K", Some("1000"), "1000", "false")]);
    // The Sheet carries no ATTR_LIMITE_INVENTARIO: no allocation, ats 0,
    // perpetual true. The baseline allocation must survive untouched.
    let clean = inventory(&[clean_record("K", None, "0", "true")]);

    let (merged, counts) = merge_inventory(&clean, &baseline);

    assert_eq!(
        record_of(&merged, "K").unwrap(),
        record_of(&baseline, "K").unwrap()
    );
    assert_eq!(counts.preservados, 1);
    assert_eq!(counts.actualizados, 0);
}

#[test]
fn a_new_inventory_record_uses_the_clean_shape_without_a_timestamp() {
    let baseline = inventory(&[baseline_record("K", Some("1000"), "1000", "false")]);
    let clean = inventory(&[
        clean_record("K", Some("1000"), "1000", "false"),
        clean_record("W", Some("75"), "75", "false"),
    ]);

    let (merged, counts) = merge_inventory(&clean, &baseline);

    let appended = record_of(&merged, "W").unwrap();
    assert_eq!(appended, record_of(&clean, "W").unwrap());
    assert!(child(appended, "allocation-timestamp").is_none());
    assert_eq!(child_text(appended, "allocation"), "75");
    assert_eq!(counts.agregados, 1);
    assert_eq!(counts.preservados, 1);
    assert_eq!(counts.actualizados, 0);
}

// ---------------------------------------------------------------------------
// Report counts through merge_approve_all (the wiring the plan asks for)
// ---------------------------------------------------------------------------

#[test]
fn the_report_counts_every_category_of_change_and_they_are_exhaustive() {
    let dir = std::env::temp_dir().join(format!("ni-artifact-merge-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // Two price books: list has an equal, a differing, and a baseline-only
    // product plus one new; sale differs on its only product.
    let baseline_list = pricebook(
        LIST_PRICEBOOK_ID,
        &[("A", "100.00"), ("B", "200.00"), ("C", "300.00")],
    );
    let clean_list = pricebook(
        LIST_PRICEBOOK_ID,
        &[("A", "100.00"), ("B", "150.00"), ("D", "400.00")],
    );
    let baseline_sale = pricebook(SALE_PRICEBOOK_ID, &[("A", "90.00")]);
    let clean_sale = pricebook(SALE_PRICEBOOK_ID, &[("A", "95.00")]);
    // Inventory: equal, differing, baseline-only; the new clean record has no
    // stock, so it is appended as-is.
    let baseline_inventory = inventory(&[
        baseline_record("X", Some("1000"), "1000", "false"),
        baseline_record("Y", Some("100"), "100", "false"),
        baseline_record("Z", None, "0", "false"),
    ]);
    let clean_inventory = inventory(&[
        clean_record("X", Some("1000"), "1000", "false"),
        clean_record("Y", Some("200"), "200", "false"),
        clean_record("W", None, "0", "true"),
    ]);

    let write = |name: &str, root: &XmlNode| -> PathBuf {
        let path = dir.join(name);
        let body = to_xml_string(&XmlDocument {
            declaration: true,
            root: root.clone(),
        });
        std::fs::write(&path, body).unwrap();
        path
    };
    let artifact_inputs = ArtifactInputs {
        clean_list: write("clean-list.xml", &clean_list),
        clean_sale: write("clean-sale.xml", &clean_sale),
        clean_inventory: write("clean-inventory.xml", &clean_inventory),
        baseline_list: write("baseline-list.xml", &baseline_list),
        baseline_sale: write("baseline-sale.xml", &baseline_sale),
        baseline_inventory: write("baseline-inventory.xml", &baseline_inventory),
    };

    let mut inputs = catalog_inputs();
    inputs.artifacts = Some(artifact_inputs);
    let bundle = merge_approve_all(&XmlFileReader, &inputs, "2026-12-01", "run-1").unwrap();

    let _ = std::fs::remove_dir_all(&dir);

    // Six counters, Spanish vocabulary, absent when no artifacts are given.
    assert_eq!(
        bundle.report.artifacts,
        Some(ArtifactReport {
            precios_actualizados: 2, // list B + sale A
            precios_agregados: 1,    // list D
            precios_preservados: 2,  // list A + list C
            stock_actualizados: 1,   // Y
            stock_agregados: 1,      // W
            stock_preservados: 2,    // X + Z
        })
    );

    // Exhaustive: the counters partition every baseline record, and the
    // "added" counters equal the clean records the baseline lacks.
    let artifacts = bundle.report.artifacts.as_ref().unwrap();
    assert_eq!(
        artifacts.precios_actualizados + artifacts.precios_preservados,
        (table_count(&baseline_list) + table_count(&baseline_sale)) as u64
    );
    let clean_only_prices = table_ids(&clean_list)
        .iter()
        .filter(|id| table_of(&baseline_list, id).is_none())
        .count()
        + table_ids(&clean_sale)
            .iter()
            .filter(|id| table_of(&baseline_sale, id).is_none())
            .count();
    assert_eq!(artifacts.precios_agregados, clean_only_prices as u64);
    assert_eq!(
        artifacts.stock_actualizados + artifacts.stock_preservados,
        record_count(&baseline_inventory) as u64
    );
    let clean_only_records = record_ids(&clean_inventory)
        .iter()
        .filter(|id| record_of(&baseline_inventory, id).is_none())
        .count();
    assert_eq!(artifacts.stock_agregados, clean_only_records as u64);

    // The three merged documents ride along with their names, and the six
    // artifact paths extend the manifest inputs.
    assert_eq!(
        bundle
            .artifacts
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        [
            "NI-2026-12-01-pricebook-list.xml",
            "NI-2026-12-01-pricebook-sale.xml",
            "NI-2026-12-01-inventory.xml",
        ]
    );
    assert_eq!(
        bundle.manifest.artifacts,
        bundle
            .artifacts
            .iter()
            .map(|(name, _)| name.clone())
            .collect::<Vec<String>>()
    );
    assert_eq!(bundle.manifest.inputs.len(), 10);
    // The catalog contract is unchanged: still exactly two importable files.
    assert_eq!(bundle.files.len(), 2);
}

/// The four catalog fixture inputs, shared by the tests that run the full
/// approve-all flow.
fn catalog_inputs() -> MergeInputs {
    MergeInputs {
        generated_master: PathBuf::from(CLEAN_MASTER),
        generated_sales: PathBuf::from(CLEAN_SALES),
        baseline_master: PathBuf::from(BASE_MASTER),
        baseline_sales: PathBuf::from(BASE_SALES),
        artifacts: None,
    }
}

// ---------------------------------------------------------------------------
// Real-fixture integration
// ---------------------------------------------------------------------------

#[test]
fn real_fixture_merge_covers_the_sheet_and_preserves_the_rest() {
    use catalog_application::WorkbookReader;
    use catalog_application::engine::{
        build_inventory, build_list_pricebook, build_sale_pricebook, inventory_records,
        priced_products, rows_normalized,
    };
    use catalog_infrastructure::CalamineReader;

    let workbook = CalamineReader.read(Path::new(NI_SOURCE)).unwrap();
    let mut rows = rows_normalized(&workbook.sheets[0]);
    rows.extend(rows_normalized(&workbook.sheets[1]));
    let prices = priced_products(&rows);
    let records = inventory_records(&rows, &rules::NI_RULES);

    let clean_list = build_list_pricebook(&prices, &rules::NI_RULES);
    let clean_sale = build_sale_pricebook(&prices, &rules::NI_RULES);
    let clean_inventory = build_inventory(&records, &rules::NI_RULES);
    let baseline_list = XmlFileReader.read(Path::new(BM_LIST)).unwrap();
    let baseline_sale = XmlFileReader.read(Path::new(BM_SALE)).unwrap();
    let baseline_inventory = XmlFileReader.read(Path::new(BM_INVENTORY)).unwrap();

    // Every Sheet-priced product is present with the Sheet's amount.
    let (merged_list, list_counts) = merge_pricebook(&clean_list, &baseline_list);
    for (product_id, pair) in &prices {
        let table = table_of(&merged_list, product_id)
            .unwrap_or_else(|| panic!("missing list table for {product_id}"));
        assert_eq!(amount_of(table), pair.list, "list amount for {product_id}");
    }

    let (merged_sale, sale_counts) = merge_pricebook(&clean_sale, &baseline_sale);
    for (product_id, pair) in &prices {
        let table = table_of(&merged_sale, product_id)
            .unwrap_or_else(|| panic!("missing sale table for {product_id}"));
        assert_eq!(amount_of(table), pair.sale, "sale amount for {product_id}");
    }

    // Every baseline product absent from the Sheet keeps its original amount.
    let sheet_ids: std::collections::HashSet<&str> =
        prices.iter().map(|(id, _)| id.as_str()).collect();
    for product_id in table_ids(&baseline_list) {
        if !sheet_ids.contains(product_id.as_str()) {
            assert_eq!(
                amount_of(table_of(&merged_list, &product_id).unwrap()),
                amount_of(table_of(&baseline_list, &product_id).unwrap()),
                "baseline-only list amount for {product_id}"
            );
        }
    }

    // Counts are exhaustive over both books.
    assert_eq!(
        list_counts.actualizados + list_counts.preservados,
        table_count(&baseline_list) as u64
    );
    assert_eq!(
        list_counts.agregados,
        prices
            .iter()
            .filter(|(id, _)| table_of(&baseline_list, id).is_none())
            .count() as u64
    );
    assert_eq!(
        sale_counts.actualizados + sale_counts.preservados,
        table_count(&baseline_sale) as u64
    );
    assert_eq!(
        sale_counts.agregados,
        prices
            .iter()
            .filter(|(id, _)| table_of(&baseline_sale, id).is_none())
            .count() as u64
    );

    // Inventory: the Sheet's ATTR_LIMITE_INVENTARIO is empty, so every
    // Sheet-covered baseline record keeps its baseline stock, and every new
    // Sheet product is added with perpetual=true and no <allocation>.
    let (merged_inventory, inventory_counts) =
        merge_inventory(&clean_inventory, &baseline_inventory);
    let baseline_ids: std::collections::HashSet<String> =
        record_ids(&baseline_inventory).into_iter().collect();
    for record in &records {
        match record_of(&merged_inventory, &record.product_id) {
            Some(merged_record) if baseline_ids.contains(&record.product_id) => {
                assert_eq!(
                    merged_record,
                    record_of(&baseline_inventory, &record.product_id).unwrap(),
                    "Sheet-covered baseline record {} must stay untouched",
                    record.product_id
                );
            }
            Some(merged_record) => {
                assert_eq!(
                    merged_record,
                    record_of(&clean_inventory, &record.product_id).unwrap(),
                    "new record {} must keep the clean shape",
                    record.product_id
                );
                assert_eq!(child_text(merged_record, "perpetual"), "true");
                assert!(child(merged_record, "allocation").is_none());
            }
            None => panic!("missing inventory record {}", record.product_id),
        }
    }
    assert_eq!(
        inventory_counts.actualizados + inventory_counts.preservados,
        record_count(&baseline_inventory) as u64
    );
    assert_eq!(
        inventory_counts.agregados,
        records
            .iter()
            .filter(|record| !baseline_ids.contains(&record.product_id))
            .count() as u64
    );
}

// ---------------------------------------------------------------------------
// Decision plumbing (Stage 4B Task 2)
// ---------------------------------------------------------------------------

/// Runs the decided price book merge and returns tree, counts, journal log.
fn decided_pricebook(
    clean: &XmlNode,
    baseline: &XmlNode,
    source: MergeSource,
    mut decide: impl FnMut(&ProposedChange) -> Decision,
) -> (XmlNode, PricebookCounts, Vec<LoggedChange>) {
    let mut journal = DecisionJournal::new(&mut decide);
    let (tree, counts) = merge_pricebook_decided(clean, baseline, source, &mut journal);
    (tree, counts, journal.into_entries())
}

/// Runs the decided inventory merge and returns tree, counts, journal log.
fn decided_inventory(
    clean: &XmlNode,
    baseline: &XmlNode,
    mut decide: impl FnMut(&ProposedChange) -> Decision,
) -> (XmlNode, InventoryCounts, Vec<LoggedChange>) {
    let mut journal = DecisionJournal::new(&mut decide);
    let (tree, counts) = merge_inventory_decided(clean, baseline, &mut journal);
    (tree, counts, journal.into_entries())
}

#[test]
fn all_approved_decisions_reproduce_the_current_artifact_output() {
    let baseline = pricebook(LIST_PRICEBOOK_ID, &[("A", "100.00"), ("B", "200.00")]);
    let clean = pricebook(
        LIST_PRICEBOOK_ID,
        &[("A", "100.00"), ("B", "150.00"), ("D", "400.00")],
    );
    let (reference, reference_counts) = merge_pricebook(&clean, &baseline);
    let (decided, decided_counts, entries) =
        decided_pricebook(&clean, &baseline, MergeSource::PricebookList, |_| {
            Decision::Approved
        });
    assert_eq!(reference, decided);
    assert_eq!(reference_counts, decided_counts);
    // Equal prices never become changes (the site compares first); the
    // differing update and the addition do.
    assert_eq!(entries.len(), 2);
    assert!(
        entries
            .iter()
            .all(|entry| entry.decision == Decision::Approved)
    );

    let baseline_inv = inventory(&[
        baseline_record("R1", Some("1000"), "1000", "false"),
        baseline_record("R2", None, "0", "false"),
    ]);
    let clean_inv = inventory(&[
        clean_record("R1", Some("500"), "500", "false"),
        clean_record("W", Some("75"), "75", "false"),
    ]);
    let (reference, reference_counts) = merge_inventory(&clean_inv, &baseline_inv);
    let (decided, decided_counts, entries) =
        decided_inventory(&clean_inv, &baseline_inv, |_| Decision::Approved);
    assert_eq!(reference, decided);
    assert_eq!(reference_counts, decided_counts);
    assert_eq!(entries.len(), 2);
    assert!(
        entries
            .iter()
            .all(|entry| entry.decision == Decision::Approved)
    );
}

#[test]
fn a_rejected_price_update_keeps_the_baseline_amount_and_counts_it_preserved() {
    let baseline = pricebook(LIST_PRICEBOOK_ID, &[("A", "100.00"), ("B", "200.00")]);
    let clean = pricebook(LIST_PRICEBOOK_ID, &[("A", "100.00"), ("B", "150.00")]);

    let (merged, counts, entries) =
        decided_pricebook(&clean, &baseline, MergeSource::PricebookList, |_| {
            Decision::Rejected
        });

    // The baseline amount survives and the counters stay exhaustive against
    // the output: nothing was updated, everything baseline-side is preserved.
    assert_eq!(amount_of(table_of(&merged, "B").unwrap()), "200.00");
    assert_eq!(counts.actualizados, 0);
    assert_eq!(counts.preservados, 2);
    assert_eq!(counts.agregados, 0);
    assert_eq!(
        counts.actualizados + counts.preservados,
        table_count(&baseline) as u64
    );

    let entry = entries
        .iter()
        .find(|entry| entry.change.entity == EntityId::Product("B".to_string()))
        .expect("the differing price was asked");
    assert_eq!(entry.decision, Decision::Rejected);
    assert_eq!(entry.change.kind, "updated");
    assert_eq!(entry.change.old, "1=200.00");
    assert_eq!(entry.change.proposed, "1=150.00");
    assert_eq!(entry.change.source, MergeSource::PricebookList);
}

#[test]
fn a_rejected_inventory_add_keeps_the_output_free_of_the_record() {
    let baseline = inventory(&[baseline_record("K", Some("1000"), "1000", "false")]);
    let clean = inventory(&[
        clean_record("K", Some("1000"), "1000", "false"),
        clean_record("W", Some("75"), "75", "false"),
    ]);

    let (merged, counts, entries) = decided_inventory(&clean, &baseline, |_| Decision::Rejected);

    assert!(record_of(&merged, "W").is_none());
    assert_eq!(counts.agregados, 0);
    assert_eq!(counts.actualizados, 0);
    assert_eq!(counts.preservados, 1);

    let entry = entries
        .iter()
        .find(|entry| entry.change.entity == EntityId::Product("W".to_string()))
        .expect("the new record was asked");
    assert_eq!(entry.decision, Decision::Rejected);
    assert_eq!(entry.change.kind, "added");
    assert_eq!(entry.change.old, "");
    assert_eq!(entry.change.source, MergeSource::Inventory);
}

#[test]
fn the_artifact_counters_partition_the_output_in_manual_mode() {
    // Prices: A equal (preserved), B differs (rejected -> preserved),
    // C baseline-only (preserved), D clean-only (approved -> added).
    let baseline_list = pricebook(
        LIST_PRICEBOOK_ID,
        &[("A", "100.00"), ("B", "200.00"), ("C", "300.00")],
    );
    let clean_list = pricebook(
        LIST_PRICEBOOK_ID,
        &[("A", "100.00"), ("B", "150.00"), ("D", "400.00")],
    );
    let (merged_list, list_counts, _entries) = decided_pricebook(
        &clean_list,
        &baseline_list,
        MergeSource::PricebookList,
        |change| {
            if change.entity == EntityId::Product("B".to_string()) {
                Decision::Rejected
            } else {
                Decision::Approved
            }
        },
    );
    assert_eq!(list_counts.actualizados, 0);
    assert_eq!(list_counts.preservados, 3);
    assert_eq!(list_counts.agregados, 1);
    assert_eq!(
        list_counts.actualizados + list_counts.preservados,
        table_count(&baseline_list) as u64
    );
    assert_eq!(table_ids(&merged_list), ["A", "B", "C", "D"]);
    assert_eq!(amount_of(table_of(&merged_list, "B").unwrap()), "200.00");

    // Stock: X equal, Y differs (rejected -> preserved), Z baseline-only,
    // W clean-only (approved -> added).
    let baseline_inv = inventory(&[
        baseline_record("X", Some("1000"), "1000", "false"),
        baseline_record("Y", Some("100"), "100", "false"),
        baseline_record("Z", None, "0", "false"),
    ]);
    let clean_inv = inventory(&[
        clean_record("X", Some("1000"), "1000", "false"),
        clean_record("Y", Some("200"), "200", "false"),
        clean_record("W", None, "0", "true"),
    ]);
    let (merged_inv, inv_counts, _entries) =
        decided_inventory(&clean_inv, &baseline_inv, |change| {
            if change.entity == EntityId::Product("Y".to_string()) {
                Decision::Rejected
            } else {
                Decision::Approved
            }
        });
    assert_eq!(inv_counts.actualizados, 0);
    assert_eq!(inv_counts.preservados, 3);
    assert_eq!(inv_counts.agregados, 1);
    assert_eq!(
        inv_counts.actualizados + inv_counts.preservados,
        record_count(&baseline_inv) as u64
    );
    assert!(record_of(&merged_inv, "W").is_some());
    assert_eq!(
        child_text(record_of(&merged_inv, "Y").unwrap(), "allocation"),
        "100"
    );
}
