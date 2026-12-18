//! Production workspace for Catalog Studio.
//!
//! The desktop entry point (`src/main.rs`) is added when the Slint UI is
//! wired in; for now this crate is the composition root that re-exports the
//! layered crates so later stages depend on one entry point.

pub use catalog_domain::*;

pub mod application {
    pub use catalog_application::*;
}

pub mod countries {
    pub use catalog_countries::*;
}

pub mod infrastructure {
    pub use catalog_infrastructure::*;
}

slint::include_modules!();

pub mod platform;

use catalog_application::engine::{build_deletion, deletion_file_name};
use catalog_application::merge_state::transition as merge_transition;
use catalog_application::{
    ArtifactInputs, Artifacts, CleanBundle, DECISION_REPORT_FILE, Decision, GenerateCleanCatalog,
    InspectWorkbook, InspectionEvent, InspectionState, MergeBundle, MergeEvent, MergeInputs,
    MergeReview, MergeStage, ProgressEvent, ReviewFilter, ReviewRow, XmlReader, merge_manual,
    merge_output_prefix, merge_preview_with_country, transition,
};
use catalog_infrastructure::{
    CalamineReader, OutputError, OutputPlan, OutputStrategy, ReplaceStash, XmlFileReader,
    emit_merge_bundle, read_image_cache,
    update::{
        UpdateError, apply_restarts_app, check_for_update, cleanup_stale_update,
        clear_check_failure, install_target, record_check_failure, record_startup_health,
        run_update, take_check_failure, take_update_failure,
    },
    write_run,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};

/// UI-side flow state: the state machine position plus the chosen workbook
/// for generation, the stage, review, and filter for the merge tab, and the
/// Rust-side state the Deletion and Catalog views read.
struct FlowState {
    inspection: InspectionState,
    workbook: Option<PathBuf>,
    run_counter: u32,
    merge_stage: MergeStage,
    merge_review: Option<MergeReview>,
    merge_filter: ReviewFilter,
    merge_counter: u32,
    /// Every product of the last parsed master document, for the catalog.
    catalog: Vec<CatalogProduct>,
}

impl FlowState {
    fn new() -> Self {
        Self {
            inspection: InspectionState::CountrySelected,
            workbook: None,
            run_counter: 0,
            merge_stage: MergeStage::InputsSelected,
            merge_review: None,
            merge_filter: ReviewFilter::All,
            merge_counter: 0,
            catalog: Vec::new(),
        }
    }
}

/// One `<product>` of a parsed master document, flattened for the catalog
/// list and detail panel.
struct CatalogProduct {
    id: String,
    label: String,
    assignments: Vec<String>,
    attributes: Vec<String>,
    raw_xml: String,
}

fn parse_country(value: &str) -> catalog_domain::Country {
    match value {
        "GT" => catalog_domain::Country::Gt,
        "HN" => catalog_domain::Country::Hn,
        _ => catalog_domain::Country::Ni,
    }
}

fn string_list<I: Iterator<Item = String>>(items: I) -> ModelRc<SharedString> {
    let model = VecModel::default();
    for item in items {
        model.push(item.into());
    }
    ModelRc::new(model)
}

/// The value of `key` on `node`'s own attributes.
fn attribute_value(node: &XmlNode, key: &str) -> Option<String> {
    node.attributes
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.clone())
}

/// The text of `node`'s first direct child named `name`, if any.
fn child_text(node: &XmlNode, name: &str) -> Option<String> {
    node.children
        .iter()
        .find(|child| child.name == name)
        .map(|child| child.text.clone())
}

/// The `<custom-attribute>` entries of one product as `id = value` lines. A
/// list attribute carries `<value>` children instead of text; the value is
/// capped so a datasheet payload cannot flood the detail panel.
fn custom_attribute_lines(product: &XmlNode) -> Vec<String> {
    let Some(container) = product
        .children
        .iter()
        .find(|child| child.name == "custom-attributes")
    else {
        return Vec::new();
    };
    container
        .children
        .iter()
        .filter(|child| child.name == "custom-attribute")
        .take(10)
        .map(|attribute| {
            let id = attribute_value(attribute, "attribute-id").unwrap_or_default();
            let value = if attribute.children.is_empty() {
                attribute.text.clone()
            } else {
                attribute
                    .children
                    .iter()
                    .filter(|value| value.name == "value")
                    .map(|value| value.text.clone())
                    .collect::<Vec<String>>()
                    .join(", ")
            };
            let value = if value.chars().count() > 120 {
                let head: String = value.chars().take(120).collect();
                format!("{head}…")
            } else {
                value
            };
            format!("{id} = {value}")
        })
        .collect()
}

/// Every `<product>` of a parsed master document, in document order. The
/// domain's `by_id` index skips products without a `product-id` and keeps
/// one row per id, like every other catalog index in the workspace.
fn collect_products(root: &XmlNode) -> Vec<CatalogProduct> {
    xml_tree::by_id(root, "product", "product-id")
        .into_iter()
        .map(|(id, node)| {
            let label = child_text(node, "display-name")
                .filter(|text| !text.trim().is_empty())
                .or_else(|| child_text(node, "name").filter(|text| !text.trim().is_empty()))
                .unwrap_or_default();
            let assignments = node
                .children
                .iter()
                .filter(|child| child.name == "category-assignment")
                .filter_map(|child| attribute_value(child, "category-id"))
                .collect();
            let raw_xml = to_xml_string(&XmlDocument {
                declaration: false,
                root: node.clone(),
            });
            CatalogProduct {
                id,
                label,
                assignments,
                attributes: custom_attribute_lines(node),
                raw_xml,
            }
        })
        .collect()
}

/// The products matching `query` in id or label, case-insensitively; an
/// empty query keeps every product.
fn matching_products<'a>(products: &'a [CatalogProduct], query: &str) -> Vec<&'a CatalogProduct> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return products.iter().collect();
    }
    products
        .iter()
        .filter(|product| {
            product.id.to_lowercase().contains(&needle)
                || product.label.to_lowercase().contains(&needle)
        })
        .collect()
}

/// Replaces the visible product rows with `products`.
fn push_catalog_rows(catalog: &CatalogState, products: Vec<&CatalogProduct>) {
    let model: VecModel<CatalogRow> = VecModel::default();
    for product in products {
        model.push(CatalogRow {
            id: product.id.clone().into(),
            label: product.label.clone().into(),
        });
    }
    catalog.set_products(ModelRc::new(model));
}

/// Drops the selected product's detail fields.
fn clear_catalog_detail(catalog: &CatalogState) {
    catalog.set_detail_id("".into());
    catalog.set_detail_label("".into());
    catalog.set_detail_assignments(string_list(std::iter::empty::<String>()));
    catalog.set_detail_attributes(string_list(std::iter::empty::<String>()));
    catalog.set_detail_raw_xml("".into());
    catalog.set_show_raw(false);
}

/// Drops the deletion preview's result fields (not the inputs or country).
fn clear_deletion_result(deletion: &DeletionState) {
    deletion.set_category_count(0);
    deletion.set_assignment_count(0);
    deletion.set_output_file("".into());
}

/// The OS-native folder revealer, chosen without new dependencies:
/// `explorer` on Windows, `open` on macOS, `xdg-open` elsewhere.
fn open_folder_command() -> &'static str {
    if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    }
}

/// The ten file keys the merge view offers. The output folder is not one:
/// the run writes into the route configured in Configuraciones (T7).
const MERGE_FILE_KEYS: [&str; 10] = [
    "clean-master",
    "clean-sales",
    "staging-master",
    "staging-sales",
    "clean-list",
    "clean-sale",
    "clean-inventory",
    "staging-list",
    "staging-sale",
    "staging-inventory",
];

/// Stores one picked path in the matching `MergeState` property.
fn set_merge_input(merge: &MergeState, key: &str, value: &str) -> bool {
    match key {
        "clean-master" => merge.set_clean_master(value.into()),
        "clean-sales" => merge.set_clean_sales(value.into()),
        "staging-master" => merge.set_staging_master(value.into()),
        "staging-sales" => merge.set_staging_sales(value.into()),
        "clean-list" => merge.set_clean_list(value.into()),
        "clean-sale" => merge.set_clean_sale(value.into()),
        "clean-inventory" => merge.set_clean_inventory(value.into()),
        "staging-list" => merge.set_staging_list(value.into()),
        "staging-sale" => merge.set_staging_sale(value.into()),
        "staging-inventory" => merge.set_staging_inventory(value.into()),
        _ => return false,
    }
    true
}

