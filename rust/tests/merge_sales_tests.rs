//! Sales-merge tests mirroring `legacy/NI/tests/test_ni_staging_merge.py`
//! (`MergeSalesTest` `:335-401`).

use catalog_application::engine::merge::{merge_sales, merge_sales_decided};
use catalog_application::merge_review::{
    Decision, DecisionJournal, EntityId, LoggedChange, ProposedChange,
};
use catalog_domain::{SalesReport, XmlDocument, XmlNode, to_xml_string};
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

// ---------------------------------------------------------------------------
// Decision plumbing (Stage 4B Task 1)
// ---------------------------------------------------------------------------

/// The tree as one comparable string.
fn xml(tree: &XmlNode) -> String {
    to_xml_string(&XmlDocument {
        declaration: false,
        root: tree.clone(),
    })
}

/// Runs the decided sales merge and returns tree, report, and journal log.
fn decided_sales(
    generated: &XmlNode,
    baseline: &XmlNode,
    merged_master: &XmlNode,
    mut decide: impl FnMut(&ProposedChange) -> Decision,
) -> (XmlNode, SalesReport, Vec<LoggedChange>) {
    let mut journal = DecisionJournal::new(&mut decide);
    let (tree, report) = merge_sales_decided(generated, baseline, merged_master, &mut journal);
    (tree, report, journal.into_entries())
}

#[test]
fn all_approved_decisions_reproduce_the_current_sales_output() {
    let (reference, reference_report) = merge_sales(&gen_sales(), &stg_sales(), &master());
    let (decided, decided_report, entries) =
        decided_sales(&gen_sales(), &stg_sales(), &master(), |_| {
            Decision::Approved
        });
    assert_eq!(xml(&reference), xml(&decided));
    assert_eq!(reference_report, decided_report);
    assert!(!entries.is_empty());
    assert!(
        entries
            .iter()
            .all(|entry| entry.decision == Decision::Approved)
    );
}

#[test]
fn a_rejected_display_name_keeps_the_generated_names() {
    let (merged, report, entries) =
        decided_sales(&gen_sales(), &stg_sales(), &master(), |change| {
            if change.entity == EntityId::Category("accesorios-moviles".to_string())
                && change.attribute == "display-names"
            {
                Decision::Rejected
            } else {
                Decision::Approved
            }
        });
    // The clean display-name survives...
    let acc = category(&merged, "accesorios-moviles");
    let names: Vec<&str> = acc
        .children
        .iter()
        .filter(|c| c.name == "display-name")
        .map(|c| c.text.as_str())
        .collect();
    assert_eq!(names, ["accesorios-moviles"]);
    // ...and the category stops claiming staging's texts won: it had no other
    // text change, so nothing applied for it.
    assert_eq!(report.categorias_con_textos_de_staging, ["telefonos"]);
    let entry = entries
        .iter()
        .find(|entry| {
            entry.change.entity == EntityId::Category("accesorios-moviles".to_string())
                && entry.change.attribute == "display-names"
        })
        .expect("the display-names change was asked");
    assert_eq!(entry.decision, Decision::Rejected);
    assert_eq!(entry.change.kind, "updated");
    assert!(entry.change.old.contains("accesorios-moviles"));
    assert!(entry.change.proposed.contains("Accesorios moviles"));
}

#[test]
fn a_rejected_baseline_only_category_is_not_added_and_its_assignments_are_not_proposed() {
    let fallback_master = master_with(vec![el(
        "product",
        &[("product-id", "FALLBACK")],
        "",
        vec![el("brand", &[], "DELL", vec![])],
    )]);
    let (merged, report, entries) = decided_sales(
        &gen_sales(),
        &stg_sales(),
        &fallback_master,
        |change| {
            if change.attribute == "category"
                && matches!(&change.entity, EntityId::Category(id) if id == "renovacion" || id == "samsung")
            {
                Decision::Rejected
            } else {
                Decision::Approved
            }
        },
    );
    // The rejected categories are absent from the tree and the report...
    for cid in ["renovacion", "samsung"] {
        assert!(
            !merged
                .children
                .iter()
                .any(|c| c.name == "category" && attr_of(c, "category-id") == Some(cid)),
            "category {cid} must not be added"
        );
    }
    assert_eq!(report.categorias_de_staging, ["apple", "xiaomi"]);
    // ...so no assignment references them: step 4 gates on the report list
    // and steps 3/5 on the output's category set.
    assert!(
        assignments(&merged)
            .keys()
            .all(|(cid, _)| cid != "renovacion" && cid != "samsung")
    );
    // Control: approved brand categories still work.
    assert_eq!(report.marcas.get("xiaomi"), Some(&vec!["X1".to_string()]));
    assert_eq!(report.marcas.get("apple"), Some(&vec!["NEW1".to_string()]));
    assert!(!report.marcas.contains_key("samsung"));
    let rejected: Vec<&LoggedChange> = entries
        .iter()
        .filter(|entry| {
            entry.decision == Decision::Rejected && entry.change.attribute == "category"
        })
        .collect();
    assert_eq!(rejected.len(), 2);
}

