//! Atomic emission of the merged bundle: the run directory appears complete
//! or not at all, and the manifest keeps BM imports (`outputs`) apart from
//! auxiliary files (`reports`).

use catalog_application::{DECISION_REPORT_FILE, MergeBundle};
use catalog_domain::{ArtifactManifest, Country, MasterReport, MergeReport, SalesReport};
use catalog_infrastructure::ReplaceStash;
use catalog_infrastructure::merge_emit::emit_merge_bundle;
use std::path::{Path, PathBuf};

const MASTER_NAME: &str = "NI-2026-12-01-master.xml";
const SALES_NAME: &str = "NI-2026-12-01-sales.xml";

fn minimal_bundle(run_id: &str) -> MergeBundle {
    MergeBundle {
        files: vec![
            (MASTER_NAME.to_string(), "<catalog/>".to_string()),
            (SALES_NAME.to_string(), "<catalog/>".to_string()),
        ],
        artifacts: Vec::new(),
        report: MergeReport {
            master: MasterReport::default(),
            sales: SalesReport::default(),
            artifacts: None,
            decisions: None,
        },
        manifest: ArtifactManifest {
            run_id: run_id.to_string(),
            country: Country::Ni,
            flow: "merge".to_string(),
            inputs: vec!["gen-master.xml".to_string()],
            outputs: vec![MASTER_NAME.to_string(), SALES_NAME.to_string()],
            artifacts: Vec::new(),
            reports: vec![DECISION_REPORT_FILE.to_string()],
            notes: Vec::new(),
            created_at: "2026-12-01T00:00:00Z".to_string(),
        },
    }
}

/// A fresh scratch root outside the worktree, unique per test label.
fn temp_root(label: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("merge-emit-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn cleanup(root: &Path) {
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn emitting_writes_two_xml_files_one_report_and_the_manifest() {
    let root = temp_root("basic");
    let bundle = minimal_bundle("run-1");

    let target = emit_merge_bundle(&bundle, &root, "run-1").unwrap();

    assert_eq!(target, root.join("run-1"));
    let dir = root.join("run-1");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            MASTER_NAME,
            SALES_NAME,
            "manifest.json",
            DECISION_REPORT_FILE
        ]
    );
    // The staging directory was renamed away, not left behind.
    assert!(!root.join(".run-1.tmp").exists());
    cleanup(&root);
}

#[test]
fn a_failure_before_commit_leaves_no_final_directory() {
    let root = temp_root("bad-id");
    let bundle = minimal_bundle("bad id");

    let err = emit_merge_bundle(&bundle, &root, "bad id").unwrap_err();

    assert_eq!(err.code(), "INVALID_RUN_ID");
    assert!(!root.join("bad id").exists());
    assert!(!root.join(".bad id.tmp").exists());
    cleanup(&root);
}

#[test]
fn the_manifest_separates_outputs_from_reports() {
    let root = temp_root("manifest");
    emit_merge_bundle(&minimal_bundle("run-1"), &root, "run-1").unwrap();

    let text = std::fs::read_to_string(root.join("run-1").join("manifest.json")).unwrap();
    let manifest: ArtifactManifest = serde_json::from_str(&text).unwrap();
    assert_eq!(manifest.outputs, [MASTER_NAME, SALES_NAME]);
    assert_eq!(manifest.reports, [DECISION_REPORT_FILE]);
    assert!(manifest.artifacts.is_empty());
    cleanup(&root);
}

#[test]
fn emitted_bytes_match_the_bundle_exactly() {
    let root = temp_root("bytes");
    let bundle = minimal_bundle("run-1");
    emit_merge_bundle(&bundle, &root, "run-1").unwrap();

    for (name, content) in &bundle.files {
        let written = std::fs::read(root.join("run-1").join(name)).unwrap();
        assert_eq!(written, content.as_bytes(), "bytes differ for {name}");
    }

    // The report is pretty JSON plus a trailing newline; re-parsing yields
    // exactly the bundle's report.
    let report = std::fs::read_to_string(root.join("run-1").join(DECISION_REPORT_FILE)).unwrap();
    assert!(report.ends_with('\n'), "report must end with a newline");
    assert!(report.contains("\n  "), "report must be pretty-printed");
    let parsed: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(parsed, serde_json::to_value(&bundle.report).unwrap());
    cleanup(&root);
}

#[test]
fn merge_replace_overwrites_the_previous_run_and_leaves_no_stash() {
    // The apply callback's Replace composition (D1/D2): park the existing
    // `<fecha>\<país>\merge`, let the emitter commit into the freed slot,
    // then delete the parked folder.
    let root = temp_root("replace-ok");
    let target = root.join("merge");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(target.join(MASTER_NAME), "<viejo/>").unwrap();

    let stash = ReplaceStash::take(&target)
        .unwrap()
        .expect("an existing merge folder must be parked");
    let written = emit_merge_bundle(&minimal_bundle("merge"), &root, "merge").unwrap();
    stash.discard().unwrap();

    assert_eq!(written, target);
    assert_eq!(
        std::fs::read(target.join(MASTER_NAME)).unwrap(),
        b"<catalog/>".to_vec()
    );
    assert!(target.join(SALES_NAME).exists());
    let names: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        !names.iter().any(|name| name.contains(".stash")),
        "stash left behind: {names:?}"
    );
    cleanup(&root);
}

#[test]
fn merge_replace_restores_the_previous_run_when_the_emit_fails() {
    // The failure half of the same composition (D1): the emitter dies
    // before its commit (a stray file blocks the staging path), so the
    // parked folder must come back byte-identical with no stash left.
    let root = temp_root("replace-failure");
    let target = root.join("merge");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(target.join(MASTER_NAME), "<viejo/>").unwrap();

    let stash = ReplaceStash::take(&target)
        .unwrap()
        .expect("an existing merge folder must be parked");
    std::fs::write(root.join(".merge.tmp"), "bloqueo").unwrap();
    let error = emit_merge_bundle(&minimal_bundle("merge"), &root, "merge").unwrap_err();
    assert_eq!(error.code(), "CREATE_FAILED");
    stash.restore().unwrap();

    assert!(target.is_dir(), "the previous merge run must survive");
    assert_eq!(
        std::fs::read(target.join(MASTER_NAME)).unwrap(),
        b"<viejo/>".to_vec()
    );
    let names: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        !names.iter().any(|name| name.contains(".stash")),
        "stash left behind: {names:?}"
    );
    cleanup(&root);
}
