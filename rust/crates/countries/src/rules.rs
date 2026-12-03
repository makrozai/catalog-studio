//! Country generation rules: the constants that truly vary per country,
//! plus the shared attribute-prefix tables (byte-identical for NI and HN —
//! `HN/hn_core_cabecera_master_sales.py:43-51` mirrors
//! `NI/ni_core_cabecera_master_sales.py:35-43`).
//!
//! This module replaces `ni_rules`: the values move, NI keeps every one of
//! them, and HN gains its own set from `HN/hn_core_cabecera_master_sales.py`
//! (constants at `:2-51`, shared-option prices at
//! `hn_core_master_sales.py:1058-1084`).

use catalog_domain::Country;

/// The generation constants that differ per country. Everything here is
/// consumed through [`rules_for`]; nothing in `application` may hardcode a
/// country's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rules {
    pub currency: &'static str,
    pub master_catalog: &'static str,
    pub sales_catalog: &'static str,
    pub payment_term: &'static str,
    /// Empty = take the sheet's `OFFER_PRICE` (HN's `PRECIO_FIJO_OPCION = None`);
    /// NI's temporary fixed plan-option price.
    pub fixed_option_price: &'static str,
    /// The PRLN shared-option price (`prepagoOptions` first value).
    pub prln_price: &'static str,
    pub output_prefix: &'static str,
    pub pricebook_list: &'static str,
    pub pricebook_sale: &'static str,
    pub inventory_list: &'static str,
    /// Seeds new inventory records; `None` leaves them to explicit loads.
    pub inventory_allocation: Option<&'static str>,
    pub image_base_path: &'static str,
    /// `Some(url)` emits `<external-location>` with the url in both
    /// `http-url` and `https-url`; `None` emits `<internal-location>`.
    pub image_external_url: Option<&'static str>,
    /// Configuration only (5E): the image-verification base url. No code
    /// path performs network I/O with it; tests never call out.
    pub image_check_url: Option<&'static str>,
}

/// NI's values, copied from `NI/ni_core_cabecera_master_sales.py:4-30` and
/// the shared-option block at `NI/ni_core_master_sales.py:1058-1084`.
pub static NI_RULES: Rules = Rules {
    currency: "NIO",
    master_catalog: "NI_master_catalog",
    sales_catalog: "NI_catalog_storefront",
    payment_term: "18",
    fixed_option_price: "666.00",
    prln_price: "60.00",
    output_prefix: "NI-cargaX",
    pricebook_list: "NIO_list_price",
    pricebook_sale: "NIO_sale_price",
    inventory_list: "NI_ecomm_inventory",
    inventory_allocation: None,
    image_base_path: "/",
    image_external_url: None,
    image_check_url: None,
};

/// HN's values, copied from `HN/hn_core_cabecera_master_sales.py:2-41`.
/// The external url is the staging CDN the captured baseline uses
/// (`HN-cargaX-master.xml:5-8`); the check url is carried but never called.
pub static HN_RULES: Rules = Rules {
    currency: "HNL",
    master_catalog: "HN_master_catalog",
    sales_catalog: "HN_catalog_storefront",
    payment_term: "18",
    fixed_option_price: "",
    prln_price: "10.00",
    output_prefix: "HN-cargaX",
    pricebook_list: "HNL_list_price",
    pricebook_sale: "HNL_sale_price",
    inventory_list: "HN_ecomm_inventory",
    inventory_allocation: Some("1000"),
    image_base_path: "/",
    image_external_url: Some(
        "https://sf-api-stg.claro.com.hn/on/demandware.static/-/Sites-HN_master_catalog/default/",
    ),
    image_check_url: Some(
        "https://sf-api-stg.claro.com.hn/on/demandware.static/-/Sites-HN_master_catalog/default/v1/",
    ),
};

/// The rules for a country. Unknown countries fall back to NI's values —
/// only NI and HN generate today, and GT is gated by `source_available`.
pub fn rules_for(country: Country) -> &'static Rules {
    match country {
        Country::Hn => &HN_RULES,
        _ => &NI_RULES,
    }
}

