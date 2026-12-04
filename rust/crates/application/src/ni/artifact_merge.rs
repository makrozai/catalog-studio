//! NI price book and inventory merge.
//!
//! The reference Python has no pricebook/inventory merge, so these functions
//! implement the approved behavior from
//! `docs/audit/2026-12-02-ni-pricebook-inventory-baseline.md:77-91` and the
//! stock policy approved on 2026-12-02: only `<price-tables>` / `<records>`
//! are touched — headers, roots, and namespaces stay exactly as the baseline
//! has them. Everything is keyed by `product-id`:
//!
//! - Sheet-covered record whose value differs from the baseline → updated,
//! - Sheet record missing from the baseline → appended at the end of the
//!   container in clean-file order,
//! - everything else in the baseline → byte-preserved.
//!
//! The three counters per artifact are exhaustive, so they explain every
//! output difference (Stage 4 exit-gate line 6).

use crate::merge_review::{Decision, DecisionJournal, EntityId, MergeSource, ProposedChange};
use catalog_domain::XmlNode;
use catalog_domain::xml_tree::insert_in_order;
use std::collections::{HashMap, HashSet};

/// The inventory record child order from the approved baseline; `allocation`
/// inserts before `allocation-timestamp` when the record lacked one.
const RECORD_ORDER: &[&str] = &[
    "allocation",
    "allocation-timestamp",
    "perpetual",
    "preorder-backorder-handling",
    "ats",
    "on-order",
    "turnover",
];

/// Counters for one price book. Exhaustive: `actualizados + preservados`
/// equals the baseline's record count, `agregados` the clean-only count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PricebookCounts {
    pub actualizados: u64,
    pub agregados: u64,
    pub preservados: u64,
}

/// Counters for the inventory list, with the same exhaustive contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InventoryCounts {
    pub actualizados: u64,
    pub agregados: u64,
    pub preservados: u64,
}

/// Merges the Sheet's prices into the baseline price book. The baseline
/// document is cloned; only its `<price-tables>` children change. Every
/// change is approved: this is the Stage 4A behavior.
pub fn merge_pricebook(clean: &XmlNode, baseline: &XmlNode) -> (XmlNode, PricebookCounts) {
    let mut decide = |_: &ProposedChange| Decision::Approved;
    let mut journal = DecisionJournal::new(&mut decide);
    merge_pricebook_decided(clean, baseline, MergeSource::PricebookList, &mut journal)
}

/// [`merge_pricebook`] with every application site routed through `journal`.
/// `source` labels the book: `PricebookList` for the list book,
/// `PricebookSale` for the sale book. A rejected update keeps the baseline
/// amounts and counts as preserved; a rejected addition is not appended and
/// not counted, so the counters always partition the output.
pub fn merge_pricebook_decided(
    clean: &XmlNode,
    baseline: &XmlNode,
    source: MergeSource,
    journal: &mut DecisionJournal<'_>,
) -> (XmlNode, PricebookCounts) {
    let mut out = baseline.clone();
    let (book, tables) = ensure_price_tables(&mut out);

    let clean_tables = price_tables_of(clean);
    let clean_by_id: HashMap<&str, &XmlNode> = clean_tables
        .iter()
        .map(|(id, table)| (id.as_str(), *table))
        .collect();

    let mut counts = PricebookCounts::default();
    let mut baseline_ids: HashSet<String> = HashSet::new();

    let container = &mut out.children[book].children[tables];
    let positions: Vec<usize> = container
        .children
        .iter()
        .enumerate()
        .filter(|(_, child)| child.name == "price-table")
        .map(|(index, _)| index)
        .collect();

    for position in positions {
        let pid = attr_of(&container.children[position], "product-id").map(String::from);
        let Some(pid) = pid else {
            // No id to match on: the record is still preserved as-is.
            counts.preservados += 1;
            continue;
        };
        baseline_ids.insert(pid.clone());
        let Some(clean_table) = clean_by_id.get(pid.as_str()) else {
            counts.preservados += 1;
            continue;
        };
        if amounts_of(&container.children[position]) == amounts_of(clean_table) {
            counts.preservados += 1;
            continue;
        }
        let change = ProposedChange {
            source,
            entity: EntityId::Product(pid.clone()),
            attribute: source.as_str().to_string(),
            kind: "updated",
            old: render_amounts(&amounts_of(&container.children[position])),
            proposed: render_amounts(&amounts_of(clean_table)),
        };
        if journal.ask(change) != Decision::Approved {
            counts.preservados += 1;
            continue;
        }
        // Sheet value differs: update in place, keeping the baseline's
        // position and everything except the amounts.
        let table = &mut container.children[position];
        table.children.retain(|child| child.name != "amount");
        for amount in clean_table
            .children
            .iter()
            .filter(|child| child.name == "amount")
        {
            table.children.push(amount.clone());
        }
        counts.actualizados += 1;
    }

    for (pid, clean_table) in &clean_tables {
        if baseline_ids.contains(pid) {
            continue;
        }
        let change = ProposedChange {
            source,
            entity: EntityId::Product((*pid).clone()),
            attribute: source.as_str().to_string(),
            kind: "added",
            old: String::new(),
            proposed: render_amounts(&amounts_of(clean_table)),
        };
        if journal.ask(change) != Decision::Approved {
            continue;
        }
        container.children.push((*clean_table).clone());
        counts.agregados += 1;
    }

    (out, counts)
}

