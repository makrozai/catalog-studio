use catalog_application::engine::{AttributeValue, collect_attributes};
use catalog_domain::ProductRow;

fn product_row(pairs: &[(&str, &str)]) -> ProductRow {
    let headers: Vec<String> = pairs.iter().map(|(key, _)| (*key).to_string()).collect();
    let cells: Vec<String> = pairs
        .iter()
        .map(|(_, value)| (*value).to_string())
        .collect();
    ProductRow::from_cells(&headers, &cells)
}

fn ids(row: &ProductRow) -> Vec<String> {
    collect_attributes(row)
        .into_iter()
        .map(|(id, _)| id)
        .collect()
}

#[test]
fn attribute_ids_follow_the_prefix_specific_casing_rules() {
    let row = product_row(&[
        ("ATTR_CONF_TIPOPRODUCTO", "EQUIPO"),
        ("cen_ScreenSize", "6.5"),
        ("descripcion_promocion_larga_1", "3 meses"),
        ("c_cen_esim_support", "true"),
    ]);
    let found = ids(&row);
    assert!(
        found.contains(&"attr_conf_tipoproducto".to_string()),
        "{found:?}"
    );
    // The CEN loop keeps the column's own casing.
    assert!(found.contains(&"cen_ScreenSize".to_string()), "{found:?}");
    assert!(
        found.contains(&"descripcion_promocion_larga_1".to_string()),
        "{found:?}"
    );
    assert!(found.contains(&"cen_esim_support".to_string()), "{found:?}");
}

#[test]
fn skipped_and_suppressed_columns_never_emit() {
    let row = product_row(&[
        ("category_code", "telefonos"),
        ("attr_conf_esim", "true"),
        ("attr_conf_tipo_sim", "nano"),
        ("cen_color", "Rojo"),
        ("cen_storage", "128"),
        ("cen_modality", "PREPAGO"),
    ]);
    assert!(collect_attributes(&row).is_empty(), "{:?}", ids(&row));
}

#[test]
fn empty_values_become_bare_tags_and_yes_no_becomes_bool() {
    let row = product_row(&[
        ("ATTR_CONF_ESIM_ALT", ""),
        ("ATTR_CONF_OBLIGATORIO", "Yes"),
        ("cen_esim_support", "Yes"),
    ]);
    let attributes = collect_attributes(&row);
    assert_eq!(
        attributes[0],
        ("attr_conf_esim_alt".into(), AttributeValue::BareTag)
    );
    assert_eq!(
        attributes[1],
        (
            "attr_conf_obligatorio".into(),
            AttributeValue::Text("Yes".into())
        )
    );
    assert_eq!(
        attributes[2],
        ("cen_esim_support".into(), AttributeValue::Bool(true))
    );
}

#[test]
fn list_attributes_split_on_bullets_and_newlines() {
    // Real fixture shape: one "- " item per line (cen_otherBenDataExtended).
    let row = product_row(&[("cen_otherBenDataExtended", "- Rojo\n- Azul\n- Verde")]);
    let attributes = collect_attributes(&row);
    assert_eq!(
        attributes[0].1,
        AttributeValue::List(vec!["Rojo".into(), "Azul".into(), "Verde".into()])
    );
}

#[test]
fn list_splitting_keeps_hyphenated_words_whole() {
    let row = product_row(&[("cen_otherBenDataExtended", "- Wi-Fi\n- Octa-Core rapido")]);
    let attributes = collect_attributes(&row);
    assert_eq!(
        attributes[0].1,
        AttributeValue::List(vec!["Wi-Fi".into(), "Octa-Core rapido".into()])
    );
}

#[test]
fn a_bare_newline_does_not_split_a_list_item() {
    // The reference regex requires a bullet after the break, so a newline-only
    // value stays a single item.
    let row = product_row(&[("cen_otherBenMessages", "Uno\nDos")]);
    assert_eq!(
        collect_attributes(&row)[0].1,
        AttributeValue::List(vec!["Uno\nDos".into()])
    );
}

#[test]
fn non_list_attributes_keep_their_text_untouched() {
    // ATTR-loop columns are never split: ATRIBUTOS_LISTA does not cover them.
    let row = product_row(&[("ATTR_CHARS_MAIN_COLOR", "Rojo\nAzul")]);
    assert_eq!(
        collect_attributes(&row)[0].1,
        AttributeValue::Text("Rojo\nAzul".into())
    );
}

#[test]
fn code_maps_rewrite_modality_and_product_type() {
    let row = product_row(&[
        ("CEN_MODALITY", "PREPAGO"),
        ("attr_conf_modalidad", "Plan con y sin equipo"),
        ("ATTR_CONF_TIPOPRODUCTO", "OTRO"),
    ]);
    let attributes = collect_attributes(&row);
    let find = |id: &str| {
        attributes
            .iter()
            .find(|(found, _)| found == id)
            .map(|(_, value)| value.clone())
            .unwrap_or_else(|| panic!("missing {id} in {attributes:?}"))
    };
    assert_eq!(find("cen_modality"), AttributeValue::Text("Prepago".into()));
    assert_eq!(
        find("attr_conf_modalidad"),
        AttributeValue::Text("PLANCONEQUIPOPLANSINEQUIPO".into())
    );
    assert_eq!(
        find("attr_conf_tipoproducto"),
        AttributeValue::Text("ACCESORIOS".into())
    );
    // Prefix order, not column order: ATTR_CONF_ is scanned before CEN_MODALITY.
    let ids: Vec<&str> = attributes.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "attr_conf_tipoproducto",
            "cen_modality",
            "attr_conf_modalidad"
        ]
    );
}
