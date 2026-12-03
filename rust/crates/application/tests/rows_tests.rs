use catalog_application::engine::{dedup_by, derive_category_code};
use catalog_countries::rules;
use catalog_domain::ProductRow;

fn product_row(pairs: &[(&str, &str)]) -> ProductRow {
    let headers: Vec<String> = pairs.iter().map(|(key, _)| (*key).to_string()).collect();
    let cells: Vec<String> = pairs
        .iter()
        .map(|(_, value)| (*value).to_string())
        .collect();
    ProductRow::from_cells(&headers, &cells)
}

#[test]
fn duplicate_item_codes_keep_the_first_row_and_report_the_dropped_keys() {
    let rows = vec![
        product_row(&[("ITEM_CODE", "A"), ("NAME", "first")]),
        product_row(&[("ITEM_CODE", "A"), ("NAME", "second")]),
        product_row(&[("ITEM_CODE", "B"), ("NAME", "other")]),
    ];
    let (kept, dropped) = dedup_by(rows, "ITEM_CODE");
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[0].get("NAME"), "first");
    assert_eq!(dropped, vec!["A".to_string()]);
}

#[test]
fn missing_columns_read_as_empty_strings() {
    let row = product_row(&[("ITEM_CODE", "A")]);
    assert_eq!(row.get("CATEGORY_CODE"), "");
    assert_eq!(row.get("NAME"), "");
}

#[test]
fn explicit_category_code_wins_over_derived_levels() {
    let row = product_row(&[
        ("CATEGORY_CODE", "telefonos/pospago"),
        ("CATEGORIA TELV2", "otra"),
        ("SUBCATEGORIA TELV2", "x"),
    ]);
    assert_eq!(derive_category_code(&row), "telefonos/pospago");
}

#[test]
fn missing_category_code_joins_non_empty_levels_with_slash() {
    let row = product_row(&[
        ("CATEGORY_CODE", ""),
        ("CATEGORIA TELV2", "telefonos"),
        ("SUBCATEGORIA TELV2", ""),
        ("CATEGORIA TERCER NIVEL", "gama-alta"),
    ]);
    assert_eq!(derive_category_code(&row), "telefonos/gama-alta");
}

#[test]
fn all_levels_empty_yields_an_empty_path() {
    let row = product_row(&[
        ("CATEGORY_CODE", ""),
        ("CATEGORIA TELV2", ""),
        ("SUBCATEGORIA TELV2", ""),
        ("CATEGORIA TERCER NIVEL", ""),
    ]);
    assert_eq!(derive_category_code(&row), "");
}

#[test]
fn ni_rules_carry_the_approved_constants() {
    assert_eq!(rules::NI_RULES.currency, "NIO");
    assert_eq!(rules::NI_RULES.master_catalog, "NI_master_catalog");
    assert_eq!(rules::NI_RULES.sales_catalog, "NI_catalog_storefront");
    assert_eq!(rules::NI_RULES.fixed_option_price, "666.00");
    assert_eq!(rules::NI_RULES.prln_price, "60.00");
    assert_eq!(rules::NI_RULES.payment_term, "18");
    assert_eq!(rules::NI_RULES.image_base_path, "/");
}
