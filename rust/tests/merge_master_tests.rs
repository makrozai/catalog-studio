//! Master-merge tests mirroring `legacy/NI/tests/test_ni_staging_merge.py`
//! (`MergeMasterTest` `:183-284`, `MergeMasterStagingAttributesTest` `:286-333`).

use catalog_application::engine::merge::{merge_master, merge_master_decided};
use catalog_application::merge_review::{
    Decision, DecisionJournal, EntityId, LoggedChange, ProposedChange,
};
use catalog_domain::{MasterReport, XmlDocument, XmlNode, to_xml_string};
use std::collections::BTreeMap;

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

fn catalog(products: Vec<XmlNode>) -> XmlNode {
    let mut root = XmlNode::new("catalog");
    root.attr(
        "xmlns",
        "http://www.demandware.com/xml/impex/catalog/2006-10-31",
    );
    root.attr("catalog-id", "NI_master_catalog");
    root.child(XmlNode::new("header"));
    for product in products {
        root.child(product);
    }
    root
}

fn attr_of<'a>(node: &'a XmlNode, key: &str) -> Option<&'a str> {
    node.attributes
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn product<'a>(root: &'a XmlNode, pid: &str) -> &'a XmlNode {
    root.children
        .iter()
        .find(|c| c.name == "product" && attr_of(c, "product-id") == Some(pid))
        .unwrap_or_else(|| panic!("product {pid} not found"))
}

fn find_product<'a>(root: &'a XmlNode, pid: &str) -> Option<&'a XmlNode> {
    root.children
        .iter()
        .find(|c| c.name == "product" && attr_of(c, "product-id") == Some(pid))
}

fn child<'a>(node: &'a XmlNode, name: &str) -> &'a XmlNode {
    node.children
        .iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("missing child {name}"))
}

fn child_opt<'a>(node: &'a XmlNode, name: &str) -> Option<&'a XmlNode> {
    node.children.iter().find(|c| c.name == name)
}

fn children_names(node: &XmlNode) -> Vec<&str> {
    node.children.iter().map(|c| c.name.as_str()).collect()
}

/// The `custom-attributes` children indexed by `attribute-id`, or an empty map
/// when the container is missing (reference helper `attrs_of`, `:279-283`).
fn attrs_of(product: &XmlNode) -> BTreeMap<&str, &XmlNode> {
    child_opt(product, "custom-attributes")
        .map(|container| {
            container
                .children
                .iter()
                .filter(|c| c.name == "custom-attribute")
                .filter_map(|c| attr_of(c, "attribute-id").map(|id| (id, c)))
                .collect()
        })
        .unwrap_or_default()
}

fn image_path<'a>(root: &'a XmlNode, pid: &str) -> Option<&'a str> {
    child_opt(product(root, pid), "images")
        .map(|images| child(images, "image-group"))
        .map(|group| child(group, "image"))
        .and_then(|image| attr_of(image, "path"))
}

// ---------------------------------------------------------------------------
// Fixture A — `GEN_MASTER` / `STG_MASTER` (reference `:29-96`)
// ---------------------------------------------------------------------------

