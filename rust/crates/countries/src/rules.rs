//! Country generation rules: the constants that truly vary per country,
//! plus the shared attribute-prefix tables (byte-identical for NI and HN —
//! `legacy/HN/hn_core_cabecera_master_sales.py:43-51` mirrors
//! `legacy/NI/ni_core_cabecera_master_sales.py:35-43`).
//!
//! This module replaces `ni_rules`: the values move, NI keeps every one of
//! them, and HN gains its own set from `legacy/HN/hn_core_cabecera_master_sales.py`
//! (constants at `:2-51`, shared-option prices at
//! `hn_core_master_sales.py:1058-1084`).

use catalog_domain::{Country, XmlNode};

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
    /// File-name suffix after `{output_prefix}-pricebook-`: NI uses the short
    /// form ("list"/"sale"), HN uses the price book id ("HNL_list_price").
    pub pricebook_list_suffix: &'static str,
    pub pricebook_sale_suffix: &'static str,
    pub inventory_list: &'static str,
    /// Seeds new inventory records; `None` leaves them to explicit loads.
    pub inventory_allocation: Option<&'static str>,
    /// Inventory header/record profile: NI mirrors its BM export (full
    /// header, `ats`/`on-order`/`turnover` per record); HN's reference emits
    /// the minimal shape the HN baseline carries
    /// (`hn_core_pricebook_inventory.py:87-97`).
    pub inventory_default_instock: &'static str,
    pub inventory_description: &'static str,
    pub inventory_full_header: bool,
    pub inventory_full_record: bool,
    /// File-name suffix after `{output_prefix}-` for the PhonePricingMatrix
    /// artifact; `None` = the country never emits it. NI's matrix comes from
    /// the Vlocity job, so only HN builds it from the Sheet
    /// (`legacy/HN/hn_core_phone_pricing.py:6-9`).
    pub phone_pricing: Option<&'static str>,
    pub image_base_path: &'static str,
    /// `Some(url)` emits `<external-location>` with the url in both
    /// `http-url` and `https-url`; `None` emits `<internal-location>`.
    pub image_external_url: Option<&'static str>,
    /// Configuration only (5E): the image-verification base url. No code
    /// path performs network I/O with it; tests never call out.
    pub image_check_url: Option<&'static str>,
}

/// NI's values, copied from `legacy/NI/ni_core_cabecera_master_sales.py:4-30` and
/// the shared-option block at `legacy/NI/ni_core_master_sales.py:1058-1084`.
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
    pricebook_list_suffix: "list",
    pricebook_sale_suffix: "sale",
    inventory_list: "NI_ecomm_inventory",
    inventory_allocation: None,
    inventory_default_instock: "true",
    inventory_description: "NI Inventory List",
    inventory_full_header: true,
    inventory_full_record: true,
    phone_pricing: None,
    image_base_path: "/",
    image_external_url: None,
    image_check_url: None,
};

/// HN's values, copied from `legacy/HN/hn_core_cabecera_master_sales.py:2-41`.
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
    pricebook_list_suffix: "HNL_list_price",
    pricebook_sale_suffix: "HNL_sale_price",
    inventory_list: "HN_ecomm_inventory",
    inventory_allocation: Some("1000"),
    inventory_default_instock: "false",
    inventory_description: "HN Inventory List",
    inventory_full_header: false,
    inventory_full_record: false,
    phone_pricing: Some("phonepricingmatrix"),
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

/// The rules a generation run should use: the embedded defaults with the
/// runtime `country-config.json` overlay applied (see [`crate::config`]),
/// plus the Generate view's per-run image-location override when one is
/// active. Without either, this is pointer-identical to [`rules_for`],
/// which keeps the parity suites and their `ptr::eq` pins honest.
pub fn effective_rules(country: Country) -> &'static Rules {
    let base = crate::config::merged_for(country).unwrap_or_else(|| rules_for(country));
    crate::config::apply_image_override(base)
}

/// The `<image-settings>` location child for these rules: external when the
/// country configured a url (the reference's `agregar_ubicacion_imagenes`,
/// `legacy/HN/hn_core_cabecera_master_sales.py:78-86` — the same url goes into both
/// `http-url` and `https-url`), internal otherwise.
pub fn image_location(rules: &Rules) -> XmlNode {
    match rules.image_external_url {
        Some(url) => {
            let mut external = XmlNode::new("external-location");
            external.child(XmlNode::text_node("http-url", url));
            external.child(XmlNode::text_node("https-url", url));
            external
        }
        None => {
            let mut internal = XmlNode::new("internal-location");
            internal.attr("base-path", rules.image_base_path);
            internal
        }
    }
}

/// The clean bundle's catalog/artifact file names for these rules: five
/// always, plus the optional PhonePricingMatrix (`phone_pricing`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleNames {
    pub master: String,
    pub sales: String,
    pub pricebook_list: String,
    pub pricebook_sale: String,
    pub inventory: String,
    pub phone_pricing: Option<String>,
}