/// Builds the explicit inputs from the view's properties: the four catalog
/// paths always, the six artifact paths only behind the toggle. No
/// discovery, no date inference — every path is the caller's.
fn merge_inputs_from(merge: &MergeState) -> MergeInputs {
    let mut inputs = MergeInputs {
        generated_master: PathBuf::from(merge.get_clean_master().to_string()),
        generated_sales: PathBuf::from(merge.get_clean_sales().to_string()),
        baseline_master: PathBuf::from(merge.get_staging_master().to_string()),
        baseline_sales: PathBuf::from(merge.get_staging_sales().to_string()),
        artifacts: None,
    };
    if merge.get_include_artifacts() {
        inputs.artifacts = Some(ArtifactInputs {
            clean_list: PathBuf::from(merge.get_clean_list().to_string()),
            clean_sale: PathBuf::from(merge.get_clean_sale().to_string()),
            clean_inventory: PathBuf::from(merge.get_clean_inventory().to_string()),
            baseline_list: PathBuf::from(merge.get_staging_list().to_string()),
            baseline_sale: PathBuf::from(merge.get_staging_sale().to_string()),
            baseline_inventory: PathBuf::from(merge.get_staging_inventory().to_string()),
        });
    }
    inputs
}

/// Maps the review's rows onto the Slint model.
fn merge_rows_model(rows: Vec<ReviewRow>) -> ModelRc<MergeRow> {
    let model = VecModel::default();
    for row in rows {
        model.push(MergeRow {
            kind: row.kind.into(),
            entity: row.entity.into(),
            entity_key: row.entity_key.into(),
            attribute: row.attribute.into(),
            source: row.source.into(),
            change_kind: row.change_kind.into(),
            old: row.old.into(),
            proposed: row.proposed.into(),
            decision: row.decision.into(),
            is_override: row.is_override,
        });
    }
    ModelRc::new(model)
}

/// Pushes the review's counters, rows, and apply guard onto the view.
fn refresh_merge_view(ui: &MainWindow, flow: &FlowState) {
    let Some(review) = flow.merge_review.as_ref() else {
        return;
    };
    let merge = ui.global::<MergeState>();
    let counts = review.counts();
    merge.set_pending_count(counts.pending as i32);
    merge.set_approved_count(counts.approved as i32);
    merge.set_rejected_count(counts.rejected as i32);
    merge.set_can_apply(review.is_complete());
    merge.set_rows(merge_rows_model(review.rows(flow.merge_filter)));
}

/// Drops the review and clears everything the preview had pushed; with no
/// derived country left, the prefix returns to the pre-inspection
/// placeholder.
fn clear_merge_review(ui: &MainWindow, flow: &mut FlowState) {
    flow.merge_review = None;
    flow.merge_filter = ReviewFilter::All;
    let merge = ui.global::<MergeState>();
    merge.set_rows(merge_rows_model(Vec::new()));
    merge.set_pending_count(0);
    merge.set_approved_count(0);
    merge.set_rejected_count(0);
    merge.set_can_apply(false);
    merge.set_filter("all".into());
    merge.set_error_code("".into());
    merge.set_output_prefix(initial_merge_output_prefix().into());
}

/// The placeholder prefix the merge view renders before any preview derives
/// the inputs' country: NI, matching the view's default country toggle, not
/// a neutral value. Derived from the same country rules source the clean
/// generation (`bundle_names`/`rules.output_prefix`) uses.
fn initial_merge_output_prefix() -> &'static str {
    merge_output_prefix(catalog_domain::Country::Ni)
}

/// The files the emitter writes into a merge run folder, in the order the
/// result modal lists them: catalog files, merged artifacts, then the
/// decision report and the manifest `emit_merge_bundle` adds.
fn merge_result_files(bundle: &MergeBundle) -> Vec<String> {
    let mut names: Vec<String> = bundle.files.iter().map(|(name, _)| name.clone()).collect();
    names.extend(bundle.artifacts.iter().map(|(name, _)| name.clone()));
    names.push(DECISION_REPORT_FILE.to_string());
    names.push("manifest.json".to_string());
    names
}

/// The result modal's short summary (S6): the file count plus the
/// approved/rejected resolutions read from the bundle's decision report —
/// the report is the source, never a recount of the preview.
fn merge_result_summary(bundle: &MergeBundle, file_count: usize) -> String {
    let (mut approved, mut rejected) = (0_usize, 0_usize);
    if let Some(decisions) = bundle.report.decisions.as_ref() {
        for change in &decisions.resolved {
            match change.decision.as_str() {
                "approved" => approved += 1,
                "rejected" => rejected += 1,
                _ => {}
            }
        }
    }
    format!("{file_count} archivos · {approved} decisiones aprobadas · {rejected} rechazadas")
}

/// Pushes the configured output-root state into the merge view (S1/S3):
/// the Apply gate reads the live `output_root_ready` value, so the route
/// chosen in Configuraciones enables the merge apply — and clearing it
/// disables it again. The Resumen line reads the destination preview
/// (F4): today's date folder under the root, because the country segment
/// only exists after the engine runs. Called when the view loads and
/// from both Configuraciones output-root callbacks. Never touches
/// `output_prefix`: a preview-derived country prefix must survive
/// re-picking or clearing the route.
fn push_output_root(ui: &MainWindow) {
    let root = catalog_countries::config::output_root().unwrap_or_default();
    let ready = !root.is_empty();
    let merge = ui.global::<MergeState>();
    merge.set_output_root_ready(ready);
    // F4: `<root>\<YYYY-MM-DD>` from the same helper `plan_today` plans
    // with. An empty root previews nothing, exactly like `plan` treats
    // it as missing.
    let preview = match output_root_today() {
        Some((path, today)) if !path.as_os_str().is_empty() => {
            format!("{}\\{}", path.display(), today)
        }
        _ => String::new(),
    };
    merge.set_output_preview(preview.into());
}

/// The `manifest.json` content of an export: the same `ArtifactManifest`
/// the merge emitter serializes, rendered as pretty JSON with the trailing
/// newline `emit_merge_bundle` writes. `serde_json` is only a
/// dev-dependency of this package, so the writer lives here and
/// `ui_shell_tests` pins it to serde's output value-for-value.
pub fn manifest_json(manifest: &ArtifactManifest) -> String {
    let mut out = String::from("{\n");
    out.push_str(&format!(
        "  \"run_id\": \"{}\",\n",
        json_escape(&manifest.run_id)
    ));
    out.push_str(&format!(
        "  \"country\": \"{}\",\n",
        json_country(manifest.country)
    ));
    out.push_str(&format!(
        "  \"flow\": \"{}\",\n",
        json_escape(&manifest.flow)
    ));
    out.push_str(&format!(
        "  \"inputs\": {},\n",
        json_array(&manifest.inputs)
    ));
    out.push_str(&format!(
        "  \"outputs\": {},\n",
        json_array(&manifest.outputs)
    ));
    out.push_str(&format!(
        "  \"artifacts\": {},\n",
        json_array(&manifest.artifacts)
    ));
    out.push_str(&format!(
        "  \"reports\": {},\n",
        json_array(&manifest.reports)
    ));
    out.push_str(&format!("  \"notes\": {},\n", json_array(&manifest.notes)));
    out.push_str(&format!(
        "  \"created_at\": \"{}\"\n",
        json_escape(&manifest.created_at)
    ));
    out.push_str("}\n");
    out
}

/// Serde's external tagging renders a unit variant by name (`"Ni"`), never
/// the display code — the exporter must match it exactly.
fn json_country(country: Country) -> &'static str {
    match country {
        Country::Ni => "Ni",
        Country::Gt => "Gt",
        Country::Hn => "Hn",
    }
}

/// A pretty string array: `[]` when empty, one indented item per line
/// otherwise — serde_json's `to_string_pretty` shape.
fn json_array(items: &[String]) -> String {
    if items.is_empty() {
        return "[]".to_string();
    }
    let mut out = String::from("[\n");
    for (index, item) in items.iter().enumerate() {
        out.push_str("    \"");
        out.push_str(&json_escape(item));
        out.push('"');
        if index + 1 < items.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("  ]");
    out
}

/// JSON string escaping matching serde_json's output: the four short
/// escapes, `\b`/`\f`, `\u00xx` for the remaining controls, raw UTF-8.
fn json_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            control if control < '\u{20}' => {
                out.push_str(&format!("\\u{:04x}", u32::from(control)));
            }
            other => out.push(other),
        }
    }
    out
}

/// The configured output root and today's local date (`YYYY-MM-DD`), the
/// two inputs every `*_today` helper shares; `None` when no root is
/// configured.
fn output_root_today() -> Option<(PathBuf, String)> {
    let root = catalog_countries::config::output_root()?;
    Some((
        PathBuf::from(root),
        chrono::Local::now().format("%Y-%m-%d").to_string(),
    ))
}

/// Plans today's `<fecha>\<país>\<modo>` folder under the configured root
/// (S2/S3): `RootMissing` when no root is configured, the configured root
/// is empty, or it no longer exists on disk.
pub fn plan_today(
    country: &str,
    mode: &str,
    strategy: OutputStrategy,
) -> Result<OutputPlan, OutputError> {
    let Some((root, today)) = output_root_today() else {
        return Err(OutputError::RootMissing);
    };
    catalog_infrastructure::plan(&root, &today, country, mode, strategy)
}

/// `true` when today's `<fecha>\<país>\<modo>` folder already exists —
/// `false` when no root is configured. The conflict check T6 consumes.
pub fn exists_today(country: &str, mode: &str) -> bool {
    let Some((root, today)) = output_root_today() else {
        return false;
    };
    catalog_infrastructure::exists(&root, &today, country, mode)
}

