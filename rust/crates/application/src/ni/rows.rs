use catalog_domain::ProductRow;
use std::collections::HashSet;

/// Keeps the first row per `key` value and returns the dropped values sorted,
/// mirroring `sin_duplicados` at `NI/ni_core_cabecera_master_sales.py:123-129`.
pub fn dedup_by(rows: Vec<ProductRow>, key: &str) -> (Vec<ProductRow>, Vec<String>) {
    let mut seen = HashSet::new();
    let mut kept = Vec::with_capacity(rows.len());
    let mut dropped = Vec::new();

    for row in rows {
        let value = row.get(key).to_string();
        if seen.insert(value.clone()) {
            kept.push(row);
        } else {
            dropped.push(value);
        }
    }

    dropped.sort();
    (kept, dropped)
}

/// Completes an empty `CATEGORY_CODE` from the three NI category levels,
/// mirroring `derivar_category_code` at `NI/ni_core_cabecera_master_sales.py:132-152`:
/// a non-empty explicit value wins untouched, otherwise the non-empty levels
/// are stripped and joined with `/`, and an all-empty result stays empty.
pub fn derive_category_code(row: &ProductRow) -> String {
    let explicit = row.get("CATEGORY_CODE");
    if !explicit.trim().is_empty() {
        return explicit.to_string();
    }

    [
        "CATEGORIA TELV2",
        "SUBCATEGORIA TELV2",
        "CATEGORIA TERCER NIVEL",
    ]
    .iter()
    .map(|column| row.get(column).trim())
    .filter(|segment| !segment.is_empty())
    .collect::<Vec<_>>()
    .join("/")
}