fn gen_master_a() -> XmlNode {
    catalog(vec![
        el(
            "product",
            &[("product-id", "P1")],
            "",
            vec![
                el(
                    "display-name",
                    &[("xml:lang", "x-default")],
                    "Phone One SHEET",
                    vec![],
                ),
                el("online-flag", &[], "true", vec![]),
                el(
                    "images",
                    &[],
                    "",
                    vec![el(
                        "image-group",
                        &[("view-type", "large")],
                        "",
                        vec![el("image", &[("path", "gen.jpg")], "", vec![])],
                    )],
                ),
                el("brand", &[], "Samsung", vec![]),
                el(
                    "custom-attributes",
                    &[],
                    "",
                    vec![el(
                        "custom-attribute",
                        &[("attribute-id", "cen_color")],
                        "Negro",
                        vec![],
                    )],
                ),
                el(
                    "variations",
                    &[],
                    "",
                    vec![el(
                        "variants",
                        &[],
                        "",
                        vec![el("variant", &[("product-id", "V1")], "", vec![])],
                    )],
                ),
                el("store-attributes", &[], "", vec![]),
            ],
        ),
        el(
            "product",
            &[("product-id", "V1")],
            "",
            vec![
                el(
                    "display-name",
                    &[("xml:lang", "x-default")],
                    "Phone One 128",
                    vec![],
                ),
                el("online-flag", &[], "true", vec![]),
                el("brand", &[], "Samsung", vec![]),
                el(
                    "custom-attributes",
                    &[],
                    "",
                    vec![el(
                        "custom-attribute",
                        &[("attribute-id", "cen_color")],
                        "Negro",
                        vec![],
                    )],
                ),
                el("options", &[], "", vec![]),
                el("store-attributes", &[], "", vec![]),
            ],
        ),
        el(
            "product",
            &[("product-id", "A1")],
            "",
            vec![
                el("online-flag", &[], "true", vec![]),
                el("brand", &[], "Samsung", vec![]),
                el("custom-attributes", &[], "", vec![]),
                el("store-attributes", &[], "", vec![]),
            ],
        ),
        el(
            "product",
            &[("product-id", "X1")],
            "",
            vec![
                el("online-flag", &[], "true", vec![]),
                el("brand", &[], "Xiaomi", vec![]),
                el("custom-attributes", &[], "", vec![]),
                el("store-attributes", &[], "", vec![]),
            ],
        ),
        el(
            "product",
            &[("product-id", "NEW1")],
            "",
            vec![
                el("online-flag", &[], "true", vec![]),
                el(
                    "images",
                    &[],
                    "",
                    vec![el(
                        "image-group",
                        &[("view-type", "large")],
                        "",
                        vec![el("image", &[("path", "new.jpg")], "", vec![])],
                    )],
                ),
                el("brand", &[], "Apple", vec![]),
                el("custom-attributes", &[], "", vec![]),
                el("store-attributes", &[], "", vec![]),
            ],
        ),
    ])
}

fn stg_master_a() -> XmlNode {
    catalog(vec![
        el(
            "product",
            &[("product-id", "P1")],
            "",
            vec![
                el(
                    "display-name",
                    &[("xml:lang", "x-default")],
                    "Phone One STAGING",
                    vec![],
                ),
                el("online-flag", &[], "false", vec![]),
                el(
                    "images",
                    &[],
                    "",
                    vec![el(
                        "image-group",
                        &[("view-type", "large")],
                        "",
                        vec![el(
                            "image",
                            &[("path", "stg.jpg")],
                            "",
                            vec![el("alt", &[("xml:lang", "x-default")], "Alt P1", vec![])],
                        )],
                    )],
                ),
                el("brand", &[], "Samsung", vec![]),
                el(
                    "page-attributes",
                    &[],
                    "",
                    vec![el(
                        "page-title",
                        &[("xml:lang", "x-default")],
                        "SEO P1",
                        vec![],
                    )],
                ),
                el(
                    "custom-attributes",
                    &[],
                    "",
                    vec![el(
                        "custom-attribute",
                        &[("attribute-id", "cen_color")],
                        "Azul",
                        vec![],
                    )],
                ),
                el("store-attributes", &[], "", vec![]),
            ],
        ),
        el(
            "product",
            &[("product-id", "V1")],
            "",
            vec![
                el("online-flag", &[], "true", vec![]),
                el("brand", &[], "Samsung", vec![]),
                el(
                    "page-attributes",
                    &[],
                    "",
                    vec![el(
                        "page-title",
                        &[("xml:lang", "x-default")],
                        "SEO V1",
                        vec![],
                    )],
                ),
                el("custom-attributes", &[], "", vec![]),
                el("options", &[], "", vec![]),
                el(
                    "classification-category",
                    &[("catalog-id", "NI_catalog_storefront")],
                    "samsung",
                    vec![],
                ),
                el("pinterest-enabled-flag", &[], "false", vec![]),
                el("store-attributes", &[], "", vec![]),
            ],
        ),
        el(
            "product",
            &[("product-id", "A1")],
            "",
            vec![
                el("online-flag", &[], "true", vec![]),
                el("page-attributes", &[], "", vec![]),
                el("custom-attributes", &[], "", vec![]),
            ],
        ),
        el(
            "product",
            &[("product-id", "ONLYSTG")],
            "",
            vec![el("online-flag", &[], "true", vec![])],
        ),
    ])
}

