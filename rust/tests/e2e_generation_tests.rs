//! End-to-end acceptance: generate the bundles with the application's real
//! entry points, write the XMLs to disk through the same writers the app
//! uses for the configured output folder (`write_bundle`, the writer behind
//! `infrastructure::output_path::write_run`, and `emit_merge_bundle` for the
//! merge flow's apply), and compare the written files against the approved
//! previous generations.
//!
//! Acceptance order: the clean catalogs first; the merge outputs after.

use catalog_application::engine::ImageExistence;
use catalog_application::merge_review::{Decision, MergeReview};
use catalog_application::{
    Artifacts, GenerateCleanCatalog, MergeInputs, merge_approve_all, merge_manual, merge_preview,
};
use catalog_domain::Country;
use catalog_infrastructure::{
    CalamineReader, XmlFileReader, canonicalize, compare, emit_merge_bundle, read_image_cache,
    write_bundle,
};
use std::path::{Path, PathBuf};

const NI_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/source/source.xlsx"
);
const HN_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/source/source.xlsx"
);
const NI_CURRENT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/ni/current-generated"
);
const HN_CURRENT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/current-generated"
);
const NI_MERGE_BASE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/ni/merge-baseline");
const HN_MERGE_BASE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/hn/merge-baseline");
const HN_CACHE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fixtures/hn/HN-imagenes-cache.json"
);
/// The approved merges were captured with this fecha; the output names
/// embed it (`NI-2026-12-01-*.xml`, `HN-2026-12-01-*.xml`).
const FECHA: &str = "2026-12-01";

