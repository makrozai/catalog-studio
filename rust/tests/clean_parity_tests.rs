use catalog_application::{
    GenerateCleanCatalog, WorkbookReader, ni::build_master, ni::build_sales,
};
use catalog_domain::{ArtifactManifest, Country, ValidationReport, XmlDocument};
use catalog_infrastructure::{CalamineReader, canonicalize, to_xml_string};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;

const NI_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/source/source.xlsx"
);

/// Every finding code the clean path is allowed to produce. A code outside
/// this set fails the test, so a new warning can never ship unnoticed.
const ALLOWED_CLEAN_CODES: &[&str] = &[
    "ROW_DUPLICATE_ITEM",
    "CATEGORY_ROW_INVALID",
    "CATEGORY_PATH_UNMATCHED",
    "OPTION_PRICE_MISSING",
    "IMAGE_UNVERIFIED",
];

fn generate_clean() -> TestBundle {
    let workbook = CalamineReader.read(Path::new(NI_SOURCE)).unwrap();
    let spec = catalog_countries::spec(Country::Ni);
    let (master, master_findings) = build_master(&workbook, spec).unwrap();
    let (sales, sales_findings) = build_sales(&workbook, spec).unwrap();
    let mut findings = master_findings;
    findings.findings.extend(sales_findings.findings);
    TestBundle {
        files: vec![
            (
                "NI-cargaX-master.xml".to_string(),
                to_xml_string(&XmlDocument {
                    declaration: true,
                    root: master,
                }),
            ),
            (
                "NI-cargaX-sales.xml".to_string(),
                to_xml_string(&XmlDocument {
                    declaration: true,
                    root: sales,
                }),
            ),
        ],
        findings,
    }
}

struct TestBundle {
    files: Vec<(String, String)>,
    findings: ValidationReport,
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

#[test]
fn clean_bundle_contains_exactly_the_two_required_files() {
    let bundle = generate_clean();
    let mut names: Vec<&str> = bundle.files.iter().map(|(name, _)| name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, vec!["NI-cargaX-master.xml", "NI-cargaX-sales.xml"]);
}

#[test]
fn two_runs_produce_identical_canonical_output() {
    assert_eq!(
        canonical_hashes(&generate_clean().files),
        canonical_hashes(&generate_clean().files)
    );
}

#[test]
fn no_staging_attribute_reaches_the_clean_output() {
    for (name, content) in &generate_clean().files {
        assert!(
            !content.to_lowercase().contains("staging"),
            "{name} leaked staging content"
        );
    }
}

#[test]
fn findings_are_drawn_only_from_the_allowed_clean_set() {
    let codes = generate_clean().findings.codes();
    assert!(
        codes.iter().all(|code| ALLOWED_CLEAN_CODES.contains(code)),
        "unexpected finding codes: {codes:?}"
    );
}

#[test]
fn manifest_records_both_outputs_and_the_input_path() {
    let bundle = GenerateCleanCatalog::run(
        &CalamineReader,
        catalog_countries::spec(Country::Ni),
        Path::new(NI_SOURCE),
        "run-1",
    )
    .unwrap();
    assert_eq!(bundle.manifest.flow, "clean");
    assert_eq!(bundle.manifest.country, Country::Ni);
    assert_eq!(bundle.manifest.run_id, "run-1");
    assert_eq!(
        bundle.manifest.outputs,
        vec![
            "NI-cargaX-master.xml".to_string(),
            "NI-cargaX-sales.xml".to_string()
        ]
    );
    assert!(bundle.manifest.inputs[0].ends_with("source.xlsx"));
    assert!(!bundle.manifest.created_at.is_empty());
    assert_eq!(bundle.files.len(), 2);
}

#[test]
fn unsupported_country_is_reported_not_fabricated() {
    let err = GenerateCleanCatalog::run(
        &CalamineReader,
        catalog_countries::spec(Country::Gt),
        Path::new("x.xlsx"),
        "run-1",
    )
    .unwrap_err();
    assert_eq!(err.code(), "UNSUPPORTED_COUNTRY");
}

#[test]
fn the_manifest_serializes_for_the_artifact_record() {
    let manifest = ArtifactManifest {
        run_id: "run-1".into(),
        country: Country::Ni,
        flow: "clean".into(),
        inputs: vec!["source.xlsx".into()],
        outputs: vec!["NI-cargaX-master.xml".into()],
        created_at: "2026-12-02T00:00:00Z".into(),
    };
    let json = serde_json::to_string(&manifest).unwrap();
    assert!(json.contains("\"flow\":\"clean\""));
}
