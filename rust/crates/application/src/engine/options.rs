use catalog_countries::rules::Rules;
use catalog_domain::{ProductRow, is_empty};
use std::collections::HashSet;

/// One `option-value` payload shared by the concrete and shared option forms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionValue {
    pub value_id: String,
    pub display: String,
    pub price: String,
    pub default: bool,
    pub product_id_modifier: Option<String>,
}

/// A product-specific `<option>` (phones for a plan, plans for a phone).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductOption {
    pub option_id: String,
    pub sort_mode: Option<String>,
    pub values: Vec<OptionValue>,
}

/// A shared `<product-option>` group defined once in the reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedOptionGroup {
    pub option_id: &'static str,
    pub values: Vec<OptionValue>,
}

/// An entry of a product's `<options>` element: either a reference to a shared
/// group or a fully built concrete option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionEntry {
    Shared(&'static str),
    Concrete(ProductOption),
}

/// `formatear_precio` at `legacy/NI/ni_core_master_sales.py:34-46`: strip spaces,
/// treat a lone comma as the decimal separator, and render with two decimals.
pub fn format_price(raw: &str) -> Option<String> {
    if is_empty(raw) {
        return None;
    }
    let mut text = raw.trim().replace(' ', "");
    if text.contains(',') && text.contains('.') {
        text = text.replace(',', "");
    } else {
        text = text.replace(',', ".");
    }
    let value: f64 = text.parse().ok()?;
    Some(format!("{value:.2}"))
}

/// The option price for a relation row: the configured fixed price wins, as it
/// does at `legacy/NI/ni_core_master_sales.py:804-811`.
pub fn effective_option_price(row: &ProductRow, rules: &Rules) -> Option<String> {
    if !rules.fixed_option_price.is_empty() {
        return Some(rules.fixed_option_price.to_string());
    }
    format_price(row.get("OFFER_PRICE"))
}

