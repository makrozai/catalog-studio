/// NI-specific generation constants, copied from
/// `NI/ni_core_cabecera_master_sales.py:4-30` and the shared-option block at
/// `NI/ni_core_master_sales.py:1058-1084`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NiRules {
    pub currency: &'static str,
    pub master_catalog: &'static str,
    pub sales_catalog: &'static str,
    pub payment_term: &'static str,
    pub fixed_option_price: &'static str,
    pub prln_price: &'static str,
    pub image_base_path: &'static str,
}

pub static RULES: NiRules = NiRules {
    currency: "NIO",
    master_catalog: "NI_master_catalog",
    sales_catalog: "NI_catalog_storefront",
    payment_term: "18",
    fixed_option_price: "666.00",
    prln_price: "60.00",
    image_base_path: "/",
};