/// File names are the contract: NI's strings are pinned by the parity
/// suites, HN's by `fixtures/hn/current-generated/`.
pub fn bundle_names(rules: &Rules) -> BundleNames {
    BundleNames {
        master: format!("{}-master.xml", rules.output_prefix),
        sales: format!("{}-sales.xml", rules.output_prefix),
        pricebook_list: format!(
            "{}-pricebook-{}.xml",
            rules.output_prefix, rules.pricebook_list_suffix
        ),
        pricebook_sale: format!(
            "{}-pricebook-{}.xml",
            rules.output_prefix, rules.pricebook_sale_suffix
        ),
        inventory: format!("{}-inventory.xml", rules.output_prefix),
        phone_pricing: rules
            .phone_pricing
            .map(|suffix| format!("{}-{}.xml", rules.output_prefix, suffix)),
    }
}

/// Prefix groups in emission order, copied from
/// `legacy/NI/ni_core_cabecera_master_sales.py:35-43` (identical in
/// `legacy/HN/hn_core_cabecera_master_sales.py:43-51`). Each group is an independent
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

/// `skip_attrs` from `legacy/NI/ni_core_master_sales.py:638` (identical in
/// `legacy/HN/hn_core_master_sales.py:638`).
pub const SKIP_ATTRIBUTES: [&str; 3] = ["category_code", "attr_conf_esim", "attr_conf_tipo_sim"];

/// `ATRIBUTOS_LISTA` from `legacy/NI/ni_core_master_sales.py:13-19`: emitted as one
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
        assert_eq!(NI_RULES.inventory_default_instock, "true");
        assert_eq!(NI_RULES.inventory_description, "NI Inventory List");
        assert!(NI_RULES.inventory_full_header);
        assert!(NI_RULES.inventory_full_record);
        assert!(NI_RULES.phone_pricing.is_none());
        assert!(bundle_names(&NI_RULES).phone_pricing.is_none());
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
        assert_eq!(HN_RULES.inventory_default_instock, "false");
        assert_eq!(HN_RULES.inventory_description, "HN Inventory List");
        assert!(!HN_RULES.inventory_full_header);
        assert!(!HN_RULES.inventory_full_record);
        assert_eq!(HN_RULES.phone_pricing, Some("phonepricingmatrix"));
        assert_eq!(
            bundle_names(&HN_RULES).phone_pricing.as_deref(),
            Some("HN-cargaX-phonepricingmatrix.xml")
        );
    }

    #[test]
    fn rules_for_dispatches_per_country() {
        assert!(std::ptr::eq(rules_for(Country::Ni), &NI_RULES));
        assert!(std::ptr::eq(rules_for(Country::Hn), &HN_RULES));
    }

    #[test]
    fn the_ni_header_is_internal_with_base_path_root() {
        let node = image_location(&NI_RULES);
        assert_eq!(node.name, "internal-location");
        assert_eq!(
            node.attributes,
            vec![("base-path".to_string(), "/".to_string())]
        );
        assert!(node.children.is_empty());
    }

    #[test]
    fn the_hn_header_is_external_with_the_same_url_twice() {
        let node = image_location(&HN_RULES);
        assert_eq!(node.name, "external-location");
        let url = HN_RULES.image_external_url.unwrap();
        let children: Vec<(&str, &str)> = node
            .children
            .iter()
            .map(|child| (child.name.as_str(), child.text.as_str()))
            .collect();
        // The reference writes the same url into both (`agregar_ubicacion_imagenes`).
        assert_eq!(children, [("http-url", url), ("https-url", url)]);
    }

    #[test]
    fn bundle_names_are_rules_driven_and_pin_ni_exactly() {
        let ni = bundle_names(&NI_RULES);
        assert_eq!(ni.master, "NI-cargaX-master.xml");
        assert_eq!(ni.sales, "NI-cargaX-sales.xml");
        assert_eq!(ni.pricebook_list, "NI-cargaX-pricebook-list.xml");
        assert_eq!(ni.pricebook_sale, "NI-cargaX-pricebook-sale.xml");
        assert_eq!(ni.inventory, "NI-cargaX-inventory.xml");

        let hn = bundle_names(&HN_RULES);
        assert_eq!(hn.master, "HN-cargaX-master.xml");
        assert_eq!(hn.sales, "HN-cargaX-sales.xml");
        assert_eq!(hn.pricebook_list, "HN-cargaX-pricebook-HNL_list_price.xml");
        assert_eq!(hn.pricebook_sale, "HN-cargaX-pricebook-HNL_sale_price.xml");
        assert_eq!(hn.inventory, "HN-cargaX-inventory.xml");
    }
}
