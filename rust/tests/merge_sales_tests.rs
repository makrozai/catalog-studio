//! Sales-merge tests mirroring `NI/tests/test_ni_staging_merge.py`
//! (`MergeSalesTest` `:335-401`).

use catalog_application::ni::merge::merge_sales;
use catalog_domain::XmlNode;
use std::collections::{BTreeMap, BTreeSet};

/// `<element name attr="v">text</element>` or a container when `text` is empty.
fn el(name: &str, attrs: &[(&str, &str)], text: &str, children: Vec<XmlNode>) -> XmlNode {
    let mut node = if text.is_empty() {
        XmlNode::new(name)
    } else {
        XmlNode::text_node(name, text)
    };
    for (key, value) in attrs {
        node.attr(*key, *value);
    }
    for child in children {
        node.child(child);
    }
    node
}

fn catalog(catalog_id: &str, children: Vec<XmlNode>) -> XmlNode {
    let mut root = XmlNode::new("catalog");
    root.attr(
        "xmlns",
        "http://www.demandware.com/xml/impex/catalog/2006-10-31",
    );
    root.attr("catalog-id", catalog_id);
    root.child(XmlNode::new("header"));
    for child in children {
        root.child(child);
    }
    root
}

/// A `<category-assignment>` element; `primary` adds `<primary-flag>true</primary-flag>`.
fn assignment_element(cid: &str, pid: &str, primary: bool) -> XmlNode {
    let mut node = XmlNode::new("category-assignment");
    node.attr("category-id", cid).attr("product-id", pid);
    if primary {
        node.child(XmlNode::text_node("primary-flag", "true"));
    }
    node
}

fn branded(pid: &str, brand: &str) -> XmlNode {
    el(
        "product",
        &[("product-id", pid)],
        "",
        vec![el("brand", &[], brand, vec![])],
    )
}

/// The reference master (`GEN_MASTER`): merge_sales reads only `product-id`,
/// `<brand>`, and the variant path, so products carry exactly those.
fn master_with(extra: Vec<XmlNode>) -> XmlNode {
    let mut products = vec![
        branded("P1", "Samsung"),
        branded("V1", "Samsung"),
        branded("A1", "Samsung"),
        branded("X1", "Xiaomi"),
        branded("NEW1", "Apple"),
    ];
    products.extend(extra);
    catalog("NI_master_catalog", products)
}

fn master() -> XmlNode {
    master_with(vec![])
}

// ---------------------------------------------------------------------------
// Fixtures — `GEN_SALES` / `STG_SALES` (reference `:98-167`)
// ---------------------------------------------------------------------------

fn gen_sales() -> XmlNode {
    catalog(
        "NI_catalog_storefront",
        vec![
            el(
                "category",
                &[("category-id", "root")],
                "",
                vec![el(
                    "display-name",
                    &[("xml:lang", "x-default")],
                    "Sales",
                    vec![],
                )],
            ),
            el(
                "category",
                &[("category-id", "telefonos")],
                "",
                vec![
                    el(
                        "display-name",
                        &[("xml:lang", "x-default")],
                        "telefonos",
                        vec![],
                    ),
                    el(
                        "description",
                        &[("xml:lang", "x-default")],
                        "Desc SHEET",
                        vec![],
                    ),
                    el("online-flag", &[], "true", vec![]),
                    el("parent", &[], "root", vec![]),
                    el("template", &[], "", vec![]),
                    el("page-attributes", &[], "", vec![]),
                    el(
                        "custom-attributes",
                        &[],
                        "",
                        vec![
                            el(
                                "custom-attribute",
                                &[("attribute-id", "enableCompare")],
                                "false",
                                vec![],
                            ),
                            el(
                                "custom-attribute",
                                &[("attribute-id", "showInMenu")],
                                "true",
                                vec![],
                            ),
                        ],
                    ),
                ],
            ),
            el(
                "category",
                &[("category-id", "accesorios-moviles")],
                "",
                vec![
                    el(
                        "display-name",
                        &[("xml:lang", "x-default")],
                        "accesorios-moviles",
                        vec![],
                    ),
                    el("online-flag", &[], "true", vec![]),
                    el("parent", &[], "root", vec![]),
                    el("page-attributes", &[], "", vec![]),
                    el("custom-attributes", &[], "", vec![]),
                ],
            ),
            assignment_element("telefonos", "P1", true),
            assignment_element("telefonos", "V1", true),
            assignment_element("accesorios-moviles", "A1", true),
            assignment_element("accesorios-moviles", "X1", true),
        ],
    )
}

