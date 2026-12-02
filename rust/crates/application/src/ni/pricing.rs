use crate::ni::format_price;
use catalog_domain::ProductRow;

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
    match row.get("ATTR_CONF_TIPOPRODUCTO") {
        "POSPAGO" => format_price(row.get("OFFER_PRICE")).map(|sale| PricePair {
            list: sale.clone(),
            sale,
        }),
        "PLAN" => format_price(row.get("LIST_PRICE")).map(|list| PricePair {
            sale: list.clone(),
            list,
        }),
        _ => split_pair(row),
    }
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
pub fn priced_products(rows: &[ProductRow]) -> Vec<(String, PricePair)> {
    rows.iter()
        .filter_map(|row| {
            let product_id = row.get("ITEM_CODE");
            if product_id.is_empty() {
                return None;
            }
            price_pair(row).map(|pair| (product_id.to_string(), pair))
        })
        .collect()
}