/// Fresh output root per phase under the approved scratch area; left in
/// place afterwards so the generated files can be inspected.
fn out_root(label: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join("opencode")
        .join("e2e-output")
        .join(label);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Reads repository text the way the repository stores it (CRLF checkout
/// -> LF), the established parity convention.
fn as_repository_text(xml: &str) -> String {
    xml.replace("\r\n", "\n")
}

fn assert_canonical(written: &Path, baseline: &str) {
    let generated = as_repository_text(&std::fs::read_to_string(written).unwrap());
    let approved = as_repository_text(&std::fs::read_to_string(baseline).unwrap());
    let report = compare(
        &canonicalize(&generated).unwrap(),
        &canonicalize(&approved).unwrap(),
    );
    let shown: Vec<String> = report
        .differences
        .iter()
        .take(8)
        .map(|d| format!("{d:?}"))
        .collect();
    assert!(
        report.equal,
        "{}: {} differences; first {}: {}",
        written.display(),
        report.differences.len(),
        shown.len().min(report.differences.len()),
        shown.join("\n")
    );
}

/// Writes a clean bundle exactly like a Generate run into the configured
/// output folder: files + artifacts + manifest through `write_bundle`.
fn export_clean(
    country: Country,
    source: &str,
    existence: Option<&ImageExistence>,
    label: &str,
) -> PathBuf {
    let bundle = GenerateCleanCatalog::run_with(
        &CalamineReader,
        catalog_countries::spec(country),
        Path::new(source),
        &format!("e2e-{label}"),
        Artifacts::Enabled,
        existence,
    )
    .unwrap();
    let dir = out_root(label);
    let mut files = bundle.files.clone();
    files.extend(bundle.artifacts.clone());
    files.push((
        "manifest.json".to_string(),
        catalog_studio::manifest_json(&bundle.manifest),
    ));
    write_bundle(&dir, &files).unwrap();
    dir
}

// ---------------------------------------------------------------------------
// Phase 1: clean catalogs (generate, write, compare).
// ---------------------------------------------------------------------------

#[test]
fn e2e_ni_clean_generation_matches_the_previous_generation() {
    let dir = export_clean(Country::Ni, NI_SOURCE, None, "ni-clean");
    // NI: two catalog files plus the three artifacts, no phone matrix.
    let xmls: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|entry| {
            let name = entry.unwrap().file_name().to_string_lossy().to_string();
            name.ends_with(".xml").then_some(name)
        })
        .collect();
    assert_eq!(xmls.len(), 5, "NI clean emits five XML files: {xmls:?}");
    assert!(
        !xmls.iter().any(|name| name.contains("phonepricingmatrix")),
        "NI never emits the phone pricing matrix"
    );

    // The approved previous generation captured master and sales on disk
    // (`fixtures/ni/current-generated/`): compare those canonically...
    for name in ["NI-cargaX-master.xml", "NI-cargaX-sales.xml"] {
        assert!(dir.join(name).exists(), "{name} written");
        assert_canonical(&dir.join(name), &format!("{NI_CURRENT}/{name}"));
    }

    // ...the three artifacts have no on-disk previous-generation baseline
    // (their approved behavior is pinned inline in ni_artifact_tests, and
    // fixtures/ni/current-bm holds Business Manager state, not generator
    // output): prove they are written and structurally sound instead.
    for (name, root_name) in [
        ("NI-cargaX-pricebook-list.xml", "pricebooks"),
        ("NI-cargaX-pricebook-sale.xml", "pricebooks"),
        ("NI-cargaX-inventory.xml", "inventory"),
    ] {
        let text = std::fs::read_to_string(dir.join(name)).unwrap();
        let root = catalog_infrastructure::parse_xml(&as_repository_text(&text)).unwrap();
        assert_eq!(root.name, root_name, "{name} root element");
        assert!(!root.children.is_empty(), "{name} carries content");
    }
    assert!(dir.join("manifest.json").exists());
}

#[test]
fn e2e_hn_clean_generation_matches_the_previous_generation() {
    // The approved HN master baseline carries the verified image groups, so
    // the run supplies the promotion cache - the same optional input the
    // Generate view's cache field feeds (production's offline default is
    // the NI convention, which intentionally does not match this baseline).
    let existence_src = read_image_cache(Path::new(HN_CACHE)).unwrap();
    let existence = ImageExistence::from_cache(existence_src);
    let dir = export_clean(Country::Hn, HN_SOURCE, Some(&existence), "hn-clean");
    let xmls: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|entry| {
            let name = entry.unwrap().file_name().to_string_lossy().to_string();
            name.ends_with(".xml").then_some(name)
        })
        .collect();
    assert_eq!(xmls.len(), 6, "HN clean emits six XML files: {xmls:?}");
    assert!(
        xmls.iter().any(|name| name.contains("phonepricingmatrix")),
        "HN includes the phone pricing matrix"
    );
    for name in &xmls {
        assert_canonical(&dir.join(name), &format!("{HN_CURRENT}/{name}"));
    }
    assert!(dir.join("manifest.json").exists());
}

// ---------------------------------------------------------------------------
// Phase 2: merges (generate, write through emit_merge_bundle, compare).
// ---------------------------------------------------------------------------

fn compare_run_dir(run_dir: &Path, expected: &[(&str, &str)]) {
    for (name, baseline) in expected {
        let written = run_dir.join(name);
        assert!(written.exists(), "{} written", written.display());
        if name.ends_with(".json") {
            let got: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&written).unwrap()).unwrap();
            let want: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(baseline).unwrap()).unwrap();
            assert_eq!(got, want, "{name} must match {baseline}");
        } else {
            assert_canonical(&written, baseline);
        }
    }
    assert!(
        run_dir.join("manifest.json").exists(),
        "run manifest written"
    );
}