fn stg_sales() -> XmlNode {
    catalog(
        "NI_catalog_storefront",
        vec![
            el(
                "category",
                &[("category-id", "root")],
                "",
                vec![el(
                    "display-name",
                    &[("xml:lang", "x-default")],
                    "Sales Catalog",
                    vec![],
                )],
            ),
            el(
                "category",
                &[("category-id", "telefonos")],
                "",
                vec![
                    el(
                        "display-name",
                        &[("xml:lang", "x-default")],
                        "Telefonos",
                        vec![],
                    ),
                    el(
                        "display-name",
                        &[("xml:lang", "es-NI")],
                        "Telefonos NI",
                        vec![],
                    ),
                    el(
                        "description",
                        &[("xml:lang", "x-default")],
                        "Desc STAGING",
                        vec![],
                    ),
                    el("online-flag", &[], "true", vec![]),
                    el("parent", &[], "root", vec![]),
                    el("template", &[], "", vec![]),
                    el(
                        "page-attributes",
                        &[],
                        "",
                        vec![el(
                            "page-title",
                            &[("xml:lang", "x-default")],
                            "SEO telefonos",
                            vec![],
                        )],
                    ),
                    el(
                        "custom-attributes",
                        &[],
                        "",
                        vec![
                            el(
                                "custom-attribute",
                                &[("attribute-id", "showInMenu")],
                                "false",
                                vec![],
                            ),
                            el(
                                "custom-attribute",
                                &[("attribute-id", "cenCategoryTitle")],
                                "Titulo",
                                vec![],
                            ),
                        ],
                    ),
                ],
            ),
            el(
                "category",
                &[("category-id", "accesorios-moviles")],
                "",
                vec![
                    el(
                        "display-name",
                        &[("xml:lang", "x-default")],
                        "Accesorios moviles",
                        vec![],
                    ),
                    el("parent", &[], "root", vec![]),
                ],
            ),
            el(
                "category",
                &[("category-id", "samsung")],
                "",
                vec![
                    el(
                        "display-name",
                        &[("xml:lang", "x-default")],
                        "samsung",
                        vec![],
                    ),
                    el("online-flag", &[], "true", vec![]),
                    el("parent", &[], "telefonos", vec![]),
                ],
            ),
            el(
                "category",
                &[("category-id", "xiaomi")],
                "",
                vec![
                    el(
                        "display-name",
                        &[("xml:lang", "x-default")],
                        "Xiaomi",
                        vec![],
                    ),
                    el("online-flag", &[], "true", vec![]),
                    el("parent", &[], "root", vec![]),
                ],
            ),
            el(
                "category",
                &[("category-id", "apple")],
                "",
                vec![
                    el(
                        "display-name",
                        &[("xml:lang", "x-default")],
                        "Apple",
                        vec![],
                    ),
                    el("parent", &[], "root", vec![]),
                ],
            ),
            el(
                "category",
                &[("category-id", "renovacion")],
                "",
                vec![
                    el(
                        "display-name",
                        &[("xml:lang", "x-default")],
                        "Renovacion",
                        vec![],
                    ),
                    el("parent", &[], "root", vec![]),
                    el(
                        "custom-attributes",
                        &[],
                        "",
                        vec![el(
                            "custom-attribute",
                            &[("attribute-id", "showInMenu")],
                            "false",
                            vec![],
                        )],
                    ),
                ],
            ),
            assignment_element("samsung", "P1", false),
            assignment_element("renovacion", "V1", false),
            assignment_element("renovacion", "ONLYSTG", false),
            assignment_element("accesorios-moviles", "NEW1", false),
            assignment_element("telefonos", "FALLBACK", true),
            assignment_element("accesorios-moviles", "FALLBACK", true),
            assignment_element("borrada", "FALLBACK", false),
        ],
    )
}

// ---------------------------------------------------------------------------
// Helpers (reference `:170-181`)
// ---------------------------------------------------------------------------

fn category<'a>(root: &'a XmlNode, cid: &str) -> &'a XmlNode {
    root.children
        .iter()
        .find(|c| c.name == "category" && attr_of(c, "category-id") == Some(cid))
        .unwrap_or_else(|| panic!("category {cid} not found"))
}

fn attr_of<'a>(node: &'a XmlNode, key: &str) -> Option<&'a str> {
    node.attributes
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn child<'a>(node: &'a XmlNode, name: &str) -> &'a XmlNode {
    node.children
        .iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("missing child {name}"))
}

fn children_names(node: &XmlNode) -> Vec<&str> {
    node.children.iter().map(|c| c.name.as_str()).collect()
}

