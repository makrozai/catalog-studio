use catalog_application::engine::{InventoryRecord, build_inventory, inventory_records};
use catalog_countries::rules;
use catalog_domain::{ProductRow, XmlDocument, XmlNode, to_xml_string};

/// Test-side wrappers: the production signatures thread the country's
/// rules, and these tests pin NI's values through `rules::NI_RULES`.
fn ni_inventory_records(rows: &[ProductRow]) -> Vec<InventoryRecord> {
    inventory_records(rows, &rules::NI_RULES)
}

fn ni_build_inventory(records: &[InventoryRecord]) -> XmlNode {
    build_inventory(records, &rules::NI_RULES)
}

fn product_row(pairs: &[(&str, &str)]) -> ProductRow {
    let headers: Vec<String> = pairs.iter().map(|(key, _)| (*key).to_string()).collect();
    let cells: Vec<String> = pairs
        .iter()
        .map(|(_, value)| (*value).to_string())
        .collect();
    ProductRow::from_cells(&headers, &cells)
}

fn priced_row(extra: &[(&str, &str)]) -> ProductRow {
    let mut pairs = vec![
        ("ITEM_CODE", "A"),
        ("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
        ("LIST_PRICE", "100"),
        ("OFFER_PRICE", "90"),
    ];
    pairs.extend_from_slice(extra);
    product_row(&pairs)
}

#[test]
fn a_sheet_limit_becomes_the_allocation_and_the_ats_value() {
    let records = ni_inventory_records(&[priced_row(&[("ATTR_LIMITE_INVENTARIO", "1000")])]);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].allocation.as_deref(), Some("1000"));
    assert_eq!(records[0].ats, "1000");
    assert!(!records[0].perpetual);
}

#[test]
fn an_absent_limit_never_invents_stock() {
    let records = ni_inventory_records(&[priced_row(&[])]);
    assert_eq!(records.len(), 1);
    assert!(records[0].allocation.is_none());
    assert_eq!(records[0].ats, "0");
    assert!(records[0].perpetual);
}

#[test]
fn unpriced_products_get_no_inventory_record() {
    let records = ni_inventory_records(&[product_row(&[
        ("ITEM_CODE", "A"),
        ("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
        ("LIST_PRICE", ""),
        ("OFFER_PRICE", ""),
    ])]);
    assert!(records.is_empty());
}

#[test]
fn the_document_matches_the_reference_shape_without_a_timestamp() {
    let xml = to_xml_string(&XmlDocument {
        declaration: true,
        root: ni_build_inventory(&ni_inventory_records(&[priced_row(&[])])),
    });
    assert!(xml.contains(
        "<inventory xmlns=\"http://www.demandware.com/xml/impex/inventory/2007-05-31\">"
    ));
    assert!(xml.contains("list-id=\"NI_ecomm_inventory\""));
    assert!(xml.contains("<default-instock>true</default-instock>"));
    assert!(xml.contains("<description>NI Inventory List</description>"));
    assert!(xml.contains("<use-bundle-inventory-only>false</use-bundle-inventory-only>"));
    assert!(xml.contains("<perpetual>true</perpetual>"));
    assert!(xml.contains("<preorder-backorder-handling>none</preorder-backorder-handling>"));
    assert!(xml.contains("<ats>0</ats>"));
    assert!(xml.contains("<on-order>0</on-order>"));
    assert!(xml.contains("<turnover>0</turnover>"));
    // Intentional difference from the reference: a real timestamp would make
    // repeated runs differ, and the clean path has no authoritative one.
    assert!(!xml.contains("allocation-timestamp"));
}

#[test]
fn allocation_and_perpetual_follow_the_reference_correlation() {
    // In the approved reference exactly the allocation-less records are
    // perpetual: 2 without allocation and perpetual=true, 220 with and false.
    for (limit, expect_allocation, expect_perpetual) in [("1000", true, false), ("", false, true)] {
        let extra: Vec<(&str, &str)> = if limit.is_empty() {
            vec![]
        } else {
            vec![("ATTR_LIMITE_INVENTARIO", limit)]
        };
        let record = &ni_inventory_records(&[priced_row(&extra)])[0];
        assert_eq!(
            record.allocation.is_some(),
            expect_allocation,
            "limit {limit:?}"
        );
        assert_eq!(record.perpetual, expect_perpetual, "limit {limit:?}");
    }
}

#[test]
fn records_keep_worksheet_order() {
    let rows = vec![
        product_row(&[
            ("ITEM_CODE", "B"),
            ("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
            ("LIST_PRICE", "10"),
            ("OFFER_PRICE", "10"),
        ]),
        product_row(&[
            ("ITEM_CODE", "A"),
            ("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
            ("LIST_PRICE", "20"),
            ("OFFER_PRICE", "20"),
        ]),
    ];
    let records = ni_inventory_records(&rows);
    let ids: Vec<&str> = records
        .iter()
        .map(|record| record.product_id.as_str())
        .collect();
    assert_eq!(ids, vec!["B", "A"]);
}
