pub mod artifact_merge;
pub mod attributes;
pub mod datasheet;
pub mod deletion;
pub mod images;
pub mod inventory;
pub mod master;
pub mod merge;
pub mod options;
pub mod phone_pricing;
pub mod pricebook;
pub mod pricing;
pub mod rows;
pub mod sales;

/// The named canonical tab, or the shared build error when the workbook
/// lacks it. Lives here so the artifact phase resolves tabs by name too:
/// HN's sheet carries three working tabs before its data tabs, so index
/// access (`sheets[0]`) would read an empty sheet.
pub(crate) fn sheet<'a>(
    workbook: &'a catalog_domain::Workbook,
    name: &str,
) -> Result<&'a catalog_domain::Worksheet, master::GenerateError> {
    workbook.sheet(name).ok_or_else(|| {
        master::GenerateError::new(
            "BUILD_FAILED",
            format!("canonical workbook tab {name:?} is missing"),
        )
    })
}

pub use attributes::{AttributeValue, collect_attributes};
pub use datasheet::datasheet_html;
pub use deletion::{DeletionError, build_deletion, deletion_file_name};
pub use images::{ImageExistence, add_images};
pub use inventory::{
    INVENTORY_LIST_ID, INVENTORY_NAMESPACE, InventoryRecord, build_inventory, inventory_records,
};
pub use master::{GenerateError, build_master};
pub use merge::merge_master;
pub use options::{
    OptionEntry, OptionValue, ProductOption, SharedOptionGroup, effective_option_price,
    format_price, phone_options_for_plan, plan_options_for_phone, product_options_for,
    shared_options,
};
pub use phone_pricing::{PROVISIONAL_MARKER, build_phone_pricing};
pub use pricebook::{
    LIST_PRICEBOOK_ID, PRICEBOOK_NAMESPACE, SALE_PRICEBOOK_ID, build_list_pricebook,
    build_sale_pricebook,
};
pub use pricing::{PricePair, price_pair, priced_products};
pub use rows::{dedup_by, derive_category_code, rows_na_only, rows_normalized};
pub use sales::{build_hierarchy, build_sales, categories_of_product, chain_of};