/// `category-id, product-id -> has <primary-flag>` for every assignment.
fn assignments(root: &XmlNode) -> BTreeMap<(String, String), bool> {
    root.children
        .iter()
        .filter(|c| c.name == "category-assignment")
        .filter_map(|a| {
            Some((
                (
                    attr_of(a, "category-id")?.to_string(),
                    attr_of(a, "product-id")?.to_string(),
                ),
                a.children.iter().any(|c| c.name == "primary-flag"),
            ))
        })
        .collect()
}

/// Presence and primary flag of one assignment (`None` = absent).
fn assignment(
    assignments: &BTreeMap<(String, String), bool>,
    cid: &str,
    pid: &str,
) -> Option<bool> {
    assignments
        .get(&(cid.to_string(), pid.to_string()))
        .copied()
}

// ---------------------------------------------------------------------------
// MergeSalesTest — reference `:335-401`
// ---------------------------------------------------------------------------

#[test]
fn baseline_texts_and_attributes_replace_generated_ones_but_description_stays() {
    let (merged, _report) = merge_sales(&gen_sales(), &stg_sales(), &master());
    let tel = category(&merged, "telefonos");

    let names: BTreeMap<&str, &str> = tel
        .children
        .iter()
        .filter(|c| c.name == "display-name")
        .filter_map(|d| Some((attr_of(d, "xml:lang")?, d.text.as_str())))
        .collect();
    assert_eq!(
        names,
        BTreeMap::from([("x-default", "Telefonos"), ("es-NI", "Telefonos NI")])
    );
    assert_eq!(child(tel, "description").text, "Desc SHEET");
    assert_eq!(
        child(child(tel, "page-attributes"), "page-title").text,
        "SEO telefonos"
    );

    let attrs: BTreeMap<&str, &str> = child(tel, "custom-attributes")
        .children
        .iter()
        .filter(|c| c.name == "custom-attribute")
        .filter_map(|c| Some((attr_of(c, "attribute-id")?, c.text.as_str())))
        .collect();
    assert_eq!(
        attrs,
        BTreeMap::from([
            ("enableCompare", "false"),
            ("showInMenu", "false"),
            ("cenCategoryTitle", "Titulo"),
        ])
    );

    let names = children_names(tel);
    assert_eq!(&names[..2], ["display-name", "display-name"]);
}

#[test]
fn baseline_display_names_go_to_the_front_in_baseline_order() {
    let (merged, _report) = merge_sales(&gen_sales(), &stg_sales(), &master());
    let tel = category(&merged, "telefonos");
    assert_eq!(tel.children[0].name, "display-name");
    assert_eq!(tel.children[1].name, "display-name");
    let front: Vec<(&str, &str)> = tel.children[..2]
        .iter()
        .map(|d| (attr_of(d, "xml:lang").unwrap_or(""), d.text.as_str()))
        .collect();
    assert_eq!(
        front,
        [("x-default", "Telefonos"), ("es-NI", "Telefonos NI")]
    );
}

#[test]
fn baseline_only_categories_are_inserted_after_the_last_generated_category() {
    let (merged, report) = merge_sales(&gen_sales(), &stg_sales(), &master());
    for cid in ["samsung", "xiaomi", "apple", "renovacion"] {
        assert!(
            merged
                .children
                .iter()
                .any(|c| c.name == "category" && attr_of(c, "category-id") == Some(cid)),
            "missing category {cid}"
        );
    }
    let tags = children_names(&merged);
    let last_category = tags.iter().rposition(|t| *t == "category").unwrap();
    let first_assignment = tags
        .iter()
        .position(|t| *t == "category-assignment")
        .unwrap();
    assert!(last_category < first_assignment);
    assert_eq!(
        report.categorias_de_staging,
        ["apple", "renovacion", "samsung", "xiaomi"]
    );
}

#[test]
fn brand_categories_follow_the_branch_rules_and_are_reported() {
    let (merged, report) = merge_sales(&gen_sales(), &stg_sales(), &master());
    let a = assignments(&merged);
    // samsung hangs from telefonos: only products already assigned to telefonos
    assert!(assignment(&a, "samsung", "P1").is_some());
    assert!(assignment(&a, "samsung", "V1").is_some());
    assert!(assignment(&a, "samsung", "A1").is_none());
    // xiaomi hangs from root: any assigned product of that brand enters
    assert!(assignment(&a, "xiaomi", "X1").is_some());
    // NEW1 had no category in the generated file: it inherits staging's and
    // that is why it enters apple
    assert_eq!(assignment(&a, "samsung", "V1"), Some(false));
    assert_eq!(
        report.marcas,
        BTreeMap::from([
            ("apple".to_string(), vec!["NEW1".to_string()]),
            (
                "samsung".to_string(),
                vec!["P1".to_string(), "V1".to_string()]
            ),
            ("xiaomi".to_string(), vec!["X1".to_string()]),
        ])
    );
}

