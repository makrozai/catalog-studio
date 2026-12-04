use catalog_domain::{CellValue, is_empty, normalize_cell, normalize_row};

#[test]
fn fill_columns_receive_the_vacio_marker_but_others_stay_empty() {
    // NAME is not one of the eleven fill columns, so an empty cell stays empty.
    assert_eq!(normalize_cell("DEF_COLOR", ""), "vacio");
    assert_eq!(normalize_cell("ATTR_CHARS_EXT_A_DESC", ""), "vacio");
    assert_eq!(normalize_cell("NAME", ""), "");
    assert_eq!(normalize_cell("ITEM_CODE", ""), "");
    assert_eq!(normalize_cell("DEF_COLOR", "Rojo"), "Rojo");
}

#[test]
fn newline_and_diacritics_are_stripped_only_on_the_five_text_columns() {
    assert_eq!(normalize_cell("NAME", "línea\nde\nlínea"), "linea-de-linea");
    assert_eq!(normalize_cell("DESCRIPTION", "Café"), "Cafe");
    assert_eq!(normalize_cell("ATTR_CHARS_EXT_B_DESC", "a\nb"), "a-b");
    // KEYWORDS and every other column keep newlines and diacritics untouched.
    assert_eq!(normalize_cell("KEYWORDS", "Café\ncon"), "Café\ncon");
    assert_eq!(normalize_cell("ITEM_CODE", "línea"), "línea");
}

#[test]
fn pandas_na_literals_are_treated_as_missing_before_anything_else() {
    // pd.read_csv(dtype=str) turns these into NaN, so a fill column shows
    // "vacio" and every other column ends up empty instead of keeping the text.
    assert_eq!(normalize_cell("DEF_COLOR", "N/A"), "vacio");
    assert_eq!(
        normalize_cell("ATTR_TECHSPECH_ENTRETENIMIENTO_CAMARA_TRASERA", "N/A"),
        ""
    );
    assert_eq!(normalize_cell("NAME", "nan"), "");
    assert_eq!(normalize_cell("NAME", "null"), "");
    assert_eq!(normalize_cell("NAME", "None"), "");
    // Case matters: pandas matches its NA list exactly.
    assert_eq!(
        normalize_cell("NAME", "n/a personalizada"),
        "n/a personalizada"
    );
    // Non-NA text is never mistaken for missing.
    assert_eq!(normalize_cell("NAME", "NAVI"), "NAVI");
}

#[test]
fn emptiness_is_evaluated_after_normalization() {
    assert!(is_empty(""));
    assert!(is_empty("vacio"));
    assert!(is_empty("nan"));
    // es_vacio() strips and lowercases before comparing.
    assert!(is_empty("  Vacio  "));
    assert!(is_empty("NAN"));
    assert!(!is_empty("0"));
    assert!(!is_empty("false"));
    assert!(!is_empty("N/A personalizada"));
}

#[test]
fn row_normalization_keeps_column_count() {
    let headers = vec![
        "ITEM_CODE".into(),
        "NAME".into(),
        "KEYWORDS".into(),
        "DEF_COLOR".into(),
    ];
    let row = vec![
        CellValue::Text("A-1".into()),
        CellValue::Text("x\ny".into()),
        CellValue::Empty,
        CellValue::Empty,
    ];
    assert_eq!(
        normalize_row(&headers, &row),
        vec!["A-1", "x-y", "", "vacio"]
    );
}