/// The five shared option groups from `legacy/NI/ni_core_master_sales.py:1058-1084`.
/// The first value of each group is the default.
pub fn shared_options(rules: &Rules) -> Vec<SharedOptionGroup> {
    fn group(
        option_id: &'static str,
        values: &[(&'static str, &'static str, &'static str)],
    ) -> SharedOptionGroup {
        SharedOptionGroup {
            option_id,
            values: values
                .iter()
                .enumerate()
                .map(|(index, (code, name, price))| OptionValue {
                    value_id: (*code).to_string(),
                    display: (*name).to_string(),
                    price: (*price).to_string(),
                    default: index == 0,
                    product_id_modifier: None,
                })
                .collect(),
        }
    }

    vec![
        group(
            "prepagoOptions",
            &[("PRLN", "Línea Nueva", rules.prln_price)],
        ),
        group(
            "postpagoOptions",
            &[
                ("PPLN", "Línea Nueva", "0.00"),
                ("PPR", "Renueva tu equipo", "0.00"),
            ],
        ),
        group("mesesContratoOptions", &[("18", "18 meses", "0.00")]),
        group(
            "planConEquipoOptions",
            &[
                ("PCELN", "Línea nueva", "0.00"),
                ("PCERP", "Renueva tu plan", "0.00"),
            ],
        ),
        group(
            "planSinEquipoOptions",
            &[
                ("PSELN", "Línea nueva", "0.00"),
                ("PSER", "Renovación", "0.00"),
            ],
        ),
    ]
}

/// `create_plan_options_for_phone` at `legacy/NI/ni_core_master_sales.py:763-832`:
/// plans for one phone, filtered by payment term, deduplicated, defaulted from
/// the `DEFAULT` column, and priced with [`effective_option_price`].
pub fn plan_options_for_phone(
    item_code: &str,
    relations: &[ProductRow],
    plans: &[ProductRow],
    rules: &Rules,
) -> Option<ProductOption> {
    let related: Vec<&ProductRow> = relations
        .iter()
        .filter(|relation| relation.get("ITEM_CODE") == item_code)
        .collect();
    if related.is_empty() {
        return None;
    }

    let filtered: Vec<&ProductRow> = related
        .into_iter()
        .filter(|relation| relation.get("PAYMENT_TERM").trim() == rules.payment_term)
        .collect();

    let mut seen = HashSet::new();
    let mut unique: Vec<&ProductRow> = Vec::new();
    for relation in filtered {
        if seen.insert(relation.get("PLAN_CODE").to_string()) {
            unique.push(relation);
        }
    }

    if unique
        .first()
        .map(|row| row.has("DEFAULT"))
        .unwrap_or(false)
    {
        // Stable descending sort; an empty DEFAULT behaves like pandas' NaN and
        // therefore lands last in a descending order.
        unique.sort_by(|left, right| right.get("DEFAULT").cmp(left.get("DEFAULT")));
    }

    let plan_codes: Vec<&str> = plans.iter().map(|plan| plan.get("ITEM_CODE")).collect();
    let emitibles: Vec<String> = unique
        .iter()
        .map(|relation| relation.get("PLAN_CODE").to_string())
        .filter(|code| plan_codes.contains(&code.as_str()))
        .collect();

    let marked: Vec<String> = unique
        .iter()
        .filter(|relation| {
            let flag = relation.get("DEFAULT").trim();
            (flag == "1" || flag == "1.0") && plan_codes.contains(&relation.get("PLAN_CODE"))
        })
        .map(|relation| relation.get("PLAN_CODE").to_string())
        .collect();

    let plan_default = marked
        .first()
        .cloned()
        .or_else(|| emitibles.first().cloned());

    let mut values = Vec::new();
    for relation in &unique {
        let plan_code = relation.get("PLAN_CODE");
        if !plan_codes.contains(&plan_code) {
            continue;
        }
        let Some(price) = effective_option_price(relation, rules) else {
            continue;
        };
        let display = plans
            .iter()
            .find(|plan| plan.get("ITEM_CODE") == plan_code)
            .map(|plan| plan.get("NAME"))
            .filter(|name| !name.is_empty())
            .unwrap_or(plan_code)
            .to_string();

        values.push(OptionValue {
            value_id: plan_code.to_string(),
            display,
            price,
            default: plan_default.as_deref() == Some(plan_code),
            product_id_modifier: None,
        });
    }

    if values.is_empty() {
        return None;
    }
    if !values.iter().any(|value| value.default) {
        values[0].default = true;
    }

    Some(ProductOption {
        option_id: "planesPostpagoOptions".to_string(),
        sort_mode: Some("price".to_string()),
        values,
    })
}

/// `create_phone_options_for_plan` at `legacy/NI/ni_core_master_sales.py:834-902`:
/// parent phones first (the first one is the default), then their POSPAGO
/// children, all at a zero price.
pub fn phone_options_for_plan(
    plan_code: &str,
    relations: &[ProductRow],
    phones: &[ProductRow],
) -> Option<ProductOption> {
    let related: Vec<&ProductRow> = relations
        .iter()
        .filter(|relation| relation.get("PLAN_CODE") == plan_code)
        .collect();
    if related.is_empty() {
        return None;
    }

    let mut seen_relations = HashSet::new();
    let mut values: Vec<OptionValue> = Vec::new();
    let mut default_taken = false;

    for relation in related {
        if !seen_relations.insert(relation.get("ITEM_CODE").to_string()) {
            continue;
        }
        let phone_code = relation.get("ITEM_CODE");
        let Some(phone) = phones
            .iter()
            .find(|phone| phone.get("ITEM_CODE") == phone_code)
        else {
            continue;
        };
        let parent = phone.get("PRODUCT_CODE_TELV2");
        if parent.is_empty() {
            continue;
        }

        let is_default = !default_taken;
        default_taken = true;
        values.push(OptionValue {
            value_id: parent.to_string(),
            display: parent.to_string(),
            price: "0.00".to_string(),
            default: is_default,
            product_id_modifier: Some(parent.to_string()),
        });

        for child in phones.iter().filter(|phone| {
            phone.get("PRODUCT_CODE_TELV2") == parent
                && phone.get("ATTR_CONF_TIPOPRODUCTO") == "POSPAGO"
        }) {
            let child_code = child.get("ITEM_CODE");
            if !values.iter().any(|value| value.value_id == child_code) {
                values.push(OptionValue {
                    value_id: child_code.to_string(),
                    display: child_code.to_string(),
                    price: "0.00".to_string(),
                    default: false,
                    product_id_modifier: Some(child_code.to_string()),
                });
            }
        }
    }

    if values.is_empty() {
        return None;
    }

    Some(ProductOption {
        option_id: "planPostpagoTelefonoOptions".to_string(),
        sort_mode: Some("position".to_string()),
        values,
    })
}

/// `add_product_options` at `legacy/NI/ni_core_master_sales.py:904-934`.
///
/// Returns `None` when the product type gets no `<options>` element at all,
/// and `Some(entries)` when the element is present — possibly empty, which is
/// what an unrecognised `CLASIFICACION` produces in the reference.
pub fn product_options_for(
    row: &ProductRow,
    relations: &[ProductRow],
    plans: &[ProductRow],
    phones: &[ProductRow],
    rules: &Rules,
) -> Option<Vec<OptionEntry>> {
    let mut entries: Vec<OptionEntry> = Vec::new();

    match row.get("ATTR_CONF_TIPOPRODUCTO") {
        "POSPAGO" => {
            if let Some(option) =
                plan_options_for_phone(row.get("ITEM_CODE"), relations, plans, rules)
            {
                entries.push(OptionEntry::Concrete(option));
            }
            entries.push(OptionEntry::Shared("postpagoOptions"));
            entries.push(OptionEntry::Shared("mesesContratoOptions"));
        }
        "PREPAGO" => entries.push(OptionEntry::Shared("prepagoOptions")),
        "PLAN" => match row.get("CLASIFICACION") {
            "CON EQUIPO" => {
                if let Some(option) =
                    phone_options_for_plan(row.get("ITEM_CODE"), relations, phones)
                {
                    entries.push(OptionEntry::Concrete(option));
                }
                entries.push(OptionEntry::Shared("mesesContratoOptions"));
                entries.push(OptionEntry::Shared("planConEquipoOptions"));
            }
            "SIN EQUIPO" => {
                entries.push(OptionEntry::Shared("planSinEquipoOptions"));
                entries.push(OptionEntry::Shared("mesesContratoOptions"));
            }
            "CON Y SIN EQUIPO" => {
                if let Some(option) =
                    phone_options_for_plan(row.get("ITEM_CODE"), relations, phones)
                {
                    entries.push(OptionEntry::Concrete(option));
                }
                entries.push(OptionEntry::Shared("planConEquipoOptions"));
                entries.push(OptionEntry::Shared("planSinEquipoOptions"));
                entries.push(OptionEntry::Shared("mesesContratoOptions"));
            }
            _ => {}
        },
        _ => return None,
    }

    Some(entries)
}
