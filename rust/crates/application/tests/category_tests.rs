use catalog_application::engine::{build_hierarchy, categories_of_product, chain_of};
use catalog_domain::ProductRow;
use std::collections::{BTreeSet, HashMap};

fn product_row(pairs: &[(&str, &str)]) -> ProductRow {
    let headers: Vec<String> = pairs.iter().map(|(key, _)| (*key).to_string()).collect();
    let cells: Vec<String> = pairs
        .iter()
        .map(|(_, value)| (*value).to_string())
        .collect();
    ProductRow::from_cells(&headers, &cells)
}

fn hierarchy_of() -> HashMap<String, String> {
    let mut hierarchy = HashMap::new();
    hierarchy.insert("audifonos".to_string(), "accesorio-movil".to_string());
    hierarchy.insert(
        "accesorio-movil".to_string(),
        "equipos-y-accesorios".to_string(),
    );
    hierarchy.insert("equipos-y-accesorios".to_string(), "root".to_string());
    hierarchy
}

#[test]
fn a_matching_path_expands_to_its_full_ancestor_chain() {
    let mut out_of_tree = BTreeSet::new();
    let categories = categories_of_product(
        "equipos-y-accesorios/accesorio-movil/audifonos",
        &hierarchy_of(),
        &mut out_of_tree,
    );
    assert_eq!(
        categories,
        vec![
            "equipos-y-accesorios".to_string(),
            "accesorio-movil".to_string(),
            "audifonos".to_string(),
        ]
    );
    assert!(out_of_tree.is_empty());
}

#[test]
fn a_newline_separates_two_independent_paths() {
    let mut out_of_tree = BTreeSet::new();
    let categories = categories_of_product(
        "equipos-y-accesorios/accesorio-movil/audifonos\nequipos-y-accesorios",
        &hierarchy_of(),
        &mut out_of_tree,
    );
    assert_eq!(
        categories,
        vec![
            "equipos-y-accesorios".to_string(),
            "accesorio-movil".to_string(),
            "audifonos".to_string(),
        ]
    );
    assert!(out_of_tree.is_empty());
}

#[test]
fn an_unknown_leaf_is_skipped_and_reported() {
    let mut out_of_tree = BTreeSet::new();
    let categories = categories_of_product(
        "equipos-y-accesorios/bateria",
        &hierarchy_of(),
        &mut out_of_tree,
    );
    assert!(categories.is_empty());
    assert!(out_of_tree.contains("equipos-y-accesorios/bateria"));
}

#[test]
fn a_leaf_hung_from_the_wrong_parent_is_skipped() {
    let mut out_of_tree = BTreeSet::new();
    // `audifonos` exists, but not under this parent: the reconstructed chain
    // differs from the declared path.
    let categories =
        categories_of_product("otra-rama/audifonos", &hierarchy_of(), &mut out_of_tree);
    assert!(categories.is_empty());
    assert!(out_of_tree.contains("otra-rama/audifonos"));
}

#[test]
fn an_empty_category_code_assigns_nothing() {
    let mut out_of_tree = BTreeSet::new();
    assert!(categories_of_product("", &hierarchy_of(), &mut out_of_tree).is_empty());
    assert!(categories_of_product("  ", &hierarchy_of(), &mut out_of_tree).is_empty());
    assert!(out_of_tree.is_empty());
}

#[test]
fn the_chain_stops_before_root() {
    let chain = chain_of("equipos-y-accesorios", &hierarchy_of());
    assert_eq!(chain, vec!["equipos-y-accesorios".to_string()]);
    assert_eq!(
        chain_of("audifonos", &hierarchy_of()),
        vec![
            "equipos-y-accesorios".to_string(),
            "accesorio-movil".to_string(),
            "audifonos".to_string(),
        ]
    );
}

#[test]
fn rows_whose_code_does_not_match_their_path_are_discarded() {
    let categories = vec![
        product_row(&[
            ("NAME", "telefonos"),
            ("CATEGORY_CODE", "telefonos"),
            ("PARENT_CODE", ""),
            ("DESCRIPTION", "Telefonos y accesorios"),
        ]),
        product_row(&[
            ("NAME", "apple"),
            ("CATEGORY_CODE", "prepago/celulares/otra-cosa"),
            ("PARENT_CODE", "celulares"),
        ]),
        product_row(&[
            ("NAME", "pospago"),
            ("CATEGORY_CODE", "postpago"),
            ("PARENT_CODE", "root"),
        ]),
    ];

    let mut hierarchy = HashMap::new();
    let mut descriptions = HashMap::new();
    let mut discarded = Vec::new();
    let deduced = build_hierarchy(
        &categories,
        &mut hierarchy,
        &mut descriptions,
        &mut discarded,
    );

    assert_eq!(hierarchy.get("telefonos"), Some(&"root".to_string()));
    assert_eq!(
        descriptions.get("telefonos"),
        Some(&"Telefonos y accesorios".to_string())
    );
    // The last row declares PARENT_CODE "root" but its code has no parent
    // segment, so it fails the local check.
    assert_eq!(discarded.len(), 2, "discarded: {discarded:?}");
    assert!(!hierarchy.contains_key("apple"));
    // `celulares` appears only as a PARENT_CODE, so it is deduced.
    assert!(deduced.contains("celulares"));
}
