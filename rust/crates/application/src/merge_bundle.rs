//! The approve-all merge use case: read the four inputs through the
//! [`XmlReader`] port, run the master and sales merges, and assemble the
//! importable bundle, the typed decision report, and the manifest.
//!
//! The call order mirrors `legacy/NI/ni_staging_merge.py:330-340` (`merge_files`):
//! master first, then sales against the **already-merged** master. No file
//! writing happens here — emission is Task 6.

use crate::engine::artifact_merge::{merge_inventory_decided, merge_pricebook_decided};
use crate::engine::merge::{merge_master_decided, merge_sales_decided};
use crate::generate_clean::iso_utc_now;
use crate::merge_review::{Decision, DecisionJournal, MergeReview, MergeSource, ProposedChange};
use crate::ports::XmlReader;
use catalog_countries::{bundle_names, effective_rules};
use catalog_domain::{
    ArtifactManifest, ArtifactReport, Country, DecisionRecord, MasterReport, MergeReport,
    ReadError, SalesReport, XmlDocument, XmlNode, to_xml_string,
};
use std::path::PathBuf;

/// The decision report's file name inside a run directory. One shared
/// constant: `merge_approve_all` records it in `manifest.reports` and the
/// emitter writes the file under the same name, so the two cannot drift.
pub const DECISION_REPORT_FILE: &str = "merge-decision.json";

/// The four XML inputs, supplied explicitly by the caller. No discovery and
/// no date inference inside the engine: every path is the caller's decision.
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

/// Everything the four merges produced, before any serialization.
struct MergedCatalog {
    /// The country derived from the inputs' `catalog-id`s — the prefix of
    /// every output name and the manifest's `country`.
    country: Country,
    master: XmlNode,
    master_report: MasterReport,
    sales: XmlNode,
    sales_report: SalesReport,
    artifacts: Option<MergedArtifacts>,
}

/// The three merged artifact documents with their report and manifest data.
struct MergedArtifacts {
    list: XmlNode,
    sale: XmlNode,
    inventory: XmlNode,
    report: ArtifactReport,
    inputs: Vec<String>,
}

/// The countries the merge flow can produce, enumerated explicitly. The
/// lookup below walks this list and never falls back to a default country:
/// GT is excluded (no GT merge inputs exist) and an id outside the list is
/// the explicit error, never a silent NI guess.
const MERGE_COUNTRIES: [Country; 2] = [Country::Ni, Country::Hn];

/// Matches a document pair's `catalog-id`s against every known country's
/// `Rules` (`master_catalog` + `sales_catalog`) — an explicit lookup, not a
/// guess. No country owning the pair is an error, whatever the ids are.
fn country_for(master_catalog_id: &str, sales_catalog_id: &str) -> Result<Country, MergeError> {
    for country in MERGE_COUNTRIES {
        let rules = effective_rules(country);
        if rules.master_catalog == master_catalog_id && rules.sales_catalog == sales_catalog_id {
            return Ok(country);
        }
    }
    Err(MergeError::new(
        "UNKNOWN_CATALOG",
        format!(
            "the catalog-ids master={master_catalog_id} sales={sales_catalog_id} match no configured country"
        ),
    ))
}

/// The root `catalog-id` of one input document. A document without the
/// attribute yields `""`, which matches no country and therefore raises
/// `UNKNOWN_CATALOG` — there is no silent default.
fn root_catalog_id(doc: &XmlNode) -> &str {
    doc.attributes
        .iter()
        .find(|(name, _)| name == "catalog-id")
        .map(|(_, value)| value.as_str())
        .unwrap_or("")
}

/// The merge country of all four inputs: both document pairs must resolve
/// through [`country_for`] and agree on one country.
fn merge_country(
    generated_master: &XmlNode,
    generated_sales: &XmlNode,
    baseline_master: &XmlNode,
    baseline_sales: &XmlNode,
) -> Result<Country, MergeError> {
    let generated = country_for(
        root_catalog_id(generated_master),
        root_catalog_id(generated_sales),
    )?;
    let baseline = country_for(
        root_catalog_id(baseline_master),
        root_catalog_id(baseline_sales),
    )?;
    if generated != baseline {
        return Err(MergeError::new(
            "COUNTRY_MISMATCH",
            format!(
                "the generated inputs belong to {generated} but the staging inputs belong to {baseline}"
            ),
        ));
    }
    Ok(generated)
}