/// Merges the Sheet's stock into the baseline inventory list. The baseline
/// document is cloned; only its `<records>` children change. Every change is
/// approved: this is the Stage 4A behavior.
///
/// When the clean record carries no `<allocation>` the baseline record stays
/// untouched (approved policy: never replace baseline stock with the Sheet's
/// empty value). When it does carry one and any stock value would change, the
/// record's `allocation`, `ats` (mirrors the allocation), and `perpetual`
/// (`false`) are set — the baseline's `allocation-timestamp` and every other
/// child are metadata and stay untouched. New records keep the clean shape,
/// which never carries an `allocation-timestamp`.
pub fn merge_inventory(clean: &XmlNode, baseline: &XmlNode) -> (XmlNode, InventoryCounts) {
    let mut decide = |_: &ProposedChange| Decision::Approved;
    let mut journal = DecisionJournal::new(&mut decide);
    merge_inventory_decided(clean, baseline, &mut journal)
}

/// [`merge_inventory`] with every application site routed through `journal`.
/// A rejected update keeps the baseline stock and counts as preserved; a
/// rejected addition is not appended and not counted, so the counters always
/// partition the output.
pub fn merge_inventory_decided(
    clean: &XmlNode,
    baseline: &XmlNode,
    journal: &mut DecisionJournal<'_>,
) -> (XmlNode, InventoryCounts) {
    let mut out = baseline.clone();
    let (list, records) = ensure_records(&mut out);

    let clean_records = records_of(clean);
    let clean_by_id: HashMap<&str, &XmlNode> = clean_records
        .iter()
        .map(|(id, record)| (id.as_str(), *record))
        .collect();

    let mut counts = InventoryCounts::default();
    let mut baseline_ids: HashSet<String> = HashSet::new();

    let container = &mut out.children[list].children[records];
    let positions: Vec<usize> = container
        .children
        .iter()
        .enumerate()
        .filter(|(_, child)| child.name == "record")
        .map(|(index, _)| index)
        .collect();

    for position in positions {
        let pid = attr_of(&container.children[position], "product-id").map(String::from);
        let Some(pid) = pid else {
            counts.preservados += 1;
            continue;
        };
        baseline_ids.insert(pid.clone());
        let Some(clean_record) = clean_by_id.get(pid.as_str()) else {
            counts.preservados += 1;
            continue;
        };
        let Some(sheet_allocation) = child_named(clean_record, "allocation") else {
            // The Sheet provides no stock: preserve the baseline record.
            counts.preservados += 1;
            continue;
        };
        let sheet_value = sheet_allocation.text.as_str();

        let record = &container.children[position];
        let changed = child_named(record, "allocation").map(|n| n.text.as_str())
            != Some(sheet_value)
            || child_named(record, "ats").map(|n| n.text.as_str()) != Some(sheet_value)
            || child_named(record, "perpetual").map(|n| n.text.as_str()) != Some("false");
        if !changed {
            counts.preservados += 1;
            continue;
        }

        let change = ProposedChange {
            source: MergeSource::Inventory,
            entity: EntityId::Product(pid.clone()),
            attribute: "stock".to_string(),
            kind: "updated",
            old: render_stock(record),
            proposed: format!("allocation={sheet_value}; ats={sheet_value}; perpetual=false"),
        };
        if journal.ask(change) != Decision::Approved {
            counts.preservados += 1;
            continue;
        }

        let record = &mut container.children[position];
        set_child_text(record, "allocation", sheet_value);
        set_child_text(record, "ats", sheet_value);
        set_child_text(record, "perpetual", "false");
        counts.actualizados += 1;
    }

    for (pid, clean_record) in &clean_records {
        if baseline_ids.contains(pid) {
            continue;
        }
        let change = ProposedChange {
            source: MergeSource::Inventory,
            entity: EntityId::Product((*pid).clone()),
            attribute: "stock".to_string(),
            kind: "added",
            old: String::new(),
            proposed: render_stock(clean_record),
        };
        if journal.ask(change) != Decision::Approved {
            continue;
        }
        container.children.push((*clean_record).clone());
        counts.agregados += 1;
    }

    (out, counts)
}

