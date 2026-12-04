//! The NI catalog XSD child order tables, copied verbatim from the reference.
//!
//! Source: `legacy/NI/ni_staging_merge.py:34-44` (`ORDEN_PRODUCTO`) and `:45-50`
//! (`ORDEN_CATEGORIA`). The comment there says it all: "Orden de los hijos
//! segun el XSD de catalogo (solo los que se insertan importan)".

/// Child order for `<product>`, per the catalog XSD (`legacy/NI/ni_staging_merge.py:34-44`).
pub const ORDEN_PRODUCTO: &[&str] = &[
    "ean",
    "upc",
    "unit",
    "unit-quantity",
    "min-order-quantity",
    "step-quantity",
    "display-name",
    "short-description",
    "long-description",
    "store-force-price-flag",
    "store-non-inventory-flag",
    "store-non-revenue-flag",
    "store-non-discountable-flag",
    "online-flag",
    "online-from",
    "online-to",
    "available-flag",
    "searchable-flag",
    "searchable-if-unavailable-flag",
    "images",
    "tax-class-id",
    "brand",
    "manufacturer-name",
    "manufacturer-sku",
    "search-placement",
    "search-rank",
    "sitemap-included-flag",
    "sitemap-changefrequency",
    "sitemap-priority",
    "page-attributes",
    "custom-attributes",
    "bundled-products",
    "retail-set-products",
    "product-set-products",
    "options",
    "variations",
    "product-links",
    "classification-category",
    "pinterest-enabled-flag",
    "facebook-enabled-flag",
    "store-attributes",
];

/// Child order for `<category>`, per the catalog XSD (`legacy/NI/ni_staging_merge.py:45-50`).
pub const ORDEN_CATEGORIA: &[&str] = &[
    "display-name",
    "description",
    "online-flag",
    "online-from",
    "online-to",
    "variation-groups",
    "parent",
    "position",
    "thumbnail",
    "image",
    "template",
    "search-placement",
    "search-rank",
    "sitemap-included-flag",
    "sitemap-changefrequency",
    "sitemap-priority",
    "page-attributes",
    "custom-attributes",
    "category-links",
    "refinement-definitions",
];

#[cfg(test)]
mod tests {
    use super::*;
    use catalog_domain::xml::XmlNode;
    use catalog_domain::xml_tree::insert_in_order;

    #[test]
    fn the_order_tables_match_the_reference_verbatim() {
        assert_eq!(ORDEN_PRODUCTO.len(), 41);
        assert_eq!(ORDEN_PRODUCTO[0], "ean");
        assert_eq!(ORDEN_PRODUCTO[19], "images");
        assert_eq!(ORDEN_PRODUCTO[29], "page-attributes");
        assert_eq!(ORDEN_PRODUCTO[30], "custom-attributes");
        assert_eq!(ORDEN_PRODUCTO[40], "store-attributes");
        assert_eq!(ORDEN_CATEGORIA.len(), 20);
        assert_eq!(ORDEN_CATEGORIA[0], "display-name");
        assert_eq!(ORDEN_CATEGORIA[16], "page-attributes");
    }

    #[test]
    fn inserting_a_real_product_tag_respects_the_real_rank() {
        let mut product = XmlNode::new("product");
        product.child(XmlNode::new("images"));
        product.child(XmlNode::new("custom-attributes"));
        insert_in_order(
            &mut product,
            ORDEN_PRODUCTO,
            XmlNode::new("page-attributes"),
        );
        let names: Vec<&str> = product.children.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["images", "page-attributes", "custom-attributes"]);
    }
}
