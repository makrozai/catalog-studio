//! HN's PhonePricingMatrix (Stage 5 Task 8): the custom objects
//! `legacy/HN/hn_core_phone_pricing.py` builds from the Sheet while Vlocity has no
//! HN SKUs yet. The reference states the amounts are NOT the official prices
//! (`:1-9`), so every generated object ships with [`PROVISIONAL_MARKER`] and
//! the clean bundle records the same marking in its manifest note.

use super::{GenerateError, rows_normalized, sheet};
use catalog_countries::rules::Rules;
use catalog_domain::{Workbook, XmlDocument, XmlNode, to_xml_string};
use std::collections::{HashMap, HashSet};

/// `hn_core_phone_pricing.py:28`: the only flow the matrix carries.
const TIPO_FLUJO: &str = "PCELN";

/// The marker placed before every generated object. The reference's warning
/// (`hn_core_phone_pricing.py:1-9`) says Vlocity remains the official source
/// and the sheet amounts are not the official ones; the comment is dropped by
/// canonicalization (`xml_canonical.rs:95`), so parity is unaffected while
/// the delivered file marks each object.
pub const PROVISIONAL_MARKER: &str = "<!-- PROVISIONAL: sheet-generated price; Vlocity remains the official source (legacy/HN/hn_core_phone_pricing.py:1-9) -->";

/// Builds the `<custom-objects>` document for these rules' payment term.
///
/// The port follows the reference exactly: postpaid relations on the
/// configured payment term whose plan carries a monthly price
/// (`hn_core_phone_pricing.py:44-51`), one object per
/// `(ITEM_CODE, PLAN_CODE)` keeping the first row, rows without
/// `OFFER_PRICE` omitted (`:58-60`), and the attribute set of `:70-81`.
/// Returns the serialized XML with the provisional marker injected before
/// each object.
pub fn build_phone_pricing(workbook: &Workbook, rules: &Rules) -> Result<String, GenerateError> {
    let equipment = sheet(workbook, catalog_countries::canonical::CANONICAL_TABS[0])?;
    let planes = sheet(workbook, catalog_countries::canonical::CANONICAL_TABS[1])?;
    let relations = sheet(workbook, catalog_countries::canonical::CANONICAL_TABS[2])?;

    // `pospago` (:44): equipment ITEM_CODEs of postpaid products. Empty ids
    // are dropped: pandas maps them to NaN ("nan"), which a relation's empty
    // id never matches either.
    let pospago: HashSet<String> = rows_normalized(equipment)
        .iter()
        .filter(|row| row.get("ATTR_CONF_TIPOPRODUCTO") == "POSPAGO")
        .map(|row| row.get("ITEM_CODE"))
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .collect();

    // `cargo_plan` (:45): plan ITEM_CODE -> monthly LIST_PRICE from the
    // planes sheet, deduplicated first-wins (`sin_duplicados`,
    // `hn_core_cabecera_master_sales.py:132-137`) and filtered to plans
    // only (`df_products_options`, `:150`). Membership keys decide which
    // relations are emitted; a `None` value only suppresses
    // FINAL_PLAN_PRICE (`:80-81`).
    let mut seen: HashSet<String> = HashSet::new();
    let cargo_plan: HashMap<String, Option<f64>> = rows_normalized(planes)
        .iter()
        .filter(|row| seen.insert(row.get("ITEM_CODE").to_string()))
        .filter(|row| !row.get("ITEM_CODE").is_empty())
        .filter(|row| row.get("ATTR_CONF_TIPOPRODUCTO") == "PLAN")
        .map(|row| (row.get("ITEM_CODE").to_string(), num(row.get("LIST_PRICE"))))
        .collect();

    let mut root = XmlNode::new("custom-objects");
    root.attr(
        "xmlns",
        "http://www.demandware.com/xml/impex/customobject/2006-10-31",
    );

    // `matriz` (:47-51): postpaid relations on this payment term whose plan
    // is known, one row per (ITEM_CODE, PLAN_CODE), worksheet order kept.
    let mut pairs: HashSet<(String, String)> = HashSet::new();
    for row in rows_normalized(relations) {
        let sku = row.get("ITEM_CODE");
        let plan = row.get("PLAN_CODE");
        if sku.is_empty()
            || plan.is_empty()
            || !pospago.contains(sku)
            || row.get("PAYMENT_TERM").trim() != rules.payment_term
            || !cargo_plan.contains_key(plan)
            || !pairs.insert((sku.to_string(), plan.to_string()))
        {
            continue;
        }

        // `:57-60`: a row without OFFER_PRICE is omitted entirely.
        let Some(oferta) = num(row.get("OFFER_PRICE")) else {
            continue;
        };
        let lista = num(row.get("LIST_PRICE"));
        let financiado = num(row.get("FINANCING"));

        // `:61`: the tmcode is the plan's central segment.
        let tmcode = plan.split('.').nth(1).unwrap_or(plan);
        let mut object = XmlNode::new("custom-object");
        object.attr("type-id", "PhonePricingMatrix");
        object.attr(
            "object-id",
            format!("{sku}-{tmcode}-{}-{TIPO_FLUJO}", rules.payment_term),
        );
        add_attribute(&mut object, "SKU", sku);
        add_attribute(&mut object, "SKUPLAN", plan);
        add_attribute(&mut object, "TERM", rules.payment_term);
        add_attribute(&mut object, "TIPO_FLUJO", TIPO_FLUJO);
        // `:74-76`: LISTPRICE falls back to OFFERPRICE; PRIMA mirrors OFFER.
        add_attribute(
            &mut object,
            "LISTPRICE",
            &format!("{:.2}", lista.unwrap_or(oferta)),
        );
        add_attribute(&mut object, "OFFERPRICE", &format!("{oferta:.2}"));
        add_attribute(&mut object, "PRIMA_PRICE", &format!("{oferta:.2}"));
        if let Some(financiado) = financiado {
            add_attribute(&mut object, "FINANCED_PRICE", &format!("{financiado:.2}"));
            add_attribute(
                &mut object,
                "TOTAL_PRICE_EQUIPMENT",
                &format!("{:.2}", oferta + financiado),
            );
        }
        if let Some(Some(cargo)) = cargo_plan.get(plan) {
            add_attribute(&mut object, "FINAL_PLAN_PRICE", &format!("{cargo:.2}"));
        }
        root.child(object);
    }

    let xml = to_xml_string(&XmlDocument {
        declaration: true,
        root,
    });
    // The marker precedes each object tag; the root (`<custom-objects `)
    // never matches the pattern, and attribute values are escaped.
    let replacement = format!("{PROVISIONAL_MARKER}\n  <custom-object ");
    Ok(xml.replace("<custom-object ", replacement.as_str()))
}

