//! The approve-all merge use case: read the four inputs through the
//! [`XmlReader`] port, run the master and sales merges, and assemble the
//! importable bundle, the typed decision report, and the manifest.
//!
//! The call order mirrors `NI/ni_staging_merge.py:330-340` (`merge_files`):
//! master first, then sales against the **already-merged** master. No file
//! writing happens here — emission is Task 6.

use crate::generate_clean::iso_utc_now;
use crate::ni::artifact_merge::{merge_inventory, merge_pricebook};
use crate::ni::merge::{merge_master, merge_sales};
use crate::ports::XmlReader;
use catalog_domain::{
    ArtifactManifest, ArtifactReport, Country, MergeReport, ReadError, XmlDocument, to_xml_string,
};
use std::path::PathBuf;

/// The decision report's file name inside a run directory. One shared
/// constant: `merge_approve_all` records it in `manifest.reports` and the
/// emitter writes the file under the same name, so the two cannot drift.
pub const DECISION_REPORT_FILE: &str = "merge-decision.json";

/// The four XML inputs, supplied explicitly by the caller. No discovery, no
/// date inference: `<fecha>` and every path are the caller's decision.
#[derive(Debug, Clone)]
pub struct MergeInputs {
    pub generated_master: PathBuf,
    pub generated_sales: PathBuf,
    pub baseline_master: PathBuf,
    pub baseline_sales: PathBuf,
    /// Optional merged-artifact inputs. When `None`, behavior and report are
    /// exactly the catalog-only merge.
    pub artifacts: Option<ArtifactInputs>,
}

/// The six price book and inventory inputs, also supplied explicitly.
#[derive(Debug, Clone)]
pub struct ArtifactInputs {
    pub clean_list: PathBuf,
    pub clean_sale: PathBuf,
    pub clean_inventory: PathBuf,
    pub baseline_list: PathBuf,
    pub baseline_sale: PathBuf,
    pub baseline_inventory: PathBuf,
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
    /// Builds an error from a stable code — the emitter uses it to pass
    /// `WriteError`/`RunDirError` codes through unchanged.
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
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

    // Optional artifact phase: the six price book/inventory paths, read
    // through the same port. The catalog contract is untouched either way.
    let mut artifact_files: Vec<(String, String)> = Vec::new();
    let mut artifact_names: Vec<String> = Vec::new();
    let mut artifact_report: Option<ArtifactReport> = None;
    let mut extra_inputs: Vec<String> = Vec::new();

    if let Some(artifact_inputs) = &inputs.artifacts {
        let clean_list = reader.read(&artifact_inputs.clean_list)?;
        let clean_sale = reader.read(&artifact_inputs.clean_sale)?;
        let clean_inventory = reader.read(&artifact_inputs.clean_inventory)?;
        let baseline_list = reader.read(&artifact_inputs.baseline_list)?;
        let baseline_sale = reader.read(&artifact_inputs.baseline_sale)?;
        let baseline_inventory = reader.read(&artifact_inputs.baseline_inventory)?;

        let (merged_list, list_counts) = merge_pricebook(&clean_list, &baseline_list);
        let (merged_sale, sale_counts) = merge_pricebook(&clean_sale, &baseline_sale);
        let (merged_inventory, inventory_counts) =
            merge_inventory(&clean_inventory, &baseline_inventory);

        let list_name = format!("NI-{fecha}-pricebook-list.xml");
        let sale_name = format!("NI-{fecha}-pricebook-sale.xml");
        let inventory_name = format!("NI-{fecha}-inventory.xml");

        for (name, root) in [
            (list_name.clone(), merged_list),
            (sale_name.clone(), merged_sale),
            (inventory_name.clone(), merged_inventory),
        ] {
            artifact_files.push((
                name.clone(),
                to_xml_string(&XmlDocument {
                    declaration: true,
                    root,
                }),
            ));
            artifact_names.push(name);
        }
        extra_inputs = vec![
            artifact_inputs.clean_list.to_string_lossy().to_string(),
            artifact_inputs.clean_sale.to_string_lossy().to_string(),
            artifact_inputs
                .clean_inventory
                .to_string_lossy()
                .to_string(),
            artifact_inputs.baseline_list.to_string_lossy().to_string(),
            artifact_inputs.baseline_sale.to_string_lossy().to_string(),
            artifact_inputs
                .baseline_inventory
                .to_string_lossy()
                .to_string(),
        ];
        // The `precios_*` counters cover both books together; the report's
        // vocabulary stays Spanish like the rest of the decision report.
        artifact_report = Some(ArtifactReport {
            precios_actualizados: list_counts.actualizados + sale_counts.actualizados,
            precios_agregados: list_counts.agregados + sale_counts.agregados,
            precios_preservados: list_counts.preservados + sale_counts.preservados,
            stock_actualizados: inventory_counts.actualizados,
            stock_agregados: inventory_counts.agregados,
            stock_preservados: inventory_counts.preservados,
        });
    }

    let mut inputs_list = vec![
        inputs.generated_master.to_string_lossy().to_string(),
        inputs.generated_sales.to_string_lossy().to_string(),
        inputs.baseline_master.to_string_lossy().to_string(),
        inputs.baseline_sales.to_string_lossy().to_string(),
    ];
    inputs_list.extend(extra_inputs);

    let manifest = ArtifactManifest {
        run_id: run_id.to_string(),
        country: Country::Ni,
        flow: "merge".to_string(),
        inputs: inputs_list,
        outputs: vec![master_name.clone(), sales_name.clone()],
        artifacts: artifact_names,
        reports: vec![DECISION_REPORT_FILE.to_string()],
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
        artifacts: artifact_files,
        report: MergeReport {
            master: master_report,
            sales: sales_report,
            artifacts: artifact_report,
            decisions: None,
        },
        manifest,
    })
}
