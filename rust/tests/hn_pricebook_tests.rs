//! HN price book parity (Stage 5 Task 6): both generated books match the
//! captured baselines canonically, and the price-selection rules mirror
//! `legacy/HN/hn_core_pricebook_inventory.py`.

use catalog_application::{
    WorkbookReader, engine::price_pair, engine::priced_products, engine::rows_normalized,
};
use catalog_domain::{Country, ProductRow, XmlDocument};
use catalog_infrastructure::{CalamineReader, canonicalize, compare, to_xml_string};
use std::path::Path;

const HN_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/source/source.xlsx"
);
const HN_LIST_BASELINE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/current-generated/HN-cargaX-pricebook-HNL_list_price.xml"
);
const HN_SALE_BASELINE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/current-generated/HN-cargaX-pricebook-HNL_sale_price.xml"
);

/// Reads the baseline the way the repository stores it (CRLF checkout → LF).
fn as_repository_text(xml: &str) -> String {
    xml.replace("\r\n", "\n")
}

fn priced() -> Vec<(String, catalog_application::engine::PricePair)> {
    let workbook = CalamineReader.read(Path::new(HN_SOURCE)).unwrap();
    let canonical = catalog_countries::canonical::CANONICAL_TABS;
    let mut rows = rows_normalized(workbook.sheet(canonical[0]).unwrap());
    rows.extend(rows_normalized(workbook.sheet(canonical[1]).unwrap()));
    priced_products(&rows)
}

fn generated_book(list: bool) -> String {
    let workbook = CalamineReader.read(Path::new(HN_SOURCE)).unwrap();
    let canonical = catalog_countries::canonical::CANONICAL_TABS;
    let mut rows = rows_normalized(workbook.sheet(canonical[0]).unwrap());
    rows.extend(rows_normalized(workbook.sheet(canonical[1]).unwrap()));
    let prices = priced_products(&rows);
    let rules = catalog_countries::rules_for(Country::Hn);
    let root = if list {
        catalog_application::engine::build_list_pricebook(&prices, rules)
    } else {
        catalog_application::engine::build_sale_pricebook(&prices, rules)
    };
    to_xml_string(&XmlDocument {
        declaration: true,
        root,
    })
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
fn generated_hn_list_pricebook_matches_the_baseline_canonically() {
    assert_canonical(&generated_book(true), HN_LIST_BASELINE);
}

#[test]
fn generated_hn_sale_pricebook_matches_the_baseline_canonically() {
    assert_canonical(&generated_book(false), HN_SALE_BASELINE);
}

/// A `ProductRow` with exactly the columns `price_pair` reads.
fn sku_row(kind: &str, list: &str, offer: &str) -> ProductRow {
    ProductRow::from_cells(
        &[
            "ITEM_CODE".to_string(),
            "ATTR_CONF_TIPOPRODUCTO".to_string(),
            "LIST_PRICE".to_string(),
            "OFFER_PRICE".to_string(),
        ],
        &[
            "SKU1".to_string(),
            kind.to_string(),
            list.to_string(),
            offer.to_string(),
        ],
    )
}

#[test]
fn the_price_selection_and_omitted_skus_follow_the_reference() {
    // `legacy/HN/hn_core_pricebook_inventory.py:32-46` (`precios_de`):
    //   POSPAGO: list = sale = OFFER or LIST, only when > 0
    //   PLAN:    list = sale = LIST or OFFER, only when > 0
    //   others:  LIST > OFFER > 0 -> (LIST, OFFER); otherwise the single
    //            price, only when > 0 (None = the SKU is omitted, :49-57)
    let pospago = price_pair(&sku_row("POSPAGO", "100.00", "80.00")).unwrap();
    assert_eq!(
        (pospago.list.as_str(), pospago.sale.as_str()),
        ("80.00", "80.00")
    );

    // A zero OFFER falls back to LIST (`precio = oferta or lista`, :38).
    let pospago_fallback = price_pair(&sku_row("POSPAGO", "100.00", "0")).unwrap();
    assert_eq!(
        (
            pospago_fallback.list.as_str(),
            pospago_fallback.sale.as_str()
        ),
        ("100.00", "100.00")
    );

    // No positive price at all omits the SKU (`:46`, audit line 110).
    let pospago_no_price = price_pair(&sku_row("POSPAGO", "0", "0"));
    assert!(pospago_no_price.is_none(), "a zero price omits the SKU");

    let plan = price_pair(&sku_row("PLAN", "50.00", "0")).unwrap();
    assert_eq!((plan.list.as_str(), plan.sale.as_str()), ("50.00", "50.00"));

    let prepago_split = price_pair(&sku_row("PREPAGO", "100.00", "80.00")).unwrap();
    assert_eq!(
        (prepago_split.list.as_str(), prepago_split.sale.as_str()),
        ("100.00", "80.00")
    );

    let prepago_single = price_pair(&sku_row("PREPAGO", "100.00", "0")).unwrap();
    assert_eq!(
        (prepago_single.list.as_str(), prepago_single.sale.as_str()),
        ("100.00", "100.00")
    );

    // The books carry exactly the priced SKUs (`:6-15`, `:71-73`): every
    // table id is a priced key, and every priced key has a table in each book.
    let prices = priced();
    let priced_ids: Vec<&str> = prices.iter().map(|(id, _)| id.as_str()).collect();
    for path in [HN_LIST_BASELINE, HN_SALE_BASELINE] {
        let book = std::fs::read_to_string(path).unwrap();
        let root = catalog_infrastructure::parse_xml(&as_repository_text(&book)).unwrap();
        let tables: Vec<String> = root
            .children
            .iter()
            .filter(|c| c.name == "pricebook")
            .flat_map(|book| book.children.iter())
            .find(|c| c.name == "price-tables")
            .map(|tables| {
                tables
                    .children
                    .iter()
                    .filter(|c| c.name == "price-table")
                    .filter_map(|c| {
                        c.attributes
                            .iter()
                            .find(|(k, _)| k == "product-id")
                            .map(|(_, v)| v.clone())
                    })
                    .collect()
            })
            .unwrap_or_default();
        let table_ids: std::collections::BTreeSet<String> = tables.into_iter().collect();
        let priced_set: std::collections::BTreeSet<String> =
            priced_ids.iter().map(|id| (*id).to_string()).collect();
        assert_eq!(table_ids, priced_set, "tables in {path}");
    }
}