#[test]
fn a_rejected_assignment_leaves_the_product_unassigned_and_the_report_silent() {
    let fallback_master = master_with(vec![el(
        "product",
        &[("product-id", "FALLBACK")],
        "",
        vec![el("brand", &[], "DELL", vec![])],
    )]);
    let (merged, report, entries) =
        decided_sales(&gen_sales(), &stg_sales(), &fallback_master, |change| {
            if change.entity == EntityId::Product("FALLBACK".to_string())
                && change.attribute == "category-assignment:telefonos"
            {
                Decision::Rejected
            } else {
                Decision::Approved
            }
        });
    let a = assignments(&merged);
    assert_eq!(assignment(&a, "telefonos", "FALLBACK"), None);
    // The product's other approved assignment still applies. The baseline
    // flags BOTH FALLBACK assignments as primary; with the first rejected,
    // the accesorios assignment keeps its own flag (the reference's "first
    // flagged primary among the applied ones" rule).
    assert_eq!(assignment(&a, "accesorios-moviles", "FALLBACK"), Some(true));
    assert_eq!(
        report.fallback_staging.get("FALLBACK"),
        Some(&vec!["accesorios-moviles".to_string()])
    );
    let entry = entries
        .iter()
        .find(|entry| {
            entry.change.entity == EntityId::Product("FALLBACK".to_string())
                && entry.change.attribute == "category-assignment:telefonos"
        })
        .expect("the assignment was asked");
    assert_eq!(entry.decision, Decision::Rejected);
    assert_eq!(entry.change.old, "");
    assert_eq!(entry.change.proposed, "telefonos");
}

#[test]
fn a_blank_attribute_add_is_still_reviewable() {
    let clean = catalog(
        "NI_catalog_storefront",
        vec![el(
            "category",
            &[("category-id", "c1")],
            "",
            vec![el("parent", &[], "root", vec![])],
        )],
    );
    let stg = catalog(
        "NI_catalog_storefront",
        vec![el(
            "category",
            &[("category-id", "c1")],
            "",
            vec![
                el("parent", &[], "root", vec![]),
                el(
                    "custom-attributes",
                    &[],
                    "",
                    vec![el(
                        "custom-attribute",
                        &[("attribute-id", "vacio")],
                        "",
                        vec![],
                    )],
                ),
            ],
        )],
    );
    let master_doc = catalog("NI_master_catalog", vec![]);

    // Approve-all copies the blank attribute, exactly as the reference does.
    let (approved, _report, entries) =
        decided_sales(&clean, &stg, &master_doc, |_| Decision::Approved);
    let c1 = category(&approved, "c1");
    let container = c1
        .children
        .iter()
        .find(|c| c.name == "custom-attributes")
        .expect("the blank attribute was copied");
    assert!(
        container
            .children
            .iter()
            .any(|c| attr_of(c, "attribute-id") == Some("vacio"))
    );
    // Absent vs blank differs, so the change was proposed even though both
    // rendered values are empty.
    let entry = entries
        .iter()
        .find(|entry| entry.change.attribute == "custom-attribute:vacio")
        .expect("the blank add was logged");
    assert_eq!(entry.change.kind, "added");
    assert_eq!(entry.change.old, "");
    assert_eq!(entry.change.proposed, "");
    assert_eq!(entry.decision, Decision::Approved);

    // Rejected: the clean shape is preserved, container and all.
    let (merged, _report, _entries) =
        decided_sales(&clean, &stg, &master_doc, |_| Decision::Rejected);
    let c1 = category(&merged, "c1");
    assert!(c1.children.iter().all(|c| c.name != "custom-attributes"));
}

#[test]
fn a_rejected_brand_assignment_is_asked_exactly_once() {
    // Sales step 5 (`engine/merge.rs:476`) re-reaches a brand assignment that an
    // earlier step already asked and the decider rejected: the rejected key
    // never enters the applied set, so without an asked-set the identical
    // key would be re-proposed (duplicate journal entry - the Stage 4B
    // review minor: duplicate row / resolved / counter).
    use catalog_application::XmlReader;
    use catalog_application::engine::merge::merge_master;
    use catalog_infrastructure::XmlFileReader;
    use std::path::PathBuf;

    let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/ni"));
    let clean_master = XmlFileReader
        .read(&root.join("current-generated/NI-cargaX-master.xml"))
        .unwrap();
    let base_master = XmlFileReader
        .read(&root.join("merge-baseline/backup_25-11-26_master_NI.xml"))
        .unwrap();
    let clean_sales = XmlFileReader
        .read(&root.join("current-generated/NI-cargaX-sales.xml"))
        .unwrap();
    let base_sales = XmlFileReader
        .read(&root.join("merge-baseline/backup_25-11-26_storefront_NI.xml"))
        .unwrap();
    let (merged_master, _master_report) = merge_master(&clean_master, &base_master);

    // Approve-all first: the brand keys sales step 5 actually handles.
    let (_tree, report, _entries) =
        decided_sales(&clean_sales, &base_sales, &merged_master, |_| {
            Decision::Approved
        });
    let marcas: Vec<(String, Vec<String>)> = report
        .marcas
        .iter()
        .map(|(cid, pids)| (cid.clone(), pids.clone()))
        .collect();
    assert!(!marcas.is_empty(), "the fixtures exercise sales step 5");

    // Rejecting any one of them must not make the merge ask it twice.
    for (cid, pids) in &marcas {
        for pid in pids {
            let (_tree, _report, entries) = decided_sales(
                &clean_sales,
                &base_sales,
                &merged_master,
                |change: &ProposedChange| {
                    if change.attribute == format!("category-assignment:{cid}")
                        && change.entity == EntityId::Product(pid.clone())
                    {
                        Decision::Rejected
                    } else {
                        Decision::Approved
                    }
                },
            );
            let mut seen = std::collections::HashSet::new();
            for entry in &entries {
                let key = format!("{}|{}", entry.change.entity.key(), entry.change.attribute);
                assert!(
                    seen.insert(key.clone()),
                    "a rejected brand assignment was re-proposed under an identical key: {key}"
                );
            }
        }
    }
}
