use catalog_application::{
    GenerateCountryTemplate, TemplateWriter, WorkbookReader, inspect_structure,
};
use catalog_domain::{Country, TemplateSpec, Workbook};
use catalog_infrastructure::{CalamineReader, XlsxTemplateWriter};
use std::path::{Path, PathBuf};

const HN_EXPECTED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/templates/hn.json"
);
const NI_EXPECTED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/templates/ni.json"
);

fn temp_workbook(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "catalog-studio-template-{}-{label}.xlsx",
        std::process::id()
    ))
}

/// Renders `sheet name -> rows -> cell strings`, the exact shape the
/// committed expectation files hold.
fn matrix_json(workbook: &Workbook) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    for sheet in &workbook.sheets {
        let rows: Vec<serde_json::Value> = sheet
            .rows
            .iter()
            .map(|row| {
                serde_json::Value::Array(
                    row.iter()
                        .map(|cell| serde_json::Value::String(cell.as_str().to_string()))
                        .collect(),
                )
            })
            .collect();
        map.insert(sheet.name.clone(), serde_json::Value::Array(rows));
    }
    serde_json::Value::Object(map)
}

fn read(path: &Path) -> Workbook {
    CalamineReader.read(path).unwrap()
}

#[test]
fn generated_ni_template_passes_structure_inspection() {
    let path = temp_workbook("ni");
    GenerateCountryTemplate::run(Country::Ni, &path, &XlsxTemplateWriter).unwrap();

    let workbook = read(&path);
    let report = inspect_structure(&workbook, catalog_countries::spec(Country::Ni));
    assert!(
        !report.has_errors(),
        "template findings: {:?}",
        report.codes()
    );
    assert_eq!(
        workbook.sheet("CATEGORY_SALES").unwrap().data_rows().len(),
        2
    );
    assert_eq!(
        workbook
            .sheet("price_master_claroni")
            .unwrap()
            .header()
            .len(),
        5
    );

    let _ = std::fs::remove_file(&path);
}

#[test]
fn generated_template_matrix_matches_the_committed_expectation() {
    let path = temp_workbook("hn");
    GenerateCountryTemplate::run(Country::Hn, &path, &XlsxTemplateWriter).unwrap();

    let workbook = read(&path);
    let expected: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(HN_EXPECTED).unwrap()).unwrap();
    assert_eq!(
        matrix_json(&workbook),
        expected,
        "template matrix drifted from hn.json"
    );

    let _ = std::fs::remove_file(&path);
}

#[test]
fn gt_template_is_deferred_not_fabricated() {
    assert!(catalog_countries::template_spec(Country::Gt).is_none());
    let path = temp_workbook("gt");
    let err = GenerateCountryTemplate::run(Country::Gt, &path, &XlsxTemplateWriter).unwrap_err();
    assert_eq!(err.code(), "COUNTRY_BLOCKED");
    assert!(!path.exists(), "a blocked country must not create a file");
}

/// Regenerates the committed expectation files. Run explicitly with
/// `cargo test -p catalog-infrastructure --test template_roundtrip_tests -- --ignored`
/// and review the diff before committing; it is not part of the normal suite.
#[test]
#[ignore]
fn write_expected_template_fixtures() {
    for (country, target) in [(Country::Ni, NI_EXPECTED), (Country::Hn, HN_EXPECTED)] {
        let spec: TemplateSpec = catalog_countries::template_spec(country).unwrap();
        let path = temp_workbook("fixture");
        XlsxTemplateWriter.write(&spec, &path).unwrap();
        let workbook = read(&path);
        let json = serde_json::to_string_pretty(&matrix_json(&workbook)).unwrap();
        std::fs::create_dir_all(Path::new(target).parent().unwrap()).unwrap();
        std::fs::write(target, format!("{json}\n")).unwrap();
        let _ = std::fs::remove_file(&path);
    }
}

/// Leaves a template workbook on disk so it can be opened in Excel or
/// LibreOffice for the manual exit-gate check. Run explicitly with
/// `-- --ignored -n export_ni_template_for_manual_open`.
#[test]
#[ignore]
fn export_ni_template_for_manual_open() {
    let target = std::env::temp_dir().join("catalog-studio-ni-template.xlsx");
    let spec: TemplateSpec = catalog_countries::template_spec(Country::Ni).unwrap();
    XlsxTemplateWriter.write(&spec, &target).unwrap();
    println!("wrote {}", target.display());
}