/// Reads the four (or ten) inputs through the port and runs the four merges
/// against one journal — the shared path of preview, approve-all, and manual.
/// The call order mirrors `legacy/NI/ni_staging_merge.py:330-340` (`merge_files`):
/// master first, then sales against the **already-merged** master.
fn run_merges(
    reader: &dyn XmlReader,
    inputs: &MergeInputs,
    journal: &mut DecisionJournal<'_>,
) -> Result<MergedCatalog, MergeError> {
    let generated_master = reader.read(&inputs.generated_master)?;
    let generated_sales = reader.read(&inputs.generated_sales)?;
    let baseline_master = reader.read(&inputs.baseline_master)?;
    let baseline_sales = reader.read(&inputs.baseline_sales)?;

    // The country is derived from the inputs' configuration, never guessed:
    // unknown ids stop the merge here, before anything is proposed.
    let country = merge_country(
        &generated_master,
        &generated_sales,
        &baseline_master,
        &baseline_sales,
    )?;

    let (master, master_report) =
        merge_master_decided(&generated_master, &baseline_master, journal);
    let (sales, sales_report) =
        merge_sales_decided(&generated_sales, &baseline_sales, &master, journal);

    let mut artifacts = None;
    if let Some(artifact_inputs) = &inputs.artifacts {
        let clean_list = reader.read(&artifact_inputs.clean_list)?;
        let clean_sale = reader.read(&artifact_inputs.clean_sale)?;
        let clean_inventory = reader.read(&artifact_inputs.clean_inventory)?;
        let baseline_list = reader.read(&artifact_inputs.baseline_list)?;
        let baseline_sale = reader.read(&artifact_inputs.baseline_sale)?;
        let baseline_inventory = reader.read(&artifact_inputs.baseline_inventory)?;

        let (list, list_counts) = merge_pricebook_decided(
            &clean_list,
            &baseline_list,
            MergeSource::PricebookList,
            journal,
        );
        let (sale, sale_counts) = merge_pricebook_decided(
            &clean_sale,
            &baseline_sale,
            MergeSource::PricebookSale,
            journal,
        );
        let (inventory, inventory_counts) =
            merge_inventory_decided(&clean_inventory, &baseline_inventory, journal);

        artifacts = Some(MergedArtifacts {
            list,
            sale,
            inventory,
            // The `precios_*` counters cover both books together; the report's
            // vocabulary stays Spanish like the rest of the decision report.
            report: ArtifactReport {
                precios_actualizados: list_counts.actualizados + sale_counts.actualizados,
                precios_agregados: list_counts.agregados + sale_counts.agregados,
                precios_preservados: list_counts.preservados + sale_counts.preservados,
                stock_actualizados: inventory_counts.actualizados,
                stock_agregados: inventory_counts.agregados,
                stock_preservados: inventory_counts.preservados,
            },
            inputs: vec![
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
            ],
        });
    }

    Ok(MergedCatalog {
        country,
        master,
        master_report,
        sales,
        sales_report,
        artifacts,
    })
}

