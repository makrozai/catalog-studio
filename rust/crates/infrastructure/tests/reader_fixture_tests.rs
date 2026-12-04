use catalog_application::WorkbookReader;
use catalog_infrastructure::CalamineReader;
use std::path::Path;

const NI_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../fixtures/ni/source/source.xlsx"
);
const NI_EXPECTED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../fixtures/ni/source/formatted-values.json"
);

#[test]
fn ni_source_has_the_four_canonical_tabs_with_exact_headers() {
    let workbook = CalamineReader.read(Path::new(NI_SOURCE)).unwrap();
    assert_eq!(
        workbook.sheet_names(),
        vec![
            "BASE EQUIPOS_ACC_EQUIPOS HOGAR",
            "PLANES POSTPAGO",
            "price_master_claroni",
            "CATEGORY_SALES",
        ]
    );
    assert_eq!(
        workbook.sheet("price_master_claroni").unwrap().header(),
        vec![
            "ITEM_CODE",
            "LIST_PRICE",
            "OFFER_PRICE",
            "PAYMENT_TERM",
            "PLAN_CODE",
            "FINANCING",
            "INTERACCION",
            "SEQUENCE",
            "DEFAULT",
        ]
    );
    assert_eq!(
        workbook.sheet("CATEGORY_SALES").unwrap().header(),
        vec!["CATEGORY_CODE", "PARENT_CODE", "NAME", "DESCRIPTION"]
    );
}

#[test]
fn reader_matches_every_displayed_value_in_the_fixture() {
    // Fails loudly with a mismatch list instead of silently renormalizing.
    let workbook = CalamineReader.read(Path::new(NI_SOURCE)).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(NI_EXPECTED).unwrap()).unwrap();
    let mut mismatches: Vec<String> = vec![];
    for sheet in &workbook.sheets {
        let rows = expected.get(&sheet.name).and_then(|value| value.as_array());
        let Some(rows) = rows else {
            mismatches.push(format!("missing sheet {}", sheet.name));
            continue;
        };
        if rows.len() != sheet.rows.len() {
            mismatches.push(format!(
                "{}: expected {} rows, got {}",
                sheet.name,
                rows.len(),
                sheet.rows.len()
            ));
        }
        for (r, expected_row) in rows.iter().enumerate() {
            let Some(actual_row) = sheet.rows.get(r) else {
                continue;
            };
            let expected_cells: Vec<String> = expected_row
                .as_array()
                .unwrap()
                .iter()
                .map(|cell| cell.as_str().unwrap_or("").to_string())
                .collect();
            for (c, expected_cell) in expected_cells.iter().enumerate() {
                let actual = actual_row
                    .get(c)
                    .map(|value| value.as_str().to_string())
                    .unwrap_or_default();
                if &actual != expected_cell {
                    mismatches.push(format!(
                        "{}!r{}c{}: expected {:?}, got {:?}",
                        sheet.name,
                        r + 1,
                        c + 1,
                        expected_cell,
                        actual
                    ));
                }
            }
        }
    }
    assert!(
        mismatches.is_empty(),
        "{} mismatches:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

#[test]
fn unreadable_paths_return_a_stable_error_code() {
    let err = CalamineReader
        .read(Path::new("definitely-missing.xlsx"))
        .unwrap_err();
    assert_eq!(err.code(), "FILE_NOT_FOUND");
}