/// Prefix groups in emission order, copied from
/// `NI/ni_core_cabecera_master_sales.py:35-43` (identical in
/// `HN/hn_core_cabecera_master_sales.py:43-51`). Each group is an independent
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

/// `skip_attrs` from `NI/ni_core_master_sales.py:638` (identical in
/// `HN/hn_core_master_sales.py:638`).
pub const SKIP_ATTRIBUTES: [&str; 3] = ["category_code", "attr_conf_esim", "attr_conf_tipo_sim"];

/// `ATRIBUTOS_LISTA` from `NI/ni_core_master_sales.py:13-19`: emitted as one
/// `<value>` child per bullet/newline item. HN declares the same ids as a
/// dict (`hn_core_master_sales.py:13`); membership is what both loops use,
/// and Task 4's canonical parity confirms the content matches.
pub const LIST_ATTRIBUTES: [&str; 5] = [
    "cen_otherBenMessages",
    "cen_otherBenDataExtended",
    "cen_outstanding_features",
    "plan_includes",
    "hogar_servicios_adicionales",
];

/// Attributes converted from Yes/No to a boolean string
/// (`hn_core_master_sales.py:711` lists the same pair).
pub const BOOLEAN_ATTRIBUTES: [&str; 2] = ["cen_sim_analogic_support", "cen_esim_support"];

/// Suppressed inside the `CEN_` loop because the ATTR loop already emits them.
pub const SUPPRESSED_CEN: [&str; 3] = ["cen_color", "cen_storage", "cen_modality"];

#[cfg(test)]
mod tests {
    use super::*;
    use catalog_domain::Country;

    #[test]
    fn ni_rules_keep_every_value_the_ni_suites_depend_on() {
        assert_eq!(NI_RULES.output_prefix, "NI-cargaX");
        assert_eq!(NI_RULES.pricebook_list, "NIO_list_price");
        assert_eq!(NI_RULES.pricebook_sale, "NIO_sale_price");
        assert_eq!(NI_RULES.inventory_list, "NI_ecomm_inventory");
        assert_eq!(NI_RULES.inventory_allocation, None);
        assert_eq!(NI_RULES.currency, "NIO");
        assert_eq!(NI_RULES.master_catalog, "NI_master_catalog");
        assert_eq!(NI_RULES.sales_catalog, "NI_catalog_storefront");
        assert_eq!(NI_RULES.payment_term, "18");
        assert_eq!(NI_RULES.fixed_option_price, "666.00");
        assert_eq!(NI_RULES.prln_price, "60.00");
        assert_eq!(NI_RULES.image_base_path, "/");
        assert_eq!(NI_RULES.image_external_url, None);
        assert_eq!(NI_RULES.image_check_url, None);
    }

    #[test]
    fn hn_rules_match_the_reference_constants() {
        assert_eq!(HN_RULES.output_prefix, "HN-cargaX");
        assert_eq!(HN_RULES.pricebook_list, "HNL_list_price");
        assert_eq!(HN_RULES.pricebook_sale, "HNL_sale_price");
        assert_eq!(HN_RULES.inventory_list, "HN_ecomm_inventory");
        assert_eq!(HN_RULES.inventory_allocation, Some("1000"));
        assert_eq!(HN_RULES.currency, "HNL");
        assert_eq!(HN_RULES.master_catalog, "HN_master_catalog");
        assert_eq!(HN_RULES.sales_catalog, "HN_catalog_storefront");
        assert_eq!(HN_RULES.payment_term, "18");
        assert_eq!(HN_RULES.fixed_option_price, "");
        assert_eq!(HN_RULES.prln_price, "10.00");
        assert_eq!(HN_RULES.image_base_path, "/");
        assert_eq!(
            HN_RULES.image_external_url,
            Some(
                "https://sf-api-stg.claro.com.hn/on/demandware.static/-/Sites-HN_master_catalog/default/"
            )
        );
        assert!(HN_RULES.image_check_url.is_some());
    }

    #[test]
    fn rules_for_dispatches_per_country() {
        assert!(std::ptr::eq(rules_for(Country::Ni), &NI_RULES));
        assert!(std::ptr::eq(rules_for(Country::Hn), &HN_RULES));
    }
}
