use makrozai_catalog_spike_lib::generate::{WorkbookSummary, clamp_selected, xlsx_filter};

#[test]
fn xlsx_filter_only_accepts_workbooks() {
    let (name, extensions) = xlsx_filter();

    assert_eq!(name, "Excel workbook");
    assert_eq!(extensions, &["xlsx"]);
}

#[test]
fn workbook_summary_defaults_to_zeroed_counts() {
    assert_eq!(
        WorkbookSummary::default(),
        WorkbookSummary {
            tabs: 0,
            products: 0,
            warnings: 0,
        }
    );
}

#[test]
fn workbook_summary_round_trips_all_counts() {
    let summary = WorkbookSummary {
        tabs: 4,
        products: 174,
        warnings: 3,
    };

    assert_eq!(summary.tabs, 4);
    assert_eq!(summary.products, 174);
    assert_eq!(summary.warnings, 3);
}

#[test]
fn clamp_selected_handles_empty_and_out_of_range_values() {
    assert_eq!(clamp_selected(-5, 0), 0);
    assert_eq!(clamp_selected(0, 0), 0);
    assert_eq!(clamp_selected(-1, 3), 0);
    assert_eq!(clamp_selected(2, 3), 2);
    assert_eq!(clamp_selected(99, 3), 2);
}