/// Plans today's folder with `strategy` and writes the run's files into
/// it: files + artifacts + manifest.json. On failure the error keeps the
/// folder that was attempted when the plan existed, so the result modal
/// can still show the full path (S6).
fn write_run_today(
    country: &str,
    strategy: OutputStrategy,
    bundle: &CleanBundle,
) -> Result<(PathBuf, Vec<String>), (OutputError, PathBuf)> {
    let plan = match plan_today(country, "limpia", strategy) {
        Ok(plan) => plan,
        Err(error) => return Err((error, PathBuf::new())),
    };
    let mut files: Vec<(String, String)> = bundle.files.clone();
    files.extend(bundle.artifacts.iter().cloned());
    files.push(("manifest.json".to_string(), manifest_json(&bundle.manifest)));
    let names: Vec<String> = files.iter().map(|(name, _)| name.clone()).collect();
    match write_run(&plan, &files) {
        Ok(dir) => Ok((dir, names)),
        Err(error) => Err((error, plan.dir)),
    }
}

/// The Result view's details the run modal now shows beside the folder
/// (T8): the run's notes, its finding codes, and the severity counts.
#[derive(Default)]
struct RunDetails {
    notes: Vec<String>,
    finding_codes: Vec<String>,
    errors: usize,
    warnings: usize,
    info: usize,
}

/// Fills the centered result modal (S6) with either the folder that was
/// written and its file names, the summary, and the Result view's
/// migrated details (T8), or the write failure, and shows it. Every
/// field is overwritten on each push, so a failed run can never carry
/// the previous run's details.
fn push_run_result(
    ui: &MainWindow,
    ok: bool,
    path: &Path,
    files: Vec<String>,
    summary: &str,
    error: &str,
    details: RunDetails,
) {
    let state = ui.global::<RunResultState>();
    state.set_ok(ok);
    state.set_path(path.to_string_lossy().to_string().into());
    state.set_files(string_list(files.into_iter()));
    state.set_summary(summary.into());
    state.set_error(error.into());
    state.set_notes(string_list(details.notes.into_iter()));
    state.set_finding_codes(string_list(details.finding_codes.into_iter()));
    state.set_error_count(details.errors as i32);
    state.set_warning_count(details.warnings as i32);
    state.set_info_count(details.info as i32);
    state.set_visible(true);
}

/// Registers the Generate view's callbacks. `chosen` is the shared cell
/// the conflict dialog's answers record their strategy into: whichever
/// flow parked the dialog (Generate or Merge) consumes it on re-entry.
fn register_generate_callbacks(
    ui: &MainWindow,
    flow: &Rc<RefCell<FlowState>>,
    chosen: &Rc<RefCell<Option<OutputStrategy>>>,
) {
    let chosen = Rc::clone(chosen);

    {
        let flow = Rc::clone(flow);
        let weak = ui.as_weak();
        ui.global::<GenerateState>().on_select_workbook(move || {
            // Cancelling the native dialog must not advance the state.
            let Some(path) = rfd::FileDialog::new()
                .add_filter("Workbook", &["xlsx"])
                .pick_file()
            else {
                return;
            };
            let next = match transition(flow.borrow().inspection, InspectionEvent::SelectWorkbook) {
                Ok(next) => next,
                Err(_) => return,
            };
            {
                let mut state = flow.borrow_mut();
                state.inspection = next;
                state.workbook = Some(path.clone());
            }
            if let Some(ui) = weak.upgrade() {
                let generate = ui.global::<GenerateState>();
                generate.set_selected_workbook(path.to_string_lossy().to_string().into());
                generate.set_run_state("WorkbookSelected".into());
                generate.set_error_code("".into());
            }
        });
    }

    {
        let weak = ui.as_weak();
        ui.global::<GenerateState>().on_select_image_cache(move || {
            // Optional input: cancelling the dialog changes nothing.
            let Some(path) = rfd::FileDialog::new()
                .add_filter("JSON", &["json"])
                .pick_file()
            else {
                return;
            };
            if let Some(ui) = weak.upgrade() {
                ui.global::<GenerateState>()
                    .set_selected_image_cache(path.to_string_lossy().to_string().into());
            }
        });
    }

    {
        let flow = Rc::clone(flow);
        let weak = ui.as_weak();
        ui.global::<GenerateState>().on_start_inspection(move || {
            let path = {
                let mut state = flow.borrow_mut();
                match transition(state.inspection, InspectionEvent::StartInspection) {
                    Ok(next) => state.inspection = next,
                    Err(_) => return,
                }
                match state.workbook.clone() {
                    Some(path) => path,
                    None => return,
                }
            };

            let Some(ui) = weak.upgrade() else {
                return;
            };
            let generate = ui.global::<GenerateState>();
            let spec =
                catalog_countries::spec(parse_country(generate.get_selected_country().as_str()));
            generate.set_run_state("Inspecting".into());

            let mut events: Vec<ProgressEvent> = Vec::new();
            let outcome = InspectWorkbook::run(&CalamineReader, spec, &path, &mut events);
            if let Some(stage) = events.last() {
                generate.set_progress_stage(stage.stage.into());
            }

            let next = match transition(
                InspectionState::Inspecting,
                InspectionEvent::InspectionFinished,
            ) {
                Ok(next) => next,
                Err(_) => return,
            };
            flow.borrow_mut().inspection = next;

            match outcome {
                Ok(report) => {
                    generate.set_run_state("ValidationReady".into());
                    generate.set_summary_tabs(spec.required_tabs.len() as i32);
                    generate.set_summary_errors(report.error_count() as i32);
                    generate.set_summary_warnings(report.warning_count() as i32);
                }
                Err(error) => {
                    generate.set_run_state("Failed".into());
                    generate.set_error_code(error.code().into());
                }
            }
        });
    }

    {
        let flow = Rc::clone(flow);
        let weak = ui.as_weak();
        ui.global::<GenerateState>().on_cancel(move || {
            let next = match transition(flow.borrow().inspection, InspectionEvent::Cancel) {
                Ok(next) => next,
                Err(_) => return,
            };
            flow.borrow_mut().inspection = next;
            if let Some(ui) = weak.upgrade() {
                ui.global::<GenerateState>()
                    .set_run_state("WorkbookSelected".into());
            }
        });
    }

    {
        let flow = Rc::clone(flow);
        let weak = ui.as_weak();
        let chosen = Rc::clone(&chosen);
        ui.global::<GenerateState>().on_confirm_generate(move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let generate = ui.global::<GenerateState>();
            // A successful retry must not keep showing a previous
            // refusal's message.
            generate.set_error_code("".into());

            // T6: the conflict dialog's answer rides in here. Consume it
            // before any guard so a refusal can never replay a stale
            // choice on the next press.
            let strategy_override = chosen.borrow_mut().take();

            // S3: without a configured output root the run refuses before
            // the state machine moves and before the engine runs — the
            // ValidationReady view shows the message next to the confirm
            // button, so configuring the root and retrying stays possible;
            // nothing is written (T6 owns the write). Replace is only the
            // interim strategy; T6 re-plans after the conflict dialog.
            if let Err(OutputError::RootMissing) = plan_today(
                generate.get_selected_country().as_str(),
                "limpia",
                OutputStrategy::Replace,
            ) {
                generate.set_error_code("OUTPUT_ROOT_MISSING".into());
                return;
            }

            let country_code = generate.get_selected_country().to_string();

            // T6/S4: ask before overwriting a same-day folder. The check
            // parks the run in ConflictState and returns without moving
            // the state machine or running the engine; the dialog's
            // answers re-enter this same callback with the recorded
            // strategy, and without a conflict the run uses Replace.
            let strategy = match strategy_override {
                Some(strategy) => strategy,
                None => {
                    if exists_today(country_code.as_str(), "limpia") {
                        let conflict = ui.global::<ConflictState>();
                        if let Ok(plan) =
                            plan_today(country_code.as_str(), "limpia", OutputStrategy::Replace)
                        {
                            conflict.set_path(plan.dir.to_string_lossy().to_string().into());
                        }
                        conflict.set_pending(true);
                        return;
                    }
                    OutputStrategy::Replace
                }
            };

            let (path, run_id) = {
                let mut state = flow.borrow_mut();
                let next = match transition(state.inspection, InspectionEvent::ValidGenerate) {
                    Ok(next) => next,
                    Err(_) => return,
                };
                state.inspection = next;
                let Some(path) = state.workbook.clone() else {
                    return;
                };
                state.run_counter += 1;
                let stem = path
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().to_string())
                    .unwrap_or_else(|| "workbook".to_string());
                (path, format!("{stem}-{}", state.run_counter))
            };

            generate.set_run_state("Generating".into());

            let country = match generate.get_selected_country().as_str() {
                "GT" => catalog_domain::Country::Gt,
                "HN" => catalog_domain::Country::Hn,
                _ => catalog_domain::Country::Ni,
            };
            let artifacts = if generate.get_include_artifacts() {
                Artifacts::Enabled
            } else {
                Artifacts::Disabled
            };

            // Optional image-verification cache (Stage 5 deferred item): an
            // empty field keeps the offline default, and an unreadable file
            // falls back to None with a note instead of failing the run.
            let cache_path = generate.get_selected_image_cache();
            let mut extra_notes: Vec<String> = Vec::new();
            let existence = if cache_path.is_empty() {
                None
            } else {
                match read_image_cache(std::path::Path::new(cache_path.as_str())) {
                    Ok(cache) => Some(catalog_application::engine::ImageExistence::from_cache(
                        cache,
                    )),
                    Err(error) => {
                        extra_notes.push(format!("image-cache=unreadable-fallback-none ({error})"));
                        None
                    }
                }
            };

            // S4: the Generate view's Internal/External picker applies to
            // this run only; the override is cleared as soon as it returns.
            let image_override = match generate.get_image_mode().as_str() {
                "external" => Some(catalog_countries::config::ImageMode::External),
                "internal" => Some(catalog_countries::config::ImageMode::Internal),
                _ => None,
            };
            catalog_countries::config::set_image_override(image_override);
            let run_result = GenerateCleanCatalog::run_with(
                &CalamineReader,
                catalog_countries::spec(country),
                &path,
                &run_id,
                artifacts,
                existence.as_ref(),
            );
            catalog_countries::config::set_image_override(None);
            let succeeded = match run_result {
                Ok(bundle) => {
                    generate.set_master_bytes(bundle.files[0].1.len() as i32);
                    generate.set_sales_bytes(bundle.files[1].1.len() as i32);
                    generate.set_artifact_count(bundle.artifacts.len() as i32);
                    let errors = bundle.findings.error_count();
                    let warnings = bundle.findings.warning_count();
                    let info = bundle.findings.findings.len() - errors - warnings;
                    generate.set_finding_error_count(errors as i32);
                    generate.set_finding_warning_count(warnings as i32);
                    generate.set_finding_info_count(info as i32);

                    // S2/S4: the run lands in today's planned folder; a
                    // write failure closes the machine like any other
                    // failure and surfaces in the result modal (S6).
                    match write_run_today(country_code.as_str(), strategy, &bundle) {
                        Ok((dir, names)) => {
                            // F3: the severity counts render once, in the
                            // modal's counts line — the summary carries
                            // the file count only.
                            let summary = format!("{} archivos", names.len());
                            generate.set_run_state("Completed".into());
                            // T8: the Result view's details — notes, finding
                            // codes and counts — reach the modal with the
                            // bundle; the Result view's populator is gone.
                            let mut notes: Vec<String> = bundle.manifest.notes.to_vec();
                            notes.extend_from_slice(&extra_notes);
                            let details = RunDetails {
                                notes,
                                finding_codes: bundle
                                    .findings
                                    .codes()
                                    .into_iter()
                                    .map(|code| code.to_string())
                                    .collect(),
                                errors,
                                warnings,
                                info,
                            };
                            push_run_result(&ui, true, &dir, names, &summary, "", details);
                            true
                        }
                        Err((error, dir)) => {
                            generate.set_run_state("Failed".into());
                            generate.set_error_code(error.to_string().into());
                            push_run_result(
                                &ui,
                                false,
                                &dir,
                                Vec::new(),
                                "",
                                &error.to_string(),
                                RunDetails::default(),
                            );
                            false
                        }
                    }
                }
                Err(error) => {
                    generate.set_run_state("Failed".into());
                    generate.set_error_code(error.code().into());
                    false
                }
            };
            // D7: close the machine so the next run can start again; an
            // invalid pair is swallowed, never a panic in a callback.
            let next = transition(
                flow.borrow().inspection,
                if succeeded {
                    InspectionEvent::GenerationSucceeded
                } else {
                    InspectionEvent::GenerationFailed
                },
            );
            let _ = next.map(|next| {
                flow.borrow_mut().inspection = next;
            });
        });
    }

    // S4: re-default the image picker when the country changes (internal
    // for a country without a configured url, external otherwise).
    {
        let weak = ui.as_weak();
        let generate = ui.global::<GenerateState>();
        generate.on_country_changed(move |country| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            push_image_defaults(&ui, country.as_str());
        });
    }
}

