use catalog_application::WorkbookReader;
use catalog_application::engine::priced_products;
use catalog_application::{Artifacts, CleanBundle, GenerateCleanCatalog};
use catalog_domain::{Country, ProductRow};
use catalog_infrastructure::{CalamineReader, canonicalize};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;

const NI_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/source/source.xlsx"
);

fn run(artifacts: Artifacts) -> CleanBundle {
    GenerateCleanCatalog::run_with(
        &CalamineReader,
        catalog_countries::spec(Country::Ni),
        Path::new(NI_SOURCE),
        "run-1",
        artifacts,
        None,
    )
    .unwrap()
}

/// Every product row the master is built from: the equipment tab plus both
/// plan tabs, so price book coverage is computed independently of the builder.
fn sheet_product_rows() -> Vec<ProductRow> {
    let workbook = CalamineReader.read(Path::new(NI_SOURCE)).unwrap();
    let mut rows = catalog_application::engine::rows_normalized(&workbook.sheets[0]);
    rows.extend(catalog_application::engine::rows_normalized(
        &workbook.sheets[1],
    ));
    rows
}

fn canonical_hashes(files: &[(String, String)]) -> Vec<u64> {
    files
        .iter()
        .map(|(_, body)| {
            let canonical = canonicalize(&body.replace("\r\n", "\n")).unwrap();
            let mut hasher = DefaultHasher::new();
            format!("{canonical:?}").hash(&mut hasher);
            hasher.finish()
        })
        .collect()
}

fn product_ids_in(xml: &str) -> Vec<String> {
    let mut ids = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("product-id=\"") {
        let value_start = start + "product-id=\"".len();
        let Some(end) = rest[value_start..].find('"') else {
            break;
        };
        ids.push(rest[value_start..value_start + end].to_string());
        rest = &rest[value_start + end + 1..];
    }
    ids
}

#[test]
fn disabled_artifacts_keep_the_stage_3a_bundle_untouched() {
    let bundle = run(Artifacts::Disabled);
    assert_eq!(bundle.artifacts.len(), 0);
    assert_eq!(bundle.files.len(), 2);
    assert!(bundle.manifest.artifacts.is_empty());
    assert!(bundle.manifest.notes.is_empty());
    let codes = bundle.findings.codes();
    assert!(!codes.contains(&"PRICE_NOT_COVERED"), "{codes:?}");
    assert!(!codes.contains(&"INVENTORY_ALLOCATION_ABSENT"), "{codes:?}");
}

#[test]
fn enabled_artifacts_add_exactly_three_files_without_touching_the_catalog_pair() {
    let bundle = run(Artifacts::Enabled);
    let mut names: Vec<&str> = bundle.files.iter().map(|(name, _)| name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, vec!["NI-cargaX-master.xml", "NI-cargaX-sales.xml"]);
    assert_eq!(
        bundle
            .artifacts
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        vec![
            "NI-cargaX-pricebook-list.xml",
            "NI-cargaX-pricebook-sale.xml",
            "NI-cargaX-inventory.xml",
        ]
    );
    assert_eq!(bundle.manifest.artifacts.len(), 3);
    assert_eq!(
        bundle.manifest.notes,
        vec!["inventory-allocation=absent-when-sheet-empty".to_string()]
    );
}

#[test]
fn the_stock_policy_reaches_the_findings() {
    let codes = run(Artifacts::Enabled).findings.codes();
    assert!(codes.contains(&"INVENTORY_ALLOCATION_ABSENT"), "{codes:?}");
    assert!(codes.contains(&"PRICE_NOT_COVERED"), "{codes:?}");
}

#[test]
fn every_priced_sheet_product_appears_in_the_list_book() {
    let bundle = run(Artifacts::Enabled);
    let list = &bundle
        .artifacts
        .iter()
        .find(|(name, _)| name.contains("pricebook-list"))
        .expect("list price book")
        .1;
    let expected = priced_products(&sheet_product_rows()).len();
    assert!(expected > 0, "the fixture must produce priced products");
    assert_eq!(list.matches("<price-table ").count(), expected);
}

#[test]
fn artifacts_are_byte_stable_across_runs() {
    assert_eq!(
        canonical_hashes(&run(Artifacts::Enabled).artifacts),
        canonical_hashes(&run(Artifacts::Enabled).artifacts)
    );
}

#[test]
fn the_inventory_and_price_books_agree_on_which_products_exist() {
    let bundle = run(Artifacts::Enabled);
    let inventory = &bundle
        .artifacts
        .iter()
        .find(|(name, _)| name.contains("inventory"))
        .expect("inventory artifact")
        .1;
    let list = &bundle
        .artifacts
        .iter()
        .find(|(name, _)| name.contains("pricebook-list"))
        .expect("list price book")
        .1;

    let mut inventory_ids = product_ids_in(inventory);
    let mut price_ids = product_ids_in(list);
    inventory_ids.sort();
    price_ids.sort();
    assert_eq!(inventory_ids, price_ids);
}

#[test]
fn no_staging_text_reaches_any_artifact() {
    for (name, content) in run(Artifacts::Enabled).artifacts {
        assert!(
            !content.to_lowercase().contains("staging"),
            "{name} leaked staging content"
        );
    }
}

#[test]
fn findings_stay_inside_the_allowed_clean_set() {
    let allowed = [
        "ROW_DUPLICATE_ITEM",
        "CATEGORY_ROW_INVALID",
        "CATEGORY_PATH_UNMATCHED",
        "OPTION_PRICE_MISSING",
        "IMAGE_UNVERIFIED",
        "INVENTORY_ALLOCATION_ABSENT",
        "PRICE_NOT_COVERED",
    ];
    let codes = run(Artifacts::Enabled).findings.codes();
    assert!(
        codes.iter().all(|code| allowed.contains(code)),
        "unexpected codes: {codes:?}"
    );
}

#[test]
fn the_manifest_still_records_only_the_two_catalog_outputs() {
    let bundle = run(Artifacts::Enabled);
    assert_eq!(
        bundle.manifest.outputs,
        vec![
            "NI-cargaX-master.xml".to_string(),
            "NI-cargaX-sales.xml".to_string()
        ]
    );
}

#[test]
fn generated_price_books_carry_only_sheet_products() {
    let bundle = run(Artifacts::Enabled);
    let sheet_ids: Vec<String> = sheet_product_rows()
        .iter()
        .map(|row| row.get("ITEM_CODE").to_string())
        .collect();
    assert!(!sheet_ids.is_empty());

    for (name, content) in &bundle.artifacts {
        if !name.contains("pricebook") {
            continue;
        }
        for id in product_ids_in(content) {
            assert!(
                sheet_ids.contains(&id),
                "{name} contains non-Sheet product {id}"
            );
        }
    }
}

#[test]
fn the_priced_sku_count_is_pinned_for_this_fixture() {
    // Cross-checked against an independent application of the HN rule over
    // fixtures/ni/source/formatted-values.json: 100 product rows (92 equipment
    // + 8 plans), 32 priced, and all 32 without ATTR_LIMITE_INVENTARIO.
    // A change here means the price rule or the fixture moved.
    let rows = sheet_product_rows();
    assert_eq!(rows.len(), 100);
    let priced = priced_products(&rows);
    assert_eq!(priced.len(), 32);
    let bundle = run(Artifacts::Enabled);
    let inventory = &bundle
        .artifacts
        .iter()
        .find(|(name, _)| name.contains("inventory"))
        .expect("inventory artifact")
        .1;
    assert_eq!(inventory.matches("<record ").count(), 32);
}
