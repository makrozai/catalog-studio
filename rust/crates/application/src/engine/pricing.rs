use crate::engine::format_price;
use catalog_domain::ProductRow;
use std::collections::HashSet;

/// A list/sale price pair for one product, already normalized to two decimals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PricePair {
    pub list: String,
    pub sale: String,
}

/// The NI price-selection rule, reused verbatim from the HN pricebook rules at
/// `docs/audit/2026-12-01-business-rules-and-parity.md:107-109`:
///
/// - POSPAGO: list = sale = `OFFER_PRICE`.
/// - PLAN: list = sale = `LIST_PRICE`.
/// - PREPAGO / OTRO / PLANFIJO: `LIST_PRICE` and `OFFER_PRICE` when
///   `LIST_PRICE > OFFER_PRICE > 0`, otherwise both fall back to `OFFER_PRICE`
///   (or to `LIST_PRICE` when `OFFER_PRICE` is zero or absent).
/// - Only positive usable prices produce a record.
///
/// Returns `None` when no positive price can be derived, so the product is
/// omitted from both price books and from inventory.
pub fn price_pair(row: &ProductRow) -> Option<PricePair> {
    let list = format_price(row.get("LIST_PRICE"));
    let offer = format_price(row.get("OFFER_PRICE"));
    match row.get("ATTR_CONF_TIPOPRODUCTO") {
        // `precio = oferta or lista` (`legacy/HN/hn_core_pricebook_inventory.py:37-39`):
        // a zero or absent primary falls back to the other column, and only a
        // positive result produces a record (`:46`, audit line 110).
        "POSPAGO" => single_pair(&offer, &list),
        "PLAN" => single_pair(&list, &offer),
        _ => split_pair(row),
    }
}

/// The shared single-price branch: the first positive value wins, otherwise
/// the fallback, otherwise `None` (the SKU is omitted).
fn single_pair(primary: &Option<String>, fallback: &Option<String>) -> Option<PricePair> {
    let value = positive(primary).or_else(|| positive(fallback))?;
    Some(PricePair {
        list: value.clone(),
        sale: value,
    })
}

fn positive(price: &Option<String>) -> Option<String> {
    price
        .as_ref()
        .filter(|text| text.parse::<f64>().is_ok_and(|value| value > 0.0))
        .cloned()
}

fn split_pair(row: &ProductRow) -> Option<PricePair> {
    let list = format_price(row.get("LIST_PRICE"));
    let offer = format_price(row.get("OFFER_PRICE"));
    let as_number =
        |value: &Option<String>| value.as_ref().and_then(|text| text.parse::<f64>().ok());

    match (as_number(&list), as_number(&offer)) {
        (Some(list_value), Some(offer_value)) if list_value > offer_value && offer_value > 0.0 => {
            Some(PricePair {
                list: list.unwrap(),
                sale: offer.unwrap(),
            })
        }
        (_, Some(offer_value)) if offer_value > 0.0 => {
            let price = offer.unwrap();
            Some(PricePair {
                list: price.clone(),
                sale: price,
            })
        }
        (Some(list_value), _) if list_value > 0.0 => {
            let price = list.unwrap();
            Some(PricePair {
                sale: price.clone(),
                list: price,
            })
        }
        _ => None,
    }
}

/// Worksheet rows that carry a usable price, in worksheet order, keyed by
/// `ITEM_CODE`. Rows without a product id or without a price are skipped so
/// the price books and the inventory list always cover exactly the same set.
/// A repeated `ITEM_CODE` keeps its first priced row — the same first-wins
/// rule `dedup_by` applies to the equipment sheet (`sin_duplicados`,
/// `legacy/NI/ni_core_master_sales.py:123-129`), so the books carry one table per
/// product like the reference's `precios` dict.
pub fn priced_products(rows: &[ProductRow]) -> Vec<(String, PricePair)> {
    let mut seen: HashSet<String> = HashSet::new();
    rows.iter()
        .filter_map(|row| {
            let product_id = row.get("ITEM_CODE");
            if product_id.is_empty() {
                return None;
            }
            let pair = price_pair(row)?;
            seen.insert(product_id.to_string())
                .then_some((product_id.to_string(), pair))
        })
        .collect()
}