/// Registers the shared same-day-conflict dialog answers (T6/T7): one
/// dialog serves both flows — replace/keep-new record the strategy into
/// `chosen` and re-enter whichever run parked the dialog, cancel returns
/// it without writing. Moved out of [`register_generate_callbacks`] as-is
/// for G4: zero behavior change.
fn register_conflict_callbacks(
    ui: &MainWindow,
    flow: &Rc<RefCell<FlowState>>,
    chosen: &Rc<RefCell<Option<OutputStrategy>>>,
) {
    let chosen = Rc::clone(chosen);
    // T6/S4: the conflict dialog's three answers. Each is inert while an
    // operation is in flight or when no dialog is pending (the spec's
    // double-click risk); replace/keep-new record the strategy and
    // re-enter the waiting callback, so everything flows through its
    // single path. T7: one dialog serves both flows — the merge view
    // reports "Applying" only while its apply is parked in this dialog
    // (its machine has not moved yet), so the two can never be confused.
    fn resume(ui: &MainWindow) {
        if ui.global::<MergeState>().get_run_state() == "Applying" {
            ui.global::<MergeState>().invoke_apply();
        } else {
            ui.global::<GenerateState>().invoke_confirm_generate();
        }
    }
    {
        let weak = ui.as_weak();
        let chosen = Rc::clone(&chosen);
        ui.global::<ConflictState>().on_replace(move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let conflict = ui.global::<ConflictState>();
            if conflict.get_busy() || !conflict.get_pending() {
                return;
            }
            conflict.set_busy(true);
            conflict.set_pending(false);
            *chosen.borrow_mut() = Some(OutputStrategy::Replace);
            resume(&ui);
            conflict.set_busy(false);
        });
    }

    {
        let weak = ui.as_weak();
        let chosen = Rc::clone(&chosen);
        ui.global::<ConflictState>().on_keep_new(move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let conflict = ui.global::<ConflictState>();
            if conflict.get_busy() || !conflict.get_pending() {
                return;
            }
            conflict.set_busy(true);
            conflict.set_pending(false);
            *chosen.borrow_mut() = Some(OutputStrategy::New);
            resume(&ui);
            conflict.set_busy(false);
        });
    }

    {
        let weak = ui.as_weak();
        let flow = Rc::clone(flow);
        ui.global::<ConflictState>().on_cancel(move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let conflict = ui.global::<ConflictState>();
            if conflict.get_busy() || !conflict.get_pending() {
                return;
            }
            conflict.set_busy(true);
            conflict.set_pending(false);
            conflict.set_path("".into());
            // T7: a parked merge returns to the card its machine stage
            // shows — the review it left (or the Failed card it retried
            // from) — and nothing is written: its machine never moved
            // while the dialog was open.
            if ui.global::<MergeState>().get_run_state() == "Applying" {
                let run_state = match flow.borrow().merge_stage {
                    MergeStage::Failed => "Failed",
                    _ => "PreviewReady",
                };
                ui.global::<MergeState>().set_run_state(run_state.into());
            }
            conflict.set_busy(false);
        });
    }
}

/// Registers the shared run-result modal actions (T6/S6): reveal the
/// folder the run wrote with the OS file manager — or close; opening
/// without a successful write is a no-op. Moved out of
/// [`register_generate_callbacks`] as-is for G4: zero behavior change.
fn register_run_result_callbacks(ui: &MainWindow) {
    // T6/S6: the result modal reveals the folder the run wrote with the
    // OS file manager — or closes; opening without a successful write
    // is a no-op.
    {
        let weak = ui.as_weak();
        ui.global::<RunResultState>().on_open_folder(move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let state = ui.global::<RunResultState>();
            let path = state.get_path().to_string();
            if !state.get_ok() || path.is_empty() {
                return;
            }
            let _ = std::process::Command::new(open_folder_command())
                .arg(&path)
                .spawn();
        });
    }

    {
        let weak = ui.as_weak();
        ui.global::<RunResultState>().on_close(move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            ui.global::<RunResultState>().set_visible(false);
        });
    }
}

/// Lands the merge machine in `Failed` and surfaces `code` on the view —
/// the engine-run failure arm of the apply shares it. `Applying` is where
/// each arm starts: the engine arm completes the enter+fail pair in one
/// step (its entry validated the move without assigning it yet), the later
/// arms already moved the stage past the conflict check.
fn fail_merge_apply(ui: &MainWindow, flow: &Rc<RefCell<FlowState>>, code: &str) {
    flow.borrow_mut().merge_stage =
        merge_transition(MergeStage::Applying, MergeEvent::ApplyFailed).expect("legal");
    let merge = ui.global::<MergeState>();
    merge.set_run_state("Failed".into());
    merge.set_error_code(code.into());
}

