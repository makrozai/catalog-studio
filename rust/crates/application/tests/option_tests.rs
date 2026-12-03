use catalog_application::engine::{
    OptionEntry, SharedOptionGroup, effective_option_price, format_price, phone_options_for_plan,
    plan_options_for_phone, product_options_for, shared_options,
};
use catalog_countries::rules;
use catalog_domain::ProductRow;

/// Test-side wrappers: the production signatures thread the country's
/// rules, and these tests pin NI's values through `rules::NI_RULES`.
fn plan_option(
    item_code: &str,
    relations: &[ProductRow],
    plans: &[ProductRow],
) -> Option<catalog_application::engine::ProductOption> {
    plan_options_for_phone(item_code, relations, plans, &rules::NI_RULES)
}

fn product_options(
    row: &ProductRow,
    relations: &[ProductRow],
    plans: &[ProductRow],
    phones: &[ProductRow],
) -> Option<Vec<OptionEntry>> {
    product_options_for(row, relations, plans, phones, &rules::NI_RULES)
}

fn product_row(pairs: &[(&str, &str)]) -> ProductRow {
    let headers: Vec<String> = pairs.iter().map(|(key, _)| (*key).to_string()).collect();
    let cells: Vec<String> = pairs
        .iter()
        .map(|(_, value)| (*value).to_string())
        .collect();
    ProductRow::from_cells(&headers, &cells)
}

fn relation(pairs: &[(&str, &str)]) -> ProductRow {
    product_row(pairs)
}

#[test]
fn price_formatting_normalizes_both_thousand_and_decimal_separators() {
    assert_eq!(format_price("1,234.5"), Some("1234.50".into()));
    assert_eq!(format_price("1234,5"), Some("1234.50".into()));
    assert_eq!(format_price("1000"), Some("1000.00".into()));
    assert_eq!(format_price("1 234,5"), Some("1234.50".into()));
    assert_eq!(format_price(""), None);
    assert_eq!(format_price("abc"), None);
}

#[test]
fn fixed_option_price_overrides_offer_price_when_configured() {
    assert_eq!(rules::NI_RULES.fixed_option_price, "666.00");
    let row = product_row(&[("ITEM_CODE", "A"), ("OFFER_PRICE", "999")]);
    assert_eq!(
        effective_option_price(&row, &rules::NI_RULES),
        Some("666.00".into())
    );
}

#[test]
fn shared_options_match_the_approved_groups_codes_and_prices() {
    let groups = shared_options(&rules::NI_RULES);
    let ids: Vec<&str> = groups.iter().map(|group| group.option_id).collect();
    assert_eq!(
        ids,
        vec![
            "prepagoOptions",
            "postpagoOptions",
            "mesesContratoOptions",
            "planConEquipoOptions",
            "planSinEquipoOptions",
        ]
    );

    let prln = &groups[0].values[0];
    assert_eq!(prln.value_id, "PRLN");
    assert_eq!(prln.display, "Línea Nueva");
    assert_eq!(prln.price, "60.00");
    assert!(prln.default);

    let postpago: Vec<&str> = groups[1]
        .values
        .iter()
        .map(|value| value.value_id.as_str())
        .collect();
    assert_eq!(postpago, vec!["PPLN", "PPR"]);
    assert!(groups[1].values.iter().all(|value| value.price == "0.00"));
    assert!(groups[1].values[0].default && !groups[1].values[1].default);

    let meses = &groups[2].values[0];
    assert_eq!(meses.value_id, "18");
    assert_eq!(meses.display, "18 meses");
    assert_eq!(meses.price, "0.00");

    let con: Vec<&str> = groups[3]
        .values
        .iter()
        .map(|value| value.value_id.as_str())
        .collect();
    assert_eq!(con, vec!["PCELN", "PCERP"]);
    let sin: Vec<&str> = groups[4]
        .values
        .iter()
        .map(|value| value.value_id.as_str())
        .collect();
    assert_eq!(sin, vec!["PSELN", "PSER"]);
}

#[test]
fn only_payment_term_18_relations_are_used_and_duplicated_plans_collapse() {
    let relations = vec![
        relation(&[
            ("ITEM_CODE", "A"),
            ("PLAN_CODE", "P1"),
            ("PAYMENT_TERM", "18"),
            ("OFFER_PRICE", "500"),
            ("DEFAULT", "1"),
        ]),
        relation(&[
            ("ITEM_CODE", "A"),
            ("PLAN_CODE", "P2"),
            ("PAYMENT_TERM", "12"),
            ("OFFER_PRICE", "700"),
            ("DEFAULT", ""),
        ]),
        relation(&[
            ("ITEM_CODE", "A"),
            ("PLAN_CODE", "P1"),
            ("PAYMENT_TERM", "18"),
            ("OFFER_PRICE", "999"),
            ("DEFAULT", ""),
        ]),
    ];
    let option = plan_option("A", &relations, &plans(&["P1", "P2"])).unwrap();
    assert_eq!(option.option_id, "planesPostpagoOptions");
    assert_eq!(option.sort_mode.as_deref(), Some("price"));
    assert_eq!(option.values.len(), 1);
    assert_eq!(option.values[0].value_id, "P1");
    assert_eq!(option.values[0].price, "666.00");
    assert!(option.values[0].default);
}