#[test]
fn e2e_ni_merge_generation_matches_the_previous_generation() {
    let root = out_root("ni-merge");
    let inputs = MergeInputs {
        generated_master: PathBuf::from(format!("{NI_CURRENT}/NI-cargaX-master.xml")),
        generated_sales: PathBuf::from(format!("{NI_CURRENT}/NI-cargaX-sales.xml")),
        baseline_master: PathBuf::from(format!("{NI_MERGE_BASE}/backup_25-11-26_master_NI.xml")),
        baseline_sales: PathBuf::from(format!("{NI_MERGE_BASE}/backup_25-11-26_storefront_NI.xml")),
        artifacts: None,
    };
    let bundle = merge_approve_all(&XmlFileReader, &inputs, FECHA, "e2e-ni-merge").unwrap();
    let run_dir = emit_merge_bundle(&bundle, &root, "e2e-ni-merge").unwrap();
    compare_run_dir(
        &run_dir,
        &[
            (
                "NI-2026-12-01-master.xml",
                &format!("{NI_CURRENT}/NI-2026-12-01-master.xml"),
            ),
            (
                "NI-2026-12-01-sales.xml",
                &format!("{NI_CURRENT}/NI-2026-12-01-sales.xml"),
            ),
            (
                "merge-decision.json",
                &format!("{NI_MERGE_BASE}/reporte-staging.json"),
            ),
        ],
    );
}

#[test]
fn e2e_hn_merge_generation_matches_the_previous_generation() {
    let root = out_root("hn-merge-approve-all");
    let inputs = MergeInputs {
        generated_master: PathBuf::from(format!("{HN_CURRENT}/HN-cargaX-master.xml")),
        generated_sales: PathBuf::from(format!("{HN_CURRENT}/HN-cargaX-sales.xml")),
        baseline_master: PathBuf::from(format!("{HN_MERGE_BASE}/back_master_HN.xml")),
        baseline_sales: PathBuf::from(format!("{HN_MERGE_BASE}/backup_storefront_HN.xml")),
        artifacts: None,
    };
    let bundle = merge_approve_all(&XmlFileReader, &inputs, FECHA, "e2e-hn-merge").unwrap();
    let run_dir = emit_merge_bundle(&bundle, &root, "e2e-hn-merge").unwrap();
    compare_run_dir(
        &run_dir,
        &[
            (
                "HN-2026-12-01-master.xml",
                &format!("{HN_MERGE_BASE}/HN-2026-12-01-master.xml"),
            ),
            (
                "HN-2026-12-01-sales.xml",
                &format!("{HN_MERGE_BASE}/HN-2026-12-01-sales.xml"),
            ),
            (
                "merge-decision.json",
                &format!("{HN_MERGE_BASE}/reporte-staging.json"),
            ),
        ],
    );
}

#[test]
fn e2e_hn_merge_manual_variant_matches_the_previous_generation() {
    let root = out_root("hn-merge-manual");
    let inputs = MergeInputs {
        generated_master: PathBuf::from(format!("{HN_CURRENT}/HN-cargaX-master.xml")),
        generated_sales: PathBuf::from(format!("{HN_CURRENT}/HN-cargaX-sales.xml")),
        baseline_master: PathBuf::from(format!("{HN_MERGE_BASE}/back_master_HN.xml")),
        baseline_sales: PathBuf::from(format!("{HN_MERGE_BASE}/backup_storefront_HN.xml")),
        artifacts: None,
    };
    // The scripted manual decision the approved variant records: approve
    // everything, reject the staging images change for product I.2965.601
    // (`fixtures/hn/merge-baseline/manifest.json`, reference.manual_variant).
    let changes = merge_preview(&XmlFileReader, &inputs).unwrap();
    let mut review = MergeReview::new(changes);
    review.set_global(Decision::Approved);
    review.set_attribute("product:I.2965.601", "images", Decision::Rejected);
    let bundle = merge_manual(&XmlFileReader, &inputs, FECHA, "e2e-hn-manual", &review).unwrap();
    let run_dir = emit_merge_bundle(&bundle, &root, "e2e-hn-manual").unwrap();
    compare_run_dir(
        &run_dir,
        &[
            (
                "HN-2026-12-01-master.xml",
                &format!("{HN_MERGE_BASE}/manual/HN-2026-12-01-master.xml"),
            ),
            (
                "HN-2026-12-01-sales.xml",
                &format!("{HN_MERGE_BASE}/manual/HN-2026-12-01-sales.xml"),
            ),
            (
                "merge-decision.json",
                &format!("{HN_MERGE_BASE}/manual/reporte-staging.json"),
            ),
        ],
    );
}