/// The write-side failure arm of the apply (G4/S6): lands the Failed card
/// like [`fail_merge_apply`] and also opens the centered result modal with
/// `ok=false`, the attempted folder when the plan existed (`path` is empty
/// when planning itself failed, mirroring Generate's `write_run_today`) and
/// the error text — Generate already reports its write failures this way.
fn fail_merge_write(
    ui: &MainWindow,
    flow: &Rc<RefCell<FlowState>>,
    code: &str,
    path: &Path,
    error: &str,
) {
    fail_merge_apply(ui, flow, code);
    push_run_result(
        ui,
        false,
        path,
        Vec::new(),
        "",
        error,
        RunDetails::default(),
    );
}

fn register_merge_callbacks(
    ui: &MainWindow,
    flow: &Rc<RefCell<FlowState>>,
    chosen: &Rc<RefCell<Option<OutputStrategy>>>,
) {
    // Pick one explicit input path; inert while inspecting or applying.
    {
        let flow = Rc::clone(flow);
        let weak = ui.as_weak();
        ui.global::<MergeState>().on_select_input(move |key| {
            if !MERGE_FILE_KEYS.contains(&key.as_str()) {
                return;
            }
            let current = flow.borrow().merge_stage;
            let next = match merge_transition(current, MergeEvent::SelectInputs) {
                Ok(next) => next,
                Err(_) => return,
            };
            // Cancelling the dialog must not advance the state.
            let Some(path) = rfd::FileDialog::new()
                .add_filter("XML", &["xml"])
                .pick_file()
            else {
                return;
            };
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let merge = ui.global::<MergeState>();
            if !set_merge_input(&merge, key.as_str(), &path.to_string_lossy()) {
                return;
            }
            merge.set_error_code("".into());
            merge.set_run_state("InputsSelected".into());
            let mut flow = flow.borrow_mut();
            flow.merge_stage = next;
            if current == MergeStage::PreviewReady {
                clear_merge_review(&ui, &mut flow);
            }
        });
    }

    // Preview: read the inputs and collect the changeset.
    {
        let flow = Rc::clone(flow);
        let weak = ui.as_weak();
        ui.global::<MergeState>().on_start_inspection(move || {
            let current = flow.borrow().merge_stage;
            let next = match merge_transition(current, MergeEvent::StartInspection) {
                Ok(next) => next,
                Err(_) => return,
            };
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let merge = ui.global::<MergeState>();
            let inputs = merge_inputs_from(&merge);
            flow.borrow_mut().merge_stage = next;
            merge.set_run_state("Inspecting".into());
            merge.set_error_code("".into());

            match merge_preview_with_country(&XmlFileReader, &inputs) {
                Ok((changes, country)) => {
                    let prefix = merge_output_prefix(country);
                    merge.set_output_prefix(prefix.into());
                    let stage =
                        merge_transition(next, MergeEvent::InspectionFinished).expect("legal");
                    let mut flow = flow.borrow_mut();
                    flow.merge_stage = stage;
                    flow.merge_review = Some(MergeReview::new(changes));
                    refresh_merge_view(&ui, &flow);
                    merge.set_run_state("PreviewReady".into());
                }
                Err(error) => {
                    let stage =
                        merge_transition(next, MergeEvent::InspectionFailed).expect("legal");
                    let mut flow = flow.borrow_mut();
                    flow.merge_stage = stage;
                    clear_merge_review(&ui, &mut flow);
                    merge.set_run_state("Failed".into());
                    merge.set_error_code(error.code().into());
                }
            }
        });
    }

    // Global decisions act as the default for everything unresolved.
    {
        let flow = Rc::clone(flow);
        let weak = ui.as_weak();
        ui.global::<MergeState>().on_decide_global(move |action| {
            let Some(decision) = Decision::parse(action.as_str()) else {
                return;
            };
            let mut flow = flow.borrow_mut();
            if flow.merge_stage != MergeStage::PreviewReady {
                return;
            }
            let Some(review) = flow.merge_review.as_mut() else {
                return;
            };
            review.set_global(decision);
            let Some(ui) = weak.upgrade() else {
                return;
            };
            refresh_merge_view(&ui, &flow);
        });
    }

    // Entity decisions apply to the entity's unresolved children.
    {
        let flow = Rc::clone(flow);
        let weak = ui.as_weak();
        ui.global::<MergeState>()
            .on_decide_entity(move |entity_key, action| {
                let Some(decision) = Decision::parse(action.as_str()) else {
                    return;
                };
                let mut flow = flow.borrow_mut();
                if flow.merge_stage != MergeStage::PreviewReady {
                    return;
                }
                let Some(review) = flow.merge_review.as_mut() else {
                    return;
                };
                review.set_entity(entity_key.as_str(), decision);
                let Some(ui) = weak.upgrade() else {
                    return;
                };
                refresh_merge_view(&ui, &flow);
            });
    }

    // Attribute overrides beat the entity decision.
    {
        let flow = Rc::clone(flow);
        let weak = ui.as_weak();
        ui.global::<MergeState>()
            .on_decide_attribute(move |entity_key, attribute, action| {
                let Some(decision) = Decision::parse(action.as_str()) else {
                    return;
                };
                let mut flow = flow.borrow_mut();
                if flow.merge_stage != MergeStage::PreviewReady {
                    return;
                }
                let Some(review) = flow.merge_review.as_mut() else {
                    return;
                };
                review.set_attribute(entity_key.as_str(), attribute.as_str(), decision);
                let Some(ui) = weak.upgrade() else {
                    return;
                };
                refresh_merge_view(&ui, &flow);
            });
    }

    // The filter narrows the rows; the review keeps every decision.
    {
        let flow = Rc::clone(flow);
        let weak = ui.as_weak();
        ui.global::<MergeState>().on_set_filter(move |value| {
            flow.borrow_mut().merge_filter = ReviewFilter::parse(value.as_str());
            let Some(ui) = weak.upgrade() else {
                return;
            };
            ui.global::<MergeState>().set_filter(value);
            refresh_merge_view(&ui, &flow.borrow());
        });
    }

    // Apply: complete decisions and a configured route, then the engine,
    // the same-day conflict check, and one atomic write (T7/S2/S4).
    {
        let flow = Rc::clone(flow);
        let weak = ui.as_weak();
        let chosen = Rc::clone(chosen);
        ui.global::<MergeState>().on_apply(move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let merge = ui.global::<MergeState>();
            // The conflict dialog's answer rides in here. Consume it
            // before any guard so a refusal can never replay a stale
            // choice on the next press (same rule as Generate's confirm).
            let strategy_override = chosen.borrow_mut().take();

            // A parked conflict re-enters from the same stage it left:
            // the machine only steps into `Applying` once the run really
            // starts writing, so cancel can return to the review.
            let current = flow.borrow().merge_stage;
            let next = match merge_transition(current, MergeEvent::Apply) {
                Ok(next) => next,
                Err(_) => return,
            };
            // S1/S3: no manual date input. The run id takes today's local
            // date from the same clock source `plan_today` plans the folder
            // with, keeping its `merge-<YYYY-MM-DD>-<counter>` shape.
            let today = chrono::Local::now().format("%Y-%m-%d").to_string();
            // S3: without a configured output root nothing is written. The
            // pushed `output_root_ready` only refreshes at startup/pick/
            // clear, so the live config is re-read here: a root that was
            // configured and then deleted still refuses with the fixed
            // copy (README promises it for both flows). The check needs
            // no country, so it runs before the engine — nothing written,
            // the machine never moves.
            let root_missing = match catalog_countries::config::output_root() {
                Some(root) => !Path::new(&root).is_dir(),
                None => true,
            };
            if !merge.get_output_root_ready() || root_missing {
                merge.set_error_code("OUTPUT_ROOT_MISSING".into());
                return;
            }
            // Unresolved decisions never reach the emitter (exit-gate line 5).
            if !flow
                .borrow()
                .merge_review
                .as_ref()
                .is_some_and(|review| review.is_complete())
            {
                return;
            }
            let run_id = {
                let mut flow = flow.borrow_mut();
                flow.merge_counter += 1;
                format!("merge-{today}-{}", flow.merge_counter)
            };
            merge.set_run_state("Applying".into());
            merge.set_error_code("".into());

            // The engine runs before any output math: the country is only
            // known from the bundle, never guessed here (T7 ruling).
            let outcome = {
                let flow = flow.borrow();
                let review = flow.merge_review.as_ref().expect("checked above");
                let inputs = merge_inputs_from(&merge);
                merge_manual(&XmlFileReader, &inputs, &run_id, review)
            };
            let bundle = match outcome {
                Ok(bundle) => bundle,
                Err(error) => {
                    fail_merge_apply(&ui, &flow, error.code());
                    return;
                }
            };

            let country = bundle.manifest.country.code();

            // S4: ask before overwriting today's `<fecha>\<país>\merge`.
            // The check parks in ConflictState while the view stays in
            // "Applying"; the answers re-enter this callback with the
            // recorded strategy, and cancel returns to the review with
            // nothing written (the machine never moved).
            let strategy = match strategy_override {
                Some(strategy) => strategy,
                None => {
                    if exists_today(country, "merge") {
                        let conflict = ui.global::<ConflictState>();
                        if let Ok(plan) = plan_today(country, "merge", OutputStrategy::Replace) {
                            conflict.set_path(plan.dir.to_string_lossy().to_string().into());
                        }
                        conflict.set_pending(true);
                        return;
                    }
                    OutputStrategy::Replace
                }
            };

            // Past the conflict check the run commits to the write.
            flow.borrow_mut().merge_stage = next;

            let plan = match plan_today(country, "merge", strategy) {
                Ok(plan) => plan,
                Err(error) => {
                    let text = error.to_string();
                    fail_merge_write(&ui, &flow, &text, Path::new(""), &text);
                    return;
                }
            };
            // T3 ruling: `commit` refuses an existing target, so Replace
            // parks `<fecha>\<país>\merge` aside through the output_path
            // stash API (D1) and the emitter then stages `.merge.tmp`
            // beside it (pre-existing behavior); a failed write restores
            // the parked folder so the previous run stays intact.
            let stash = if strategy == OutputStrategy::Replace {
                match ReplaceStash::take(&plan.dir) {
                    Ok(stash) => stash,
                    Err(error) => {
                        let text = error.to_string();
                        fail_merge_write(&ui, &flow, &text, &plan.dir, &text);
                        return;
                    }
                }
            } else {
                None
            };
            match emit_merge_bundle(&bundle, &plan.date_dir.join(&plan.country), "merge") {
                Ok(run_dir) => {
                    // The emit committed: a discard that fails may only
                    // warn — the parked copy stays and the next take for
                    // this key sweeps it once its grace period expires,
                    // so the landed run must report success (FIX SOON).
                    let discard_warning = stash.and_then(|stash| stash.discard().err());
                    flow.borrow_mut().merge_stage =
                        merge_transition(MergeStage::Applying, MergeEvent::ApplySucceeded)
                            .expect("legal");
                    merge.set_run_state("Completed".into());
                    let files = merge_result_files(&bundle);
                    let summary = merge_result_summary(&bundle, files.len());
                    // T8: the Result view's merge details (its note and the
                    // zero counts it pushed) now reach the modal directly.
                    let mut notes = vec![format!("Salida: {}", run_dir.display())];
                    if let Some(discard_error) = discard_warning {
                        notes.push(format!(
                            "Aviso: no se pudo eliminar la corrida anterior ({discard_error}); \
                             se eliminará en una corrida posterior de este modo \
                             cuando tenga más de 10 minutos"
                        ));
                    }
                    let details = RunDetails {
                        notes,
                        ..RunDetails::default()
                    };
                    push_run_result(&ui, true, &run_dir, files, &summary, "", details);
                }
                Err(error) => {
                    let mut text = error.to_string();
                    if let Some(stash) = stash
                        && let Err(restore) = stash.restore()
                    {
                        text =
                            format!("{text}; no se pudo restaurar la corrida anterior: {restore}");
                    }
                    fail_merge_write(&ui, &flow, error.code(), &plan.dir, &text)
                }
            }
        });
    }

    // Cancel leaves the preview without applying anything.
    {
        let flow = Rc::clone(flow);
        let weak = ui.as_weak();
        ui.global::<MergeState>().on_cancel(move || {
            let next = match merge_transition(flow.borrow().merge_stage, MergeEvent::Cancel) {
                Ok(next) => next,
                Err(_) => return,
            };
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let mut flow = flow.borrow_mut();
            flow.merge_stage = next;
            clear_merge_review(&ui, &mut flow);
            ui.global::<MergeState>()
                .set_run_state("InputsSelected".into());
        });
    }

    // Restart: back to inputs with the same paths, review dropped.
    {
        let flow = Rc::clone(flow);
        let weak = ui.as_weak();
        ui.global::<MergeState>().on_restart(move || {
            let next = match merge_transition(flow.borrow().merge_stage, MergeEvent::SelectInputs) {
                Ok(next) => next,
                Err(_) => return,
            };
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let mut flow = flow.borrow_mut();
            flow.merge_stage = next;
            clear_merge_review(&ui, &mut flow);
            ui.global::<MergeState>()
                .set_run_state("InputsSelected".into());
        });
    }
}