// ---------------------------------------------------------------------------
// Fixture B — `GEN_MASTER_ATTRS` / `STG_MASTER_ATTRS` (reference `:233-276`)
// ---------------------------------------------------------------------------

fn gen_master_b() -> XmlNode {
    catalog(vec![
        el(
            "product",
            &[("product-id", "C1")],
            "",
            vec![
                el("online-flag", &[], "true", vec![]),
                el("brand", &[], "Samsung", vec![]),
                el(
                    "custom-attributes",
                    &[],
                    "",
                    vec![
                        el(
                            "custom-attribute",
                            &[("attribute-id", "cen_color")],
                            "Negro",
                            vec![],
                        ),
                        el(
                            "custom-attribute",
                            &[("attribute-id", "cen_vacio")],
                            "",
                            vec![],
                        ),
                    ],
                ),
                el("store-attributes", &[], "", vec![]),
            ],
        ),
        el(
            "product",
            &[("product-id", "C2")],
            "",
            vec![
                el("online-flag", &[], "true", vec![]),
                el("brand", &[], "Samsung", vec![]),
                el("options", &[], "", vec![]),
                el("store-attributes", &[], "", vec![]),
            ],
        ),
        el(
            "product",
            &[("product-id", "NEW2")],
            "",
            vec![
                el("online-flag", &[], "true", vec![]),
                el("custom-attributes", &[], "", vec![]),
            ],
        ),
    ])
}

fn stg_master_b() -> XmlNode {
    catalog(vec![
        el(
            "product",
            &[("product-id", "C1")],
            "",
            vec![
                el("online-flag", &[], "true", vec![]),
                el(
                    "custom-attributes",
                    &[],
                    "",
                    vec![
                        el(
                            "custom-attribute",
                            &[("attribute-id", "cen_color")],
                            "Azul",
                            vec![],
                        ),
                        el(
                            "custom-attribute",
                            &[("attribute-id", "cen_vacio")],
                            "Valor staging",
                            vec![],
                        ),
                        el(
                            "custom-attribute",
                            &[("attribute-id", "pre_price")],
                            "100.00",
                            vec![],
                        ),
                        el(
                            "custom-attribute",
                            &[("attribute-id", "cen_sin_valor")],
                            "",
                            vec![],
                        ),
                        el(
                            "custom-attribute",
                            &[("attribute-id", "planesOptions")],
                            "",
                            vec![
                                el("value", &[], "plan-a", vec![]),
                                el("value", &[], "plan-b", vec![]),
                            ],
                        ),
                    ],
                ),
            ],
        ),
        el(
            "product",
            &[("product-id", "C2")],
            "",
            vec![
                el("online-flag", &[], "true", vec![]),
                el(
                    "custom-attributes",
                    &[],
                    "",
                    vec![
                        el(
                            "custom-attribute",
                            &[("attribute-id", "pre_price")],
                            "200.00",
                            vec![],
                        ),
                        el(
                            "custom-attribute",
                            &[("attribute-id", "cen_lista_vacia")],
                            "",
                            vec![el("value", &[], "", vec![]), el("value", &[], " ", vec![])],
                        ),
                    ],
                ),
            ],
        ),
        el(
            "product",
            &[("product-id", "ONLYSTG2")],
            "",
            vec![el(
                "custom-attributes",
                &[],
                "",
                vec![el(
                    "custom-attribute",
                    &[("attribute-id", "pre_price")],
                    "300.00",
                    vec![],
                )],
            )],
        ),
    ])
}