#[test]
fn assignments_to_baseline_categories_exist_only_for_master_products() {
    let (merged, _report) = merge_sales(&gen_sales(), &stg_sales(), &master());
    let a = assignments(&merged);
    assert!(assignment(&a, "renovacion", "V1").is_some());
    assert!(assignment(&a, "renovacion", "ONLYSTG").is_none());
}

#[test]
fn fallback_assigns_products_with_no_categories_and_skips_unknown_ones() {
    // A master product without assignments inherits staging's categories.
    let fallback_master = master_with(vec![el(
        "product",
        &[("product-id", "FALLBACK")],
        "",
        vec![el("brand", &[], "DELL", vec![])],
    )]);
    let (merged, report) = merge_sales(&gen_sales(), &stg_sales(), &fallback_master);
    let a = assignments(&merged);
    assert_eq!(assignment(&a, "telefonos", "FALLBACK"), Some(true));
    assert_eq!(
        assignment(&a, "accesorios-moviles", "FALLBACK"),
        Some(false)
    );
    assert!(assignment(&a, "borrada", "FALLBACK").is_none());
    assert_eq!(
        report.fallback_staging.get("FALLBACK"),
        Some(&vec![
            "telefonos".to_string(),
            "accesorios-moviles".to_string()
        ])
    );

    // Without that product the fallback only covers NEW1 (:389).
    let (merged, report) = merge_sales(&gen_sales(), &stg_sales(), &master());
    let a = assignments(&merged);
    assert!(assignment(&a, "telefonos", "FALLBACK").is_none());
    assert_eq!(
        report.fallback_staging,
        BTreeMap::from([("NEW1".to_string(), vec!["accesorios-moviles".to_string()])])
    );
}

#[test]
fn no_assignment_is_duplicated() {
    let (merged, _report) = merge_sales(&gen_sales(), &stg_sales(), &master());
    let pairs: Vec<(String, String)> = merged
        .children
        .iter()
        .filter(|c| c.name == "category-assignment")
        .filter_map(|a| {
            Some((
                attr_of(a, "category-id")?.to_string(),
                attr_of(a, "product-id")?.to_string(),
            ))
        })
        .collect();
    let unique: BTreeSet<(String, String)> = pairs.iter().cloned().collect();
    assert_eq!(pairs.len(), unique.len());
}

#[test]
fn generated_primary_flags_are_untouched() {
    let (merged, _report) = merge_sales(&gen_sales(), &stg_sales(), &master());
    let a = assignments(&merged);
    assert_eq!(assignment(&a, "telefonos", "P1"), Some(true));
    assert_eq!(assignment(&a, "accesorios-moviles", "A1"), Some(true));
}

#[test]
fn a_parent_without_brand_inherits_from_its_first_branded_variant() {
    // `marcas_de_productos` (`:189-204`): a product without `<brand>` takes
    // the slug of its first branded variant.
    let variant_master = catalog(
        "NI_master_catalog",
        vec![
            el(
                "product",
                &[("product-id", "P2")],
                "",
                vec![el(
                    "variations",
                    &[],
                    "",
                    vec![el(
                        "variants",
                        &[],
                        "",
                        vec![el("variant", &[("product-id", "V1")], "", vec![])],
                    )],
                )],
            ),
            branded("V1", "Samsung"),
        ],
    );
    let generated = catalog(
        "NI_catalog_storefront",
        vec![
            el(
                "category",
                &[("category-id", "telefonos")],
                "",
                vec![
                    el(
                        "display-name",
                        &[("xml:lang", "x-default")],
                        "telefonos",
                        vec![],
                    ),
                    el("parent", &[], "root", vec![]),
                ],
            ),
            assignment_element("telefonos", "P2", true),
        ],
    );
    let stg = catalog(
        "NI_catalog_storefront",
        vec![el(
            "category",
            &[("category-id", "samsung")],
            "",
            vec![
                el(
                    "display-name",
                    &[("xml:lang", "x-default")],
                    "samsung",
                    vec![],
                ),
                el("parent", &[], "telefonos", vec![]),
            ],
        )],
    );

    let (merged, report) = merge_sales(&generated, &stg, &variant_master);
    let a = assignments(&merged);
    assert_eq!(assignment(&a, "samsung", "P2"), Some(false));
    assert_eq!(report.marcas.get("samsung"), Some(&vec!["P2".to_string()]));
}