/// Wires the deletion preview: two XML pickers, the calculate handler that
/// runs the S1/S2 engine in memory, and a cancel that resets the inputs.
/// Nothing in this flow writes a file.
fn register_deletion_callbacks(ui: &MainWindow) {
    // Pick the old export; cancelling the dialog changes nothing.
    {
        let weak = ui.as_weak();
        let deletion = ui.global::<DeletionState>();
        deletion.on_pick_old_export(move || {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("XML", &["xml"])
                .pick_file()
            else {
                return;
            };
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let deletion = ui.global::<DeletionState>();
            deletion.set_old_export(path.to_string_lossy().to_string().into());
            deletion.set_error_code("".into());
            clear_deletion_result(&deletion);
        });
    }

    // Pick the current sales document; same contract.
    {
        let weak = ui.as_weak();
        let deletion = ui.global::<DeletionState>();
        deletion.on_pick_current_sales(move || {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("XML", &["xml"])
                .pick_file()
            else {
                return;
            };
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let deletion = ui.global::<DeletionState>();
            deletion.set_current_sales(path.to_string_lossy().to_string().into());
            deletion.set_error_code("".into());
            clear_deletion_result(&deletion);
        });
    }

    // Calculate: read both documents through the port, run the engine, and
    // show the counts plus the country's output name. A refused guard
    // surfaces its message through `error_code`, never a panic.
    {
        let weak = ui.as_weak();
        let deletion = ui.global::<DeletionState>();
        deletion.on_calculate(move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let deletion = ui.global::<DeletionState>();
            let old_export = deletion.get_old_export().to_string();
            let current_sales = deletion.get_current_sales().to_string();
            if old_export.trim().is_empty() || current_sales.trim().is_empty() {
                clear_deletion_result(&deletion);
                deletion.set_error_code("MISSING_INPUT".into());
                return;
            }
            let old_node = match XmlFileReader.read(Path::new(&old_export)) {
                Ok(node) => node,
                Err(error) => {
                    clear_deletion_result(&deletion);
                    deletion.set_error_code(error.to_string().into());
                    return;
                }
            };
            let current_node = match XmlFileReader.read(Path::new(&current_sales)) {
                Ok(node) => node,
                Err(error) => {
                    clear_deletion_result(&deletion);
                    deletion.set_error_code(error.to_string().into());
                    return;
                }
            };
            let root = match build_deletion(&old_node, &current_node) {
                Ok(root) => root,
                Err(error) => {
                    clear_deletion_result(&deletion);
                    deletion.set_error_code(error.to_string().into());
                    return;
                }
            };
            let country = parse_country(deletion.get_selected_country().as_str());
            let categories = root
                .children
                .iter()
                .filter(|child| child.name == "category")
                .count();
            let assignments = root
                .children
                .iter()
                .filter(|child| child.name == "category-assignment")
                .count();
            let output =
                deletion_file_name(catalog_countries::effective_rules(country).output_prefix);
            deletion.set_category_count(categories as i32);
            deletion.set_assignment_count(assignments as i32);
            deletion.set_output_file(output.into());
            deletion.set_error_code("".into());
        });
    }

    // Cancel: back to empty inputs; the chosen country stays.
    {
        let weak = ui.as_weak();
        let deletion = ui.global::<DeletionState>();
        deletion.on_cancel(move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let deletion = ui.global::<DeletionState>();
            deletion.set_old_export("".into());
            deletion.set_current_sales("".into());
            deletion.set_error_code("".into());
            clear_deletion_result(&deletion);
        });
    }
}

/// Wires the catalog explorer: the master picker, the live search filter,
/// and the product selection that fills the detail panel. The parsed
/// products live in [`FlowState`]; the view only mirrors them.
fn register_catalog_callbacks(ui: &MainWindow, flow: &Rc<RefCell<FlowState>>) {
    // Pick a master document, parse it, and list its products.
    {
        let flow = Rc::clone(flow);
        let weak = ui.as_weak();
        let catalog = ui.global::<CatalogState>();
        catalog.on_pick_master(move || {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("XML", &["xml"])
                .pick_file()
            else {
                return;
            };
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let catalog = ui.global::<CatalogState>();
            catalog.set_selected_file(path.to_string_lossy().to_string().into());
            catalog.set_error_code("".into());
            clear_catalog_detail(&catalog);
            match XmlFileReader.read(&path) {
                Ok(root) => {
                    let products = collect_products(&root);
                    push_catalog_rows(&catalog, matching_products(&products, ""));
                    flow.borrow_mut().catalog = products;
                }
                Err(error) => {
                    flow.borrow_mut().catalog = Vec::new();
                    push_catalog_rows(&catalog, Vec::new());
                    catalog.set_error_code(error.to_string().into());
                }
            }
        });
    }

    // The search narrows the visible rows as the user types; the stored
    // products stay untouched.
    {
        let flow = Rc::clone(flow);
        let weak = ui.as_weak();
        let catalog = ui.global::<CatalogState>();
        catalog.on_set_search(move |query| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let catalog = ui.global::<CatalogState>();
            let flow = flow.borrow();
            let rows = matching_products(&flow.catalog, query.as_str());
            push_catalog_rows(&catalog, rows);
        });
    }

    // Selecting a product fills the detail panel from the parsed document;
    // an unknown id clears the panel instead of panicking.
    {
        let flow = Rc::clone(flow);
        let weak = ui.as_weak();
        let catalog = ui.global::<CatalogState>();
        catalog.on_select_product(move |id| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let catalog = ui.global::<CatalogState>();
            let flow = flow.borrow();
            let Some(product) = flow
                .catalog
                .iter()
                .find(|product| product.id == id.as_str())
            else {
                clear_catalog_detail(&catalog);
                return;
            };
            catalog.set_detail_id(product.id.clone().into());
            catalog.set_detail_label(product.label.clone().into());
            catalog.set_detail_assignments(string_list(product.assignments.iter().cloned()));
            catalog.set_detail_attributes(string_list(product.attributes.iter().cloned()));
            catalog.set_detail_raw_xml(product.raw_xml.clone().into());
            catalog.set_show_raw(false);
            catalog.set_error_code("".into());
        });
    }
}

