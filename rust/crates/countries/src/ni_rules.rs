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

/// Prefix groups in emission order, copied from
/// `NI/ni_core_cabecera_master_sales.py:35-43`. Each group is an independent
/// pass over the worksheet columns, exactly like the five loops in
/// `add_custom_attributes`.
pub const ATTR_PREFIXES: [&str; 14] = [
    "ATTR_CHARS_",
    "ATTR_TECHSPECH_",
    "ATTR_CONF_",
    "ATTR_DETALLE_",
    "CEN_COLOR",
    "CEN_STORAGE",
    "CEN_MODALITY",
    "CATEGORY_CODE",
    "attr_conf_modalidad",
    "ATTR_TEXTO_CUOTAS",
    "attr_linea_fija_beneficio",
    "attr_promocion_corta_desc",
    "attr_internet_beneficio",
    "attr_canales_beneficio",
];

pub const CEN_PREFIXES: [&str; 3] = ["cen_", "c_cen_esim_support", "pageTitle"];
pub const DESCRIPCION_PREFIXES: [&str; 1] = ["descripcion_"];
pub const PLAN_PREFIXES: [&str; 1] = ["plan_"];
pub const HOGAR_PREFIXES: [&str; 1] = ["hogar_"];

/// `skip_attrs` from `NI/ni_core_master_sales.py:638`.
pub const SKIP_ATTRIBUTES: [&str; 3] = ["category_code", "attr_conf_esim", "attr_conf_tipo_sim"];

/// `ATRIBUTOS_LISTA` from `NI/ni_core_master_sales.py:13-19`: emitted as one
/// `<value>` child per bullet/newline item.
pub const LIST_ATTRIBUTES: [&str; 5] = [
    "cen_otherBenMessages",
    "cen_otherBenDataExtended",
    "cen_outstanding_features",
    "plan_includes",
    "hogar_servicios_adicionales",
];

/// Attributes converted from Yes/No to a boolean string.
pub const BOOLEAN_ATTRIBUTES: [&str; 2] = ["cen_sim_analogic_support", "cen_esim_support"];

/// Suppressed inside the `CEN_` loop because the ATTR loop already emits them.
pub const SUPPRESSED_CEN: [&str; 3] = ["cen_color", "cen_storage", "cen_modality"];