// ---------------------------------------------------------------------------
// MergeMasterTest — reference `:183-284`
// ---------------------------------------------------------------------------

#[test]
fn the_sheet_wins_on_display_name_online_flag_and_existing_attributes() {
    let (merged, _report) = merge_master(&gen_master_a(), &stg_master_a());
    let p1 = product(&merged, "P1");
    assert_eq!(child(p1, "display-name").text, "Phone One SHEET");
    assert_eq!(child(p1, "online-flag").text, "true");
    assert_eq!(attrs_of(p1)["cen_color"].text, "Negro");
}

#[test]
fn baseline_images_replace_generated_ones_including_alt() {
    let (merged, report) = merge_master(&gen_master_a(), &stg_master_a());
    let images: Vec<_> = product(&merged, "P1")
        .children
        .iter()
        .filter(|c| c.name == "images")
        .collect();
    assert_eq!(images.len(), 1);
    let image = child(child(images[0], "image-group"), "image");
    assert_eq!(attr_of(image, "path"), Some("stg.jpg"));
    assert_eq!(child(image, "alt").text, "Alt P1");
    assert_eq!(report.imagenes_de_staging, ["P1"]);
}

#[test]
fn a_generated_only_product_keeps_its_generated_images() {
    let (merged, _report) = merge_master(&gen_master_a(), &stg_master_a());
    assert_eq!(image_path(&merged, "NEW1"), Some("new.jpg"));
}

#[test]
fn page_attributes_are_inserted_in_schema_order() {
    let (merged, _report) = merge_master(&gen_master_a(), &stg_master_a());
    let p1 = product(&merged, "P1");
    assert_eq!(
        child(child(p1, "page-attributes"), "page-title").text,
        "SEO P1"
    );
    assert_eq!(
        children_names(p1),
        [
            "display-name",
            "online-flag",
            "images",
            "brand",
            "page-attributes",
            "custom-attributes",
            "variations",
            "store-attributes"
        ]
    );
}

#[test]
fn empty_baseline_page_attributes_are_skipped() {
    let (merged, _report) = merge_master(&gen_master_a(), &stg_master_a());
    let a1 = product(&merged, "A1");
    assert!(child_opt(a1, "page-attributes").is_none());
}

#[test]
fn classification_category_is_copied_in_order() {
    let (merged, _report) = merge_master(&gen_master_a(), &stg_master_a());
    let v1 = product(&merged, "V1");
    let cc = child(v1, "classification-category");
    assert_eq!(attr_of(cc, "catalog-id"), Some("NI_catalog_storefront"));
    assert_eq!(cc.text, "samsung");
    assert_eq!(
        children_names(v1),
        [
            "display-name",
            "online-flag",
            "brand",
            "page-attributes",
            "custom-attributes",
            "options",
            "classification-category",
            "store-attributes"
        ]
    );
}

#[test]
fn baseline_only_products_are_reported_but_never_added() {
    let (merged, report) = merge_master(&gen_master_a(), &stg_master_a());
    assert!(find_product(&merged, "ONLYSTG").is_none());
    assert_eq!(report.solo_staging, ["ONLYSTG"]);
    assert_eq!(report.solo_generado, ["NEW1", "X1"]);
}

#[test]
fn report_lists_the_differences_between_generated_and_baseline() {
    let (_merged, report) = merge_master(&gen_master_a(), &stg_master_a());
    assert_eq!(report.diferencias_atributos["cen_color"], ["P1", "V1"]);
    assert!(report.online_flag_distinto.iter().any(|p| p == "P1"));
}

// ---------------------------------------------------------------------------
// MergeMasterStagingAttributesTest — reference `:286-333`
// ---------------------------------------------------------------------------

#[test]
fn an_absent_attribute_is_copied_with_its_value_children() {
    let (merged, _report) = merge_master(&gen_master_b(), &stg_master_b());
    let c1 = product(&merged, "C1");
    let attrs = attrs_of(c1);
    assert_eq!(attrs["pre_price"].text, "100.00");
    let values: Vec<&str> = attrs["planesOptions"]
        .children
        .iter()
        .filter(|c| c.name == "value")
        .map(|c| c.text.as_str())
        .collect();
    assert_eq!(values, ["plan-a", "plan-b"]);
}