/// Builds the desktop shell with its globals wired up.
/// Loads one country's effective rules (defaults + installed overlay) into
/// the Settings form.
fn load_settings_country(ui: &MainWindow, country: &str) {
    let rules = if country == "HN" {
        catalog_countries::effective_rules(catalog_domain::Country::Hn)
    } else {
        catalog_countries::effective_rules(catalog_domain::Country::Ni)
    };
    let settings = ui.global::<SettingsState>();
    settings.set_editing_country(country.into());
    settings.set_currency(rules.currency.into());
    settings.set_master_catalog(rules.master_catalog.into());
    settings.set_sales_catalog(rules.sales_catalog.into());
    settings.set_payment_term(rules.payment_term.into());
    settings.set_fixed_option_price(rules.fixed_option_price.into());
    settings.set_prln_price(rules.prln_price.into());
    settings.set_output_prefix(rules.output_prefix.into());
    settings.set_pricebook_list(rules.pricebook_list.into());
    settings.set_pricebook_sale(rules.pricebook_sale.into());
    settings.set_pricebook_list_suffix(rules.pricebook_list_suffix.into());
    settings.set_pricebook_sale_suffix(rules.pricebook_sale_suffix.into());
    settings.set_inventory_list(rules.inventory_list.into());
    settings.set_inventory_allocation(rules.inventory_allocation.unwrap_or("").into());
    settings.set_inventory_default_instock(rules.inventory_default_instock.into());
    settings.set_inventory_description(rules.inventory_description.into());
    settings.set_inventory_full_header(rules.inventory_full_header);
    settings.set_inventory_full_record(rules.inventory_full_record);
    settings.set_phone_pricing(rules.phone_pricing.unwrap_or("").into());
    settings.set_image_base_path(rules.image_base_path.into());
    settings.set_image_external_url(rules.image_external_url.unwrap_or("").into());
    settings.set_image_check_url(rules.image_check_url.unwrap_or("").into());
    // The output root is global, not per country: refresh it on every load
    // so the card always shows what the config file holds.
    settings.set_output_root(
        catalog_countries::config::output_root()
            .unwrap_or_default()
            .into(),
    );
    settings.set_status("".into());
    settings.set_status_error(false);
}

/// Settings view wiring: initial load, country switch/reload, and save the
/// edited country to `country-config.json`, installing the overlay so the
/// next project generates with the new values. The other country's stored
/// overrides are preserved as they are.
pub fn register_settings_callbacks(ui: &MainWindow) {
    load_settings_country(ui, "NI");

    {
        let weak = ui.as_weak();
        let settings = ui.global::<SettingsState>();
        settings.on_select_country(move |country| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            load_settings_country(&ui, country.as_str());
        });
    }

    {
        let weak = ui.as_weak();
        let settings = ui.global::<SettingsState>();
        settings.on_reload(move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let country = ui
                .global::<SettingsState>()
                .get_editing_country()
                .to_string();
            load_settings_country(&ui, &country);
        });
    }

    {
        let weak = ui.as_weak();
        let settings = ui.global::<SettingsState>();
        settings.on_save(move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let settings = ui.global::<SettingsState>();
            let country = settings.get_editing_country().to_string();

            let text = |value: slint::SharedString| Some(value.to_string());
            let optional = |value: slint::SharedString| {
                let value = value.to_string();
                if value.is_empty() {
                    Some(None)
                } else {
                    Some(Some(value))
                }
            };
            let overrides = catalog_countries::config::RuleOverrides {
                currency: text(settings.get_currency()),
                master_catalog: text(settings.get_master_catalog()),
                sales_catalog: text(settings.get_sales_catalog()),
                payment_term: text(settings.get_payment_term()),
                fixed_option_price: text(settings.get_fixed_option_price()),
                prln_price: text(settings.get_prln_price()),
                output_prefix: text(settings.get_output_prefix()),
                pricebook_list: text(settings.get_pricebook_list()),
                pricebook_sale: text(settings.get_pricebook_sale()),
                pricebook_list_suffix: text(settings.get_pricebook_list_suffix()),
                pricebook_sale_suffix: text(settings.get_pricebook_sale_suffix()),
                inventory_list: text(settings.get_inventory_list()),
                inventory_allocation: optional(settings.get_inventory_allocation()),
                inventory_default_instock: text(settings.get_inventory_default_instock()),
                inventory_description: text(settings.get_inventory_description()),
                inventory_full_header: Some(settings.get_inventory_full_header()),
                inventory_full_record: Some(settings.get_inventory_full_record()),
                phone_pricing: optional(settings.get_phone_pricing()),
                image_base_path: text(settings.get_image_base_path()),
                image_external_url: optional(settings.get_image_external_url()),
                image_check_url: optional(settings.get_image_check_url()),
            };

            let mut config = match catalog_countries::config::load_from_disk() {
                Ok(config) => config.unwrap_or_default(),
                Err(error) => {
                    // Never rebuild the document from a failed read: that
                    // would silently drop the other country's stored
                    // overrides while reporting success
                    // (R4-silent-config-wipe, corroborated by the refuter).
                    settings.set_status(
                        format!("Error: no se pudo leer country-config.json — {error}").into(),
                    );
                    settings.set_status_error(true);
                    return;
                }
            };
            if country == "HN" {
                config.hn = overrides;
            } else {
                config.ni = overrides;
            }

            match catalog_countries::config::save_to_disk(&config) {
                Ok(path) => {
                    catalog_countries::config::install(config);
                    // The saved values are live now: re-default the Generate
                    // image picker for the country that view is showing (S3
                    // "los flujos usan los valores vigentes" + S4 preselection
                    // — without this the next run would still emit the old
                    // location and External stays locked).
                    let generate_country = ui
                        .global::<GenerateState>()
                        .get_selected_country()
                        .to_string();
                    push_image_defaults(&ui, &generate_country);
                    settings.set_status(format!("Guardado en {}", path.display()).into());
                    settings.set_status_error(false);
                }
                Err(error) => {
                    settings.set_status(format!("Error: {error}").into());
                    settings.set_status_error(true);
                }
            }
        });
    }

    // The output root is global and live for the next run, so it is saved
    // the moment it is chosen (or cleared) — it never rides the per-country
    // "Guardar" button.
    {
        let weak = ui.as_weak();
        let settings = ui.global::<SettingsState>();
        settings.on_pick_output_root(move || {
            let Some(dir) = rfd::FileDialog::new().pick_folder() else {
                return;
            };
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let settings = ui.global::<SettingsState>();
            let path = dir.to_string_lossy().to_string();
            match catalog_countries::config::set_output_root(Some(path.clone())) {
                Ok(()) => {
                    settings.set_output_root(path.clone().into());
                    settings.set_status(format!("Carpeta de salida guardada: {path}").into());
                    settings.set_status_error(false);
                    // T7: the merge Apply gate reads the live route.
                    push_output_root(&ui);
                }
                Err(error) => {
                    settings.set_status(format!("Error: {error}").into());
                    settings.set_status_error(true);
                }
            }
        });
    }

    {
        let weak = ui.as_weak();
        let settings = ui.global::<SettingsState>();
        settings.on_clear_output_root(move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let settings = ui.global::<SettingsState>();
            match catalog_countries::config::set_output_root(None) {
                Ok(()) => {
                    settings.set_output_root("".into());
                    settings.set_status("Carpeta de salida quitada".into());
                    settings.set_status_error(false);
                    // T7: the merge Apply gate reads the live route.
                    push_output_root(&ui);
                }
                Err(error) => {
                    settings.set_status(format!("Error: {error}").into());
                    settings.set_status_error(true);
                }
            }
        });
    }
}

/// Pushes the image-location default for a country into the Generate view:
/// the country default is preselected and External only unlocks when the
/// country has a configured `image_external_url`.
fn push_image_defaults(ui: &MainWindow, country: &str) {
    let rules = if country == "HN" {
        catalog_countries::effective_rules(catalog_domain::Country::Hn)
    } else {
        catalog_countries::effective_rules(catalog_domain::Country::Ni)
    };
    let generate = ui.global::<GenerateState>();
    let external_available = rules.image_external_url.is_some();
    generate.set_image_external_available(external_available);
    generate.set_image_mode(
        if external_available {
            "external"
        } else {
            "internal"
        }
        .into(),
    );
}

