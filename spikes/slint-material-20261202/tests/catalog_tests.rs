use makrozai_catalog_spike_lib::catalog::{CatalogRow, filter_catalog, synthetic_catalog};
use makrozai_catalog_spike_lib::generate::clamp_selected;
use slint::Model;

#[test]
fn synthetic_catalog_has_deterministic_two_thousand_rows() {
    let model = synthetic_catalog(2000);

    assert_eq!(model.row_count(), 2000);
    assert_eq!(model.row_data(0).unwrap().sku, "NI-000001");
    assert_eq!(model.row_data(1999).unwrap().sku, "NI-002000");
}

#[test]
fn empty_query_returns_every_catalog_row() {
    let model = synthetic_catalog(2000);
    let rows: Vec<CatalogRow> = (0..model.row_count())
        .map(|index| model.row_data(index).unwrap())
        .collect();

    let filtered = filter_catalog(&rows, "   ");

    assert_eq!(filtered.len(), rows.len());
    assert_eq!(filtered[0].sku, rows[0].sku);
    assert_eq!(filtered.last().unwrap().sku, rows.last().unwrap().sku);
}

#[test]
fn galaxy_query_is_case_insensitive_and_matches_only_names() {
    let model = synthetic_catalog(2000);
    let rows: Vec<CatalogRow> = (0..model.row_count())
        .map(|index| model.row_data(index).unwrap())
        .collect();

    let filtered = filter_catalog(&rows, "gAlAxY");

    assert!(!filtered.is_empty());
    assert!(filtered.len() < rows.len());
    assert!(
        filtered
            .iter()
            .all(|row| row.name.to_lowercase().contains("galaxy"))
    );
    assert!(
        filtered
            .iter()
            .all(|row| !row.sku.to_lowercase().contains("galaxy"))
    );
}

#[test]
fn selected_row_is_clamped_to_valid_catalog_range() {
    assert_eq!(clamp_selected(-1, 2000), 0);
    assert_eq!(clamp_selected(1999, 2000), 1999);
    assert_eq!(clamp_selected(9999, 2000), 1999);
}
