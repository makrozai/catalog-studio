use catalog_infrastructure::RunDirectory;
use std::path::PathBuf;

/// Unique per test: these run in parallel inside one process, and a shared
/// root would let one test delete another's staging directory.
fn temp_root(label: &str) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("catalog-studio-run-{}-{label}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn drop_without_commit_creates_no_final_output() {
    let root = temp_root("drop");
    {
        let run = RunDirectory::create(&root, "run-1").unwrap();
        std::fs::write(run.path().join("partial.xml"), "<x/>").unwrap();
    }
    assert!(
        !root.join("run-1").exists(),
        "cancel must never create final output"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn commit_moves_the_temp_directory_into_place() {
    let root = temp_root("commit");
    let run = RunDirectory::create(&root, "run-2").unwrap();
    std::fs::write(run.path().join("a.xml"), "<a/>").unwrap();
    let final_path = run.commit("run-2").unwrap();
    assert!(final_path.join("a.xml").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn traversal_run_ids_and_final_names_are_refused() {
    let root = temp_root("traversal");
    assert_eq!(
        RunDirectory::create(&root, "../escape").unwrap_err().code(),
        "INVALID_RUN_ID"
    );
    assert_eq!(
        RunDirectory::create(&root, "run/3").unwrap_err().code(),
        "INVALID_RUN_ID"
    );
    assert_eq!(
        RunDirectory::create(&root, "").unwrap_err().code(),
        "INVALID_RUN_ID"
    );
    let run = RunDirectory::create(&root, "run-4").unwrap();
    assert_eq!(run.commit("../escape").unwrap_err().code(), "ROOT_ESCAPE");
    let _ = std::fs::remove_dir_all(&root);
}