/// Update view wiring (specs S1/S2/S7 of odd/tasks/app-auto-update.md):
/// exposes the running version, runs the release check and applies a
/// confirmed update. Every network step runs on its own thread and hops
/// back to the UI through `invoke_from_event_loop`, so the Slint thread
/// never blocks (spec S6).
pub fn register_update_callbacks(ui: &MainWindow) {
    let update = ui.global::<UpdateState>();
    update.set_current_version(env!("CARGO_PKG_VERSION").into());

    // Manual re-check from the Settings card.
    {
        let weak = ui.as_weak();
        update.on_check(move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            spawn_update_check(&ui, true);
        });
    }

    // "Actualizar ahora": download, verify and apply, then quit so the
    // installer or the replacement binary takes over.
    {
        let weak = ui.as_weak();
        update.on_apply(move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let state = ui.global::<UpdateState>();
            if state.get_busy() {
                return;
            }
            state.set_busy(true);
            state.set_status_error(false);
            state.set_status("Descargando y verificando la actualización…".into());
            let tag = state.get_latest_version().to_string();
            let weak = ui.as_weak();
            std::thread::spawn(move || {
                let outcome = run_update(&tag);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = weak.upgrade() else {
                        return;
                    };
                    let state = ui.global::<UpdateState>();
                    state.set_busy(false);
                    match outcome {
                        Ok(message) => {
                            state.set_status(message.into());
                            state.set_status_error(false);
                            // Only a flow that really takes over may close
                            // the app: the installed one waits for this
                            // process to exit before running the silent
                            // installer, while the archive target (spec S3)
                            // reveals the package and has to leave this
                            // status line readable.
                            if apply_restarts_app(install_target()) {
                                let _ = slint::quit_event_loop();
                            }
                        }
                        Err(error) => {
                            state.set_status(format!("Error: {error}").into());
                            state.set_status_error(true);
                        }
                    }
                });
            });
        });
    }
}

/// Spawns the release check. `announce` is false for the automatic startup
/// check: a network failure there stays silent (spec S1) instead of
/// alarming the user at every launch, while a manual check always reports.
fn spawn_update_check(ui: &MainWindow, announce: bool) {
    let state = ui.global::<UpdateState>();
    if state.get_busy() {
        return;
    }
    state.set_busy(true);
    if announce {
        state.set_status_error(false);
        state.set_status("Buscando actualizaciones…".into());
    }
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let outcome = check_for_update(env!("CARGO_PKG_VERSION"));
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let state = ui.global::<UpdateState>();
            state.set_busy(false);
            apply_check_outcome(&state, outcome, announce);
        });
    });
}

/// Writes a check outcome into the update state; on a finding the dialog
/// is re-armed even if the user had dismissed it before. `announce=false`
/// is the automatic startup check: it never writes the status line (S1),
/// but a failure there is persisted for the next startup (G2) instead of
/// being dropped with no signal; any answer clears a previously recorded
/// failure. A manual check (`announce=true`) reports inline exactly as
/// before and never persists.
pub fn apply_check_outcome(
    state: &UpdateState,
    outcome: Result<Option<String>, UpdateError>,
    announce: bool,
) {
    match outcome {
        Ok(Some(tag)) => {
            clear_check_failure();
            state.set_latest_version(tag.as_str().into());
            state.set_available(true);
            state.set_dismissed(false);
            if announce {
                state.set_status(format!("Nueva versión disponible: {tag}.").into());
                state.set_status_error(false);
            }
        }
        Ok(None) => {
            clear_check_failure();
            state.set_available(false);
            if announce {
                state.set_status(
                    format!(
                        "Estás en la última versión ({}).",
                        state.get_current_version()
                    )
                    .into(),
                );
                state.set_status_error(false);
            }
        }
        Err(error) => {
            if announce {
                state.set_status(format!("Error: {error}").into());
                state.set_status_error(true);
            } else {
                // The silent arm used to swallow the error here: a rate
                // limit on a shared NAT or a TLS interception killed the
                // update feature with zero signal. Record it so the next
                // startup shows it on the status line (G2).
                record_check_failure(&error);
            }
        }
    }
}

/// Surfaces the update failures earlier runs recorded in their temp
/// markers, on the status line the user reads at startup: a failed silent
/// install first (it is about the app's own update), otherwise the last
/// automatic check failure (G2). Each marker is consumed by its `take_*`,
/// so a failure is reported once and never replays; when the install
/// marker wins, the check marker stays for a later startup (or is cleared
/// by the first check that answers).
pub fn surface_recorded_update_failures(ui: &MainWindow) {
    let state = ui.global::<UpdateState>();
    if let Some(failure) = take_update_failure() {
        state.set_status(format!("La última actualización falló: {failure}").into());
        state.set_status_error(true);
        return;
    }
    if let Some(failure) = take_check_failure() {
        state.set_status(
            format!("La comprobación automática de actualizaciones falló: {failure}").into(),
        );
        state.set_status_error(true);
    }
}

pub fn ui() -> Result<MainWindow, slint::PlatformError> {
    let ui = MainWindow::new()?;
    ui.global::<Motion>()
        .set_enabled(platform::animations_enabled());
    // Runtime country configuration: install a saved overlay before the
    // Settings form reads effective rules. A file that exists but cannot
    // be parsed is surfaced in the form after registration — never silently
    // ignored (that silence is what let a later save wipe stored overrides).
    let config_error = match catalog_countries::config::load_from_disk() {
        Ok(Some(config)) => {
            catalog_countries::config::install(config);
            String::new()
        }
        Ok(None) => String::new(),
        Err(error) => error,
    };
    let flow = Rc::new(RefCell::new(FlowState::new()));
    // T6/T7: the strategy the conflict dialog chose. Both flows consume
    // it on re-entry through their single waiting callback, so a refusal
    // can never replay a stale choice.
    let chosen: Rc<RefCell<Option<OutputStrategy>>> = Rc::new(RefCell::new(None));
    register_generate_callbacks(&ui, &flow, &chosen);
    register_conflict_callbacks(&ui, &flow, &chosen);
    register_run_result_callbacks(&ui);
    register_merge_callbacks(&ui, &flow, &chosen);
    register_deletion_callbacks(&ui);
    register_catalog_callbacks(&ui, &flow);
    register_settings_callbacks(&ui);
    register_update_callbacks(&ui);
    // Registration clears the status; re-apply a rejected config signal last
    // so the form shows it on first paint.
    if !config_error.is_empty() {
        let settings = ui.global::<SettingsState>();
        settings.set_status(format!("Error: country-config.json ilegible — {config_error}").into());
        settings.set_status_error(true);
    }
    push_image_defaults(&ui, "NI");
    // S2/S3: seed the pre-inspection prefix placeholder at view load; a
    // preview then derives the real prefix from the inputs' country and
    // re-picking/clearing the output root never resets it.
    ui.global::<MergeState>()
        .set_output_prefix(initial_merge_output_prefix().into());
    // T7/S3: the merge view's Apply gate and Resumen read the configured
    // route from the first paint.
    push_output_root(&ui);
    Ok(ui)
}

/// Builds and runs the event loop, arming the stale-binary cleanup and
/// the automatic update check for shortly after the first paint (specs
/// S1 and S6).
pub fn run() -> Result<(), slint::PlatformError> {
    let ui = ui()?;
    // A silent install that failed — or an automatic check that failed —
    // wrote a marker before the previous process exited: report it once,
    // on the surface the user reads.
    surface_recorded_update_failures(&ui);
    // A portable swap leaves the previous binary behind; drop it once the
    // window is up and healthy: the timer fires from the event loop after
    // the first paint, records that health, and only then lets the
    // cleanup consume the marker — a new version that dies before painting
    // never reaches either call and keeps `.old.exe` for manual recovery
    // (G3). The retry loop can sleep on a locked file, so it must never
    // run synchronously before the first paint (E4).
    slint::Timer::single_shot(std::time::Duration::from_millis(400), || {
        record_startup_health();
        cleanup_stale_update();
    });
    let weak = ui.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(400), move || {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        spawn_update_check(&ui, false);
    });
    ui.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// R2-ni-placeholder-unpinned: the pre-inspection placeholder must be
    /// NI's clean-generation rules prefix (`NI-cargaX`), matching the view's
    /// default country toggle — the same value `merge_output_prefix`
    /// derives for `Country::Ni`, never a neutral or other-country string.
    #[test]
    fn the_initial_merge_prefix_pins_the_ni_placeholder_value() {
        assert_eq!(
            initial_merge_output_prefix(),
            merge_output_prefix(catalog_domain::Country::Ni),
            "the placeholder must be the NI rules prefix"
        );
        assert_eq!(
            initial_merge_output_prefix(),
            "NI-cargaX",
            "the placeholder value must stay NI-cargaX"
        );
    }
}