#[test]
fn a_plan_missing_from_the_plan_sheet_is_skipped_and_no_option_is_emitted() {
    let relations = vec![relation(&[
        ("ITEM_CODE", "A"),
        ("PLAN_CODE", "GHOST"),
        ("PAYMENT_TERM", "18"),
        ("OFFER_PRICE", "500"),
        ("DEFAULT", "1"),
    ])];
    assert!(plan_option("A", &relations, &plans(&["P1"])).is_none());
    assert!(plan_option("A", &[], &plans(&["P1"])).is_none());
}

#[test]
fn the_first_emitted_plan_becomes_default_when_none_is_marked() {
    let relations = vec![
        relation(&[
            ("ITEM_CODE", "A"),
            ("PLAN_CODE", "P2"),
            ("PAYMENT_TERM", "18"),
            ("OFFER_PRICE", "500"),
            ("DEFAULT", ""),
        ]),
        relation(&[
            ("ITEM_CODE", "A"),
            ("PLAN_CODE", "P1"),
            ("PAYMENT_TERM", "18"),
            ("OFFER_PRICE", "600"),
            ("DEFAULT", ""),
        ]),
    ];
    let option = plan_option("A", &relations, &plans(&["P1", "P2"])).unwrap();
    assert_eq!(option.values[0].value_id, "P2");
    assert!(option.values[0].default);
    assert_eq!(option.values[1].value_id, "P1");
    assert!(!option.values[1].default);
}

#[test]
fn phone_options_for_plan_emit_parents_then_children_at_zero_price() {
    let relations = vec![relation(&[("PLAN_CODE", "P1"), ("ITEM_CODE", "PH-1")])];
    let phones = vec![
        product_row(&[
            ("ITEM_CODE", "PH-1"),
            ("PRODUCT_CODE_TELV2", "PARENT-1"),
            ("ATTR_CONF_TIPOPRODUCTO", "POSPAGO"),
        ]),
        product_row(&[
            ("ITEM_CODE", "PH-2"),
            ("PRODUCT_CODE_TELV2", "PARENT-1"),
            ("ATTR_CONF_TIPOPRODUCTO", "POSPAGO"),
        ]),
    ];
    let option = phone_options_for_plan("P1", &relations, &phones).unwrap();
    assert_eq!(option.option_id, "planPostpagoTelefonoOptions");
    assert_eq!(option.sort_mode.as_deref(), Some("position"));
    let ids: Vec<&str> = option
        .values
        .iter()
        .map(|value| value.value_id.as_str())
        .collect();
    // Parent first, then every POSPAGO child sharing that parent code.
    assert_eq!(ids, vec!["PARENT-1", "PH-1", "PH-2"]);
    assert!(option.values.iter().all(|value| value.price == "0.00"));
    assert!(option.values[0].product_id_modifier.is_some());
    assert!(option.values[0].default && !option.values[1].default && !option.values[2].default);
}

#[test]
fn product_options_dispatch_follows_type_and_classification() {
    let no_relations: Vec<ProductRow> = vec![];
    let no_plans: Vec<ProductRow> = vec![];
    let no_phones: Vec<ProductRow> = vec![];

    let pospago = product_options(
        &product_row(&[("ATTR_CONF_TIPOPRODUCTO", "POSPAGO"), ("ITEM_CODE", "A")]),
        &no_relations,
        &no_plans,
        &no_phones,
    );
    assert_eq!(
        shared_ids(&pospago.unwrap()),
        vec!["postpagoOptions", "mesesContratoOptions"]
    );

    let prepago = product_options(
        &product_row(&[("ATTR_CONF_TIPOPRODUCTO", "PREPAGO")]),
        &no_relations,
        &no_plans,
        &no_phones,
    );
    assert_eq!(shared_ids(&prepago.unwrap()), vec!["prepagoOptions"]);

    let con_equipo = product_options(
        &product_row(&[
            ("ATTR_CONF_TIPOPRODUCTO", "PLAN"),
            ("CLASIFICACION", "CON EQUIPO"),
        ]),
        &no_relations,
        &no_plans,
        &no_phones,
    );
    assert_eq!(
        shared_ids(&con_equipo.unwrap()),
        vec!["mesesContratoOptions", "planConEquipoOptions"]
    );

    let sin_equipo = product_options(
        &product_row(&[
            ("ATTR_CONF_TIPOPRODUCTO", "PLAN"),
            ("CLASIFICACION", "SIN EQUIPO"),
        ]),
        &no_relations,
        &no_plans,
        &no_phones,
    );
    assert_eq!(
        shared_ids(&sin_equipo.unwrap()),
        vec!["planSinEquipoOptions", "mesesContratoOptions"]
    );

    let plan_fijo = product_options(
        &product_row(&[("ATTR_CONF_TIPOPRODUCTO", "PLANFIJO")]),
        &no_relations,
        &no_plans,
        &no_phones,
    );
    assert!(plan_fijo.is_none());
}

fn shared_ids(entries: &[OptionEntry]) -> Vec<&str> {
    entries
        .iter()
        .filter_map(|entry| match entry {
            OptionEntry::Shared(id) => Some(*id),
            OptionEntry::Concrete(_) => None,
        })
        .collect()
}

#[test]
fn shared_option_groups_are_reusable_by_id() {
    let groups: Vec<SharedOptionGroup> = shared_options(&rules::NI_RULES);
    assert_eq!(groups.len(), 5);
}

fn plans(codes: &[&str]) -> Vec<ProductRow> {
    codes
        .iter()
        .map(|code| product_row(&[("ITEM_CODE", code), ("NAME", "Plan")]))
        .collect()
}