/// Sets a leaf child's text, inserting it in record order when the baseline
/// record lacks it (for example `allocation` before `allocation-timestamp`).
fn set_child_text(record: &mut XmlNode, name: &str, value: &str) {
    if let Some(child) = record.children.iter_mut().find(|c| c.name == name) {
        child.text = value.to_string();
    } else {
        insert_in_order(record, RECORD_ORDER, XmlNode::text_node(name, value));
    }
}

/// Index path to `<price-tables>` under the first `<pricebook>`, creating the
/// chain when absent so no clean record is silently dropped.
fn ensure_price_tables(out: &mut XmlNode) -> (usize, usize) {
    let book = match out.children.iter().position(|c| c.name == "pricebook") {
        Some(index) => index,
        None => {
            out.children.push(XmlNode::new("pricebook"));
            out.children.len() - 1
        }
    };
    let tables = match out.children[book]
        .children
        .iter()
        .position(|c| c.name == "price-tables")
    {
        Some(index) => index,
        None => {
            out.children[book]
                .children
                .push(XmlNode::new("price-tables"));
            out.children[book].children.len() - 1
        }
    };
    (book, tables)
}

/// Index path to `<records>` under the first `<inventory-list>`, creating the
/// chain when absent.
fn ensure_records(out: &mut XmlNode) -> (usize, usize) {
    let list = match out.children.iter().position(|c| c.name == "inventory-list") {
        Some(index) => index,
        None => {
            out.children.push(XmlNode::new("inventory-list"));
            out.children.len() - 1
        }
    };
    let records = match out.children[list]
        .children
        .iter()
        .position(|c| c.name == "records")
    {
        Some(index) => index,
        None => {
            out.children[list].children.push(XmlNode::new("records"));
            out.children[list].children.len() - 1
        }
    };
    (list, records)
}

/// The clean book's `(product-id, price-table)` pairs in document order.
fn price_tables_of(clean: &XmlNode) -> Vec<(String, &XmlNode)> {
    let Some(book) = child_named(clean, "pricebook") else {
        return Vec::new();
    };
    let Some(tables) = child_named(book, "price-tables") else {
        return Vec::new();
    };
    tables
        .children
        .iter()
        .filter(|child| child.name == "price-table")
        .map(|table| {
            (
                attr_of(table, "product-id").unwrap_or_default().to_string(),
                table,
            )
        })
        .collect()
}

/// The clean list's `(product-id, record)` pairs in document order.
fn records_of(clean: &XmlNode) -> Vec<(String, &XmlNode)> {
    let Some(list) = child_named(clean, "inventory-list") else {
        return Vec::new();
    };
    let Some(records) = child_named(list, "records") else {
        return Vec::new();
    };
    records
        .children
        .iter()
        .filter(|child| child.name == "record")
        .map(|record| {
            (
                attr_of(record, "product-id")
                    .unwrap_or_default()
                    .to_string(),
                record,
            )
        })
        .collect()
}

/// The `(quantity, text)` of every `<amount>` child, in order — the price
/// book's comparable value.
fn amounts_of(table: &XmlNode) -> Vec<(String, String)> {
    table
        .children
        .iter()
        .filter(|child| child.name == "amount")
        .map(|amount| {
            (
                attr_of(amount, "quantity").unwrap_or_default().to_string(),
                amount.text.clone(),
            )
        })
        .collect()
}

/// The price table's comparable value for a decision: `quantity=text` per
/// `<amount>`, in document order, joined with `"\n"`.
fn render_amounts(amounts: &[(String, String)]) -> String {
    amounts
        .iter()
        .map(|(quantity, text)| format!("{quantity}={text}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The record's stock values for a decision:
/// `allocation=<v>; ats=<v>; perpetual=<v>`, `<none>` for an absent child.
fn render_stock(record: &XmlNode) -> String {
    let value = |name: &str| {
        child_named(record, name)
            .map(|node| node.text.as_str())
            .unwrap_or("<none>")
    };
    format!(
        "allocation={}; ats={}; perpetual={}",
        value("allocation"),
        value("ats"),
        value("perpetual")
    )
}

/// The first direct child named `name` — the reference's `el.find(q(tag))`.
fn child_named<'a>(node: &'a XmlNode, name: &str) -> Option<&'a XmlNode> {
    node.children.iter().find(|child| child.name == name)
}

/// The value of attribute `key` — the reference's `el.get(key)`.
fn attr_of<'a>(node: &'a XmlNode, key: &str) -> Option<&'a str> {
    node.attributes
        .iter()
        .find(|(candidate, _)| candidate == key)
        .map(|(_, value)| value.as_str())
}
