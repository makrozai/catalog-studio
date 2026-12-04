use super::price_pair;
use catalog_countries::rules::Rules;
use catalog_domain::{ProductRow, XmlNode};

pub const INVENTORY_NAMESPACE: &str = "http://www.demandware.com/xml/impex/inventory/2007-05-31";
pub const INVENTORY_LIST_ID: &str = "NI_ecomm_inventory";

/// One inventory record. `allocation` is `None` when the Sheet provides no
/// usable `ATTR_LIMITE_INVENTARIO`, which is what keeps clean generation from
/// inventing stock (approved policy, `docs/audit/2026-12-02-ni-pricebook-inventory-baseline.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryRecord {
    pub product_id: String,
    pub allocation: Option<String>,
    pub ats: String,
    pub perpetual: bool,
}

/// One record per Sheet product that carries a usable price, in worksheet
/// order, so the inventory list and both price books always cover the same set.
///
/// The allocation policy is per country: NI derives it from the Sheet's
/// `ATTR_LIMITE_INVENTARIO` and never invents stock (approved policy,
/// `docs/audit/2026-12-02-ni-pricebook-inventory-baseline.md`); HN's
/// reference seeds the fixed `INVENTARIO_ALLOCATION` for every priced SKU
/// and ignores the sheet column (`hn_core_pricebook_inventory.py:39,93-97`).
pub fn inventory_records(rows: &[ProductRow], rules: &Rules) -> Vec<InventoryRecord> {
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    rows.iter()
        .filter_map(|row| {
            let product_id = row.get("ITEM_CODE");
            if product_id.is_empty() || price_pair(row).is_none() {
                return None;
            }
            // One record per product, first priced row wins — the same rule
            // `priced_products` applies, so the books and the list cover the
            // same set exactly once.
            if !seen.insert(product_id.to_string()) {
                return None;
            }
            let allocation = match rules.inventory_allocation {
                Some(seed) => Some(seed.to_string()),
                None => allocation_from(row.get("ATTR_LIMITE_INVENTARIO")),
            };
            let ats = allocation.clone().unwrap_or_else(|| "0".to_string());
            let perpetual = rules.inventory_allocation.is_none() && allocation_is_absent(row);
            Some(InventoryRecord {
                product_id: product_id.to_string(),
                allocation,
                ats,
                perpetual,
            })
        })
        .collect()
}

/// A stock limit is an integer count. An absent, blank, or non-numeric value
/// means "no allocation" — never a fabricated default.
fn allocation_from(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    trimmed.parse::<i64>().ok().map(|value| value.to_string())
}

fn allocation_is_absent(row: &ProductRow) -> bool {
    allocation_from(row.get("ATTR_LIMITE_INVENTARIO")).is_none()
}

/// `<inventory>` document shaped after the approved
/// `ni-inventory-1-12-2026.xml` reference, with the header and record
/// profile taken from the country's rules: NI carries the full header and
/// `ats`/`on-order`/`turnover`; HN's reference emits the minimal shape its
/// baseline carries (`hn_core_pricebook_inventory.py:87-97`).
///
/// Deliberate structural difference: the reference carries an
/// `allocation-timestamp` on every record, but a real timestamp would make
/// repeated runs differ, and clean generation has no authoritative one.
pub fn build_inventory(records: &[InventoryRecord], rules: &Rules) -> XmlNode {
    let mut root = XmlNode::new("inventory");
    root.attr("xmlns", INVENTORY_NAMESPACE);

    let mut list = XmlNode::new("inventory-list");
    let mut header = XmlNode::new("header");
    header.attr("list-id", rules.inventory_list);
    header.child(XmlNode::text_node(
        "default-instock",
        rules.inventory_default_instock,
    ));
    header.child(XmlNode::text_node(
        "description",
        rules.inventory_description,
    ));
    if rules.inventory_full_header {
        header.child(XmlNode::text_node("use-bundle-inventory-only", "false"));
        header.child(XmlNode::text_node("on-order", "false"));
    }
    list.child(header);

    let mut records_node = XmlNode::new("records");
    for record in records {
        let mut node = XmlNode::new("record");
        node.attr("product-id", &record.product_id);
        if let Some(allocation) = &record.allocation {
            node.child(XmlNode::text_node("allocation", allocation));
        }
        node.child(XmlNode::text_node(
            "perpetual",
            if record.perpetual { "true" } else { "false" },
        ));
        node.child(XmlNode::text_node("preorder-backorder-handling", "none"));
        if rules.inventory_full_record {
            node.child(XmlNode::text_node("ats", &record.ats));
            node.child(XmlNode::text_node("on-order", "0"));
            node.child(XmlNode::text_node("turnover", "0"));
        }
        records_node.child(node);
    }
    list.child(records_node);

    root.child(list);
    root
}