fn add_attribute(object: &mut XmlNode, id: &str, value: &str) {
    let mut attribute = XmlNode::text_node("object-attribute", value);
    attribute.attr("attribute-id", id);
    object.child(attribute);
}

/// `hn_core_phone_pricing.py:31-41` (`_num`): a usable number, or `None`
/// for empty strings, the reference's `vacio`/`nan` markers (Rust parses
/// "nan" as NaN, so the guards run first), and anything unparseable. The
/// comma rules match `_num`: thousands separators when both marks appear,
/// decimal commas otherwise.
fn num(raw: &str) -> Option<f64> {
    let mut text = raw.trim().replace(' ', "");
    if text.is_empty() || text.eq_ignore_ascii_case("vacio") || text.eq_ignore_ascii_case("nan") {
        return None;
    }
    if text.contains(',') && text.contains('.') {
        text = text.replace(',', "");
    } else {
        text = text.replace(',', ".");
    }
    text.parse::<f64>().ok()
}

#[cfg(test)]
mod tests {
    use super::num;

    #[test]
    fn num_mirrors_the_reference_parser() {
        assert_eq!(num("1733.99"), Some(1733.99));
        assert_eq!(num(" 18 "), Some(18.0));
        // Both marks present: the reference strips commas (`:37`), which is
        // the US thousands format — and parses the Spanish shape the same
        // way, so the port matches the reference exactly.
        assert_eq!(num("1,733.99"), Some(1733.99));
        assert_eq!(num("1.733,99"), Some(1.73399));
        assert_eq!(num(""), None);
        assert_eq!(num("vacio"), None);
        assert_eq!(num("NAN"), None);
        assert_eq!(num("abc"), None);
    }
}
