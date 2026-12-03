//! The approve-all merge use case: read the four inputs through the
//! [`XmlReader`] port, run the master and sales merges, and assemble the
//! importable bundle, the typed decision report, and the manifest.
//!
//! The call order mirrors `NI/ni_staging_merge.py:330-340` (`merge_files`):
//! master first, then sales against the **already-merged** master. No file
//! writing happens here — emission is Task 6.

use crate::generate_clean::iso_utc_now;
use crate::ni::merge::{merge_master, merge_sales};
use crate::ports::XmlReader;
use catalog_domain::{
    ArtifactManifest, Country, MergeReport, ReadError, XmlDocument, to_xml_string,
};
use std::path::PathBuf;

/// The four XML inputs, supplied explicitly by the caller. No discovery, no
/// date inference: `<fecha>` and every path are the caller's decision.
#[derive(Debug, Clone)]
pub struct MergeInputs {
    pub generated_master: PathBuf,
    pub generated_sales: PathBuf,
    pub baseline_master: PathBuf,
    pub baseline_sales: PathBuf,
}

/// Everything an approve-all merge produced: the two importable files as
/// `(filename, content)` pairs, auxiliary artifacts (empty until Task 5),
/// the decision report, and the run manifest.
#[derive(Debug)]
pub struct MergeBundle {
    pub files: Vec<(String, String)>,
    pub artifacts: Vec<(String, String)>,
    pub report: MergeReport,
    pub manifest: ArtifactManifest,
}

/// A merge could not run. `code` is stable and machine-readable; it is
/// propagated from the reader's [`ReadError`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeError {
    code: &'static str,
    message: String,
}

impl MergeError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn code(&self) -> &'static str {
        self.code
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl std::fmt::Display for MergeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for MergeError {}

impl From<ReadError> for MergeError {
    fn from(err: ReadError) -> Self {
        Self::new(err.code(), err.message())
    }
}

/// Runs the NI approve-all merge over the four supplied inputs and returns
/// the bundle in memory: `NI-<fecha>-master.xml`, `NI-<fecha>-sales.xml`,
/// the decision report, and the manifest. Nothing is written to disk.
pub fn merge_approve_all(
    reader: &dyn XmlReader,
    inputs: &MergeInputs,
    fecha: &str,
    run_id: &str,
) -> Result<MergeBundle, MergeError> {
    let generated_master = reader.read(&inputs.generated_master)?;
    let generated_sales = reader.read(&inputs.generated_sales)?;
    let baseline_master = reader.read(&inputs.baseline_master)?;
    let baseline_sales = reader.read(&inputs.baseline_sales)?;

    let (merged_master, master_report) = merge_master(&generated_master, &baseline_master);
    let (merged_sales, sales_report) =
        merge_sales(&generated_sales, &baseline_sales, &merged_master);

    let master_name = format!("NI-{fecha}-master.xml");
    let sales_name = format!("NI-{fecha}-sales.xml");

    let manifest = ArtifactManifest {
        run_id: run_id.to_string(),
        country: Country::Ni,
        flow: "merge".to_string(),
        inputs: vec![
            inputs.generated_master.to_string_lossy().to_string(),
            inputs.generated_sales.to_string_lossy().to_string(),
            inputs.baseline_master.to_string_lossy().to_string(),
            inputs.baseline_sales.to_string_lossy().to_string(),
        ],
        outputs: vec![master_name.clone(), sales_name.clone()],
        artifacts: Vec::new(),
        notes: Vec::new(),
        created_at: iso_utc_now(),
    };

    Ok(MergeBundle {
        files: vec![
            (
                master_name,
                to_xml_string(&XmlDocument {
                    declaration: true,
                    root: merged_master,
                }),
            ),
            (
                sales_name,
                to_xml_string(&XmlDocument {
                    declaration: true,
                    root: merged_sales,
                }),
            ),
        ],
        artifacts: Vec::new(),
        report: MergeReport {
            master: master_report,
            sales: sales_report,
            artifacts: None,
        },
        manifest,
    })
}