/// Assembles the in-memory bundle from one journal run: the two importable
/// files, any merged artifacts, the decision report (`decisions` only for a
/// manual run), and the manifest. Nothing is written to disk here.
fn merge_with(
    reader: &dyn XmlReader,
    inputs: &MergeInputs,
    run_id: &str,
    journal: &mut DecisionJournal<'_>,
    decisions: Option<DecisionRecord>,
) -> Result<MergeBundle, MergeError> {
    let merged = run_merges(reader, inputs, journal)?;

    // S2: the merged files carry the same names the clean generation emits
    // for the derived country (`NI-cargaX-master.xml`, `HN-cargaX-master.xml`
    // …), from the very same `rules.output_prefix` source `bundle_names`
    // uses. Only the destination folder differs (`limpia\` vs `merge\`).
    let names = bundle_names(effective_rules(merged.country));
    let master_name = names.master;
    let sales_name = names.sales;

    // Optional artifact phase: the three merged documents and their six
    // input paths. The catalog contract is untouched either way. The phase
    // covers the country's two price books and its inventory list only —
    // HN's PhonePricingMatrix (`Rules::phone_pricing`) is NOT part of the
    // merge: it is regenerated from the Sheet, never staged, so no merge
    // input or output ever names it.
    let mut artifact_files: Vec<(String, String)> = Vec::new();
    let mut artifact_names: Vec<String> = Vec::new();
    let mut artifact_report: Option<ArtifactReport> = None;
    let mut extra_inputs: Vec<String> = Vec::new();

    if let Some(artifacts) = merged.artifacts {
        let list_name = names.pricebook_list;
        let sale_name = names.pricebook_sale;
        let inventory_name = names.inventory;

        for (name, root) in [
            (list_name.clone(), artifacts.list),
            (sale_name.clone(), artifacts.sale),
            (inventory_name.clone(), artifacts.inventory),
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
        extra_inputs = artifacts.inputs;
        artifact_report = Some(artifacts.report);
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
        country: merged.country,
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
                    root: merged.master,
                }),
            ),
            (
                sales_name,
                to_xml_string(&XmlDocument {
                    declaration: true,
                    root: merged.sales,
                }),
            ),
        ],
        artifacts: artifact_files,
        report: MergeReport {
            master: merged.master_report,
            sales: merged.sales_report,
            artifacts: artifact_report,
            decisions,
        },
        manifest,
    })
}

/// Runs the approve-all merge over the four supplied inputs and returns the
/// bundle in memory: the clean-style `<prefix>-master.xml` and
/// `<prefix>-sales.xml` names for the derived country, the decision report,
/// and the manifest, where the country is derived from the inputs'
/// `catalog-id`s (`NI` for NI inputs, `HN` for HN inputs; unknown ids are the
/// `UNKNOWN_CATALOG` error). Nothing is written to disk.
pub fn merge_approve_all(
    reader: &dyn XmlReader,
    inputs: &MergeInputs,
    run_id: &str,
) -> Result<MergeBundle, MergeError> {
    let mut decide = |_: &ProposedChange| Decision::Approved;
    let mut journal = DecisionJournal::new(&mut decide);
    merge_with(reader, inputs, run_id, &mut journal, None)
}

/// The preview: every change the merge would apply, in application order,
/// with nothing decided yet. The inputs are read and merged exactly as the
/// real run does; only the serialization is skipped.
pub fn merge_preview(
    reader: &dyn XmlReader,
    inputs: &MergeInputs,
) -> Result<Vec<ProposedChange>, MergeError> {
    merge_preview_with_country(reader, inputs).map(|(changes, _)| changes)
}

/// The clean-style output prefix for the merge flow's derived country:
/// the same `rules.output_prefix` source `bundle_names` names the written
/// files with. The view pushes this for the Salida/Resumen preview lines.
pub fn merge_output_prefix(country: Country) -> &'static str {
    effective_rules(country).output_prefix
}

/// The preview plus the country derived from the inputs' `catalog-id`s, so
/// the view can render the clean-style output names before applying.
pub fn merge_preview_with_country(
    reader: &dyn XmlReader,
    inputs: &MergeInputs,
) -> Result<(Vec<ProposedChange>, Country), MergeError> {
    let mut decide = |_: &ProposedChange| Decision::Approved;
    let mut journal = DecisionJournal::new(&mut decide);
    let merged = run_merges(reader, inputs, &mut journal)?;
    let changes = journal
        .into_entries()
        .into_iter()
        .map(|entry| entry.change)
        .collect();
    Ok((changes, merged.country))
}

/// The manual merge: every change resolves through `review`, the bundle
/// carries the decision record, and nothing is read or written while any
/// change is still pending (`UNRESOLVED`).
pub fn merge_manual(
    reader: &dyn XmlReader,
    inputs: &MergeInputs,
    run_id: &str,
    review: &MergeReview,
) -> Result<MergeBundle, MergeError> {
    if !review.is_complete() {
        return Err(MergeError::new(
            "UNRESOLVED",
            "every change must be approved or rejected before writing",
        ));
    }
    let mut decide = review.decider();
    let mut journal = DecisionJournal::new(&mut decide);
    merge_with(
        reader,
        inputs,
        run_id,
        &mut journal,
        Some(review.record()),
    )
}
