//! Atomic emission of a [`MergeBundle`]: a run directory materializes only
//! when every file was written, because [`RunDirectory::commit`] renames the
//! staging area into place as the last step.

use crate::run_dir::RunDirectory;
use crate::xml_write::write_bundle;
use catalog_application::{DECISION_REPORT_FILE, MergeBundle, MergeError};
use std::path::{Path, PathBuf};

/// Writes `bundle` under `root/<run_id>` atomically: the two importable XML
/// files, any merged artifacts, the decision report (pretty JSON plus a
/// trailing newline), and `manifest.json`. The final directory is named after
/// `run_id`; a failure before the commit leaves no final directory, because
/// [`RunDirectory`] never commits on drop.
pub fn emit_merge_bundle(
    bundle: &MergeBundle,
    root: &Path,
    run_id: &str,
) -> Result<PathBuf, MergeError> {
    let run = RunDirectory::create(root, run_id)
        .map_err(|err| MergeError::new(err.code(), err.to_string()))?;

    // The importable catalog files first, then any merged artifacts; the
    // names are validated as single path components on the way in.
    let mut files = bundle.files.clone();
    files.extend(bundle.artifacts.iter().cloned());
    write_bundle(run.path(), &files).map_err(|err| MergeError::new(err.code(), err.to_string()))?;

    // Decision report and manifest: pretty JSON plus the trailing newline the
    // repository's JSON files carry.
    let mut report = serde_json::to_string_pretty(&bundle.report)
        .map_err(|err| MergeError::new("SERIALIZE_FAILED", err.to_string()))?;
    report.push('\n');
    std::fs::write(run.path().join(DECISION_REPORT_FILE), report)
        .map_err(|err| MergeError::new("WRITE_FAILED", err.to_string()))?;

    let mut manifest = serde_json::to_string_pretty(&bundle.manifest)
        .map_err(|err| MergeError::new("SERIALIZE_FAILED", err.to_string()))?;
    manifest.push('\n');
    std::fs::write(run.path().join("manifest.json"), manifest)
        .map_err(|err| MergeError::new("WRITE_FAILED", err.to_string()))?;

    run.commit(run_id)
        .map_err(|err| MergeError::new(err.code(), err.to_string()))
}