#[test]
fn a_generated_attribute_wins_even_when_its_value_is_empty() {
    let (merged, _report) = merge_master(&gen_master_b(), &stg_master_b());
    let c1 = product(&merged, "C1");
    let attrs = attrs_of(c1);
    assert_eq!(attrs["cen_color"].text, "Negro");
    assert!(attrs["cen_vacio"].text.is_empty());
    let count = child(c1, "custom-attributes")
        .children
        .iter()
        .filter(|c| c.name == "custom-attribute")
        .count();
    assert_eq!(count, 4);
}

#[test]
fn blank_baseline_values_are_not_copied() {
    let (merged, _report) = merge_master(&gen_master_b(), &stg_master_b());
    let attrs = attrs_of(product(&merged, "C1"));
    assert!(!attrs.contains_key("cen_sin_valor"));
    let attrs = attrs_of(product(&merged, "C2"));
    assert!(!attrs.contains_key("cen_lista_vacia"));
}

#[test]
fn a_missing_container_is_created_in_schema_order() {
    let (merged, _report) = merge_master(&gen_master_b(), &stg_master_b());
    let c2 = product(&merged, "C2");
    assert_eq!(attrs_of(c2)["pre_price"].text, "200.00");
    assert_eq!(
        children_names(c2),
        [
            "online-flag",
            "brand",
            "custom-attributes",
            "options",
            "store-attributes"
        ]
    );
}

#[test]
fn products_present_on_only_one_side_stay_untouched() {
    let (merged, _report) = merge_master(&gen_master_b(), &stg_master_b());
    assert!(find_product(&merged, "ONLYSTG2").is_none());
    assert!(attrs_of(product(&merged, "NEW2")).is_empty());
}

#[test]
fn the_report_lists_attributes_taken_from_the_baseline_and_the_differences() {
    let (_merged, report) = merge_master(&gen_master_b(), &stg_master_b());
    assert_eq!(
        report.atributos_de_staging,
        BTreeMap::from([
            ("planesOptions".to_string(), vec!["C1".to_string()]),
            (
                "pre_price".to_string(),
                vec!["C1".to_string(), "C2".to_string()]
            ),
        ])
    );
    assert_eq!(
        report.diferencias_atributos,
        BTreeMap::from([
            ("cen_color".to_string(), vec!["C1".to_string()]),
            ("cen_vacio".to_string(), vec!["C1".to_string()]),
        ])
    );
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

/// Runs the decided master merge and returns tree, report, and journal log.
fn decided_master(
    generated: &XmlNode,
    baseline: &XmlNode,
    mut decide: impl FnMut(&ProposedChange) -> Decision,
) -> (XmlNode, MasterReport, Vec<LoggedChange>) {
    let mut journal = DecisionJournal::new(&mut decide);
    let (tree, report) = merge_master_decided(generated, baseline, &mut journal);
    (tree, report, journal.into_entries())
}

#[test]
fn all_approved_decisions_reproduce_the_current_master_output() {
    let (reference, reference_report) = merge_master(&gen_master_a(), &stg_master_a());
    let (decided, decided_report, entries) =
        decided_master(&gen_master_a(), &stg_master_a(), |_| Decision::Approved);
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
fn a_rejected_images_change_keeps_the_clean_images_and_the_report_omits_the_product() {
    let (merged, report, entries) = decided_master(&gen_master_a(), &stg_master_a(), |change| {
        if change.attribute == "images" {
            Decision::Rejected
        } else {
            Decision::Approved
        }
    });
    // The clean image survives and the report stops claiming staging's won.
    assert_eq!(image_path(&merged, "P1"), Some("gen.jpg"));
    assert!(report.imagenes_de_staging.is_empty());
    let images: Vec<&LoggedChange> = entries
        .iter()
        .filter(|entry| entry.change.attribute == "images")
        .collect();
    assert_eq!(images.len(), 1);
    assert_eq!(images[0].decision, Decision::Rejected);
    assert!(images[0].change.old.contains("gen.jpg"));
    assert!(images[0].change.proposed.contains("stg.jpg"));
    assert_eq!(images[0].change.kind, "updated");
    // The other changes still applied.
    assert_eq!(report.seo_de_staging, ["P1", "V1"]);
    assert_eq!(report.classification_de_staging, ["V1"]);
}

#[test]
fn a_rejected_copied_attribute_leaves_the_product_without_it() {
    let (merged, report, entries) = decided_master(&gen_master_b(), &stg_master_b(), |change| {
        if change.entity == EntityId::Product("C1".to_string())
            && change.attribute == "custom-attribute:pre_price"
        {
            Decision::Rejected
        } else {
            Decision::Approved
        }
    });
    let c1_attrs = attrs_of(product(&merged, "C1"));
    assert!(!c1_attrs.contains_key("pre_price"));
    assert!(c1_attrs.contains_key("planesOptions"));
    assert_eq!(attrs_of(product(&merged, "C2"))["pre_price"].text, "200.00");
    assert_eq!(
        report.atributos_de_staging.get("pre_price"),
        Some(&vec!["C2".to_string()])
    );
    let entry = entries
        .iter()
        .find(|entry| {
            entry.change.entity == EntityId::Product("C1".to_string())
                && entry.change.attribute == "custom-attribute:pre_price"
        })
        .expect("the copied attribute was asked");
    assert_eq!(entry.decision, Decision::Rejected);
    assert_eq!(entry.change.kind, "added");
    assert_eq!(entry.change.old, "");
    assert_eq!(entry.change.proposed, "100.00");
}

#[test]
fn an_identical_update_is_auto_approved_and_not_logged() {
    let clean = catalog(vec![el(
        "product",
        &[("product-id", "K1")],
        "",
        vec![
            el(
                "classification-category",
                &[("catalog-id", "NI_catalog_storefront")],
                "samsung",
                vec![],
            ),
            el("custom-attributes", &[], "", vec![]),
            el("store-attributes", &[], "", vec![]),
        ],
    )]);
    let baseline = catalog(vec![el(
        "product",
        &[("product-id", "K1")],
        "",
        vec![
            el(
                "classification-category",
                &[("catalog-id", "NI_catalog_storefront")],
                "samsung",
                vec![],
            ),
            el(
                "custom-attributes",
                &[],
                "",
                vec![el(
                    "custom-attribute",
                    &[("attribute-id", "pre_price")],
                    "100.00",
                    vec![],
                )],
            ),
        ],
    )]);
    let (merged, report, entries) = decided_master(&clean, &baseline, |_| Decision::Approved);
    // The replacement still happened, so approve-all bytes do not move...
    assert_eq!(report.classification_de_staging, ["K1"]);
    assert_eq!(
        child(product(&merged, "K1"), "classification-category").text,
        "samsung"
    );
    // ...but the identical value was never proposed as a change.
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].change.attribute, "custom-attribute:pre_price");
}

#[test]
fn the_report_only_differences_stay_report_only() {
    let (_approved_tree, approved_report) = merge_master(&gen_master_a(), &stg_master_a());
    let (_rejected_tree, rejected_report, entries) =
        decided_master(&gen_master_a(), &stg_master_a(), |_| Decision::Rejected);
    assert_eq!(
        approved_report.diferencias_atributos,
        rejected_report.diferencias_atributos
    );
    assert_eq!(
        approved_report.online_flag_distinto,
        rejected_report.online_flag_distinto
    );
    assert_eq!(approved_report.solo_staging, rejected_report.solo_staging);
    assert_eq!(approved_report.solo_generado, rejected_report.solo_generado);
    // None of those fields ever became a journal entry.
    assert!(
        entries
            .iter()
            .all(|entry| entry.change.attribute != "online-flag")
    );
}
