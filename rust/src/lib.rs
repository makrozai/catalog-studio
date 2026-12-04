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

use catalog_application::{
    Artifacts, CleanBundle, GenerateCleanCatalog, InspectWorkbook, InspectionEvent,
    InspectionState, ProgressEvent, transition,
};
use catalog_infrastructure::CalamineReader;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{cell::RefCell, path::PathBuf, rc::Rc};

/// UI-side flow state: the state machine position plus the chosen workbook.
struct FlowState {
    inspection: InspectionState,
    workbook: Option<PathBuf>,
    run_counter: u32,
}

impl FlowState {
    fn new() -> Self {
        Self {
            inspection: InspectionState::CountrySelected,
            workbook: None,
            run_counter: 0,
        }
    }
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

/// Copies a finished bundle into the result screen. Every value shown there
/// comes from the bundle; nothing is derived or invented here.
fn push_result(ui: &MainWindow, bundle: &CleanBundle) {
    let state = ui.global::<ResultState>();
    state.set_run_id(bundle.manifest.run_id.clone().into());
    state.set_country(bundle.manifest.country.code().into());
    state.set_flow(bundle.manifest.flow.clone().into());
    state.set_created_at(bundle.manifest.created_at.clone().into());
    state.set_catalog_files(string_list(
        bundle.files.iter().map(|(name, _)| name.clone()),
    ));
    state.set_artifact_files(string_list(
        bundle.artifacts.iter().map(|(name, _)| name.clone()),
    ));
    state.set_notes(string_list(bundle.manifest.notes.iter().cloned()));

    let errors = bundle.findings.error_count();
    let warnings = bundle.findings.warning_count();
    state.set_error_count(errors as i32);
    state.set_warning_count(warnings as i32);
    state.set_info_count((bundle.findings.findings.len() - errors - warnings) as i32);
    state.set_finding_codes(string_list(
        bundle
            .findings
            .codes()
            .into_iter()
            .map(|code| code.to_string()),
    ));
}

fn register_generate_callbacks(
    ui: &MainWindow,
    flow: &Rc<RefCell<FlowState>>,
    result: &Rc<RefCell<Option<CleanBundle>>>,
) {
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
        let result = Rc::clone(result);
        ui.global::<GenerateState>().on_confirm_generate(move || {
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

            let Some(ui) = weak.upgrade() else {
                return;
            };
            let generate = ui.global::<GenerateState>();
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

            match GenerateCleanCatalog::run_with(
                &CalamineReader,
                catalog_countries::spec(country),
                &path,
                &run_id,
                artifacts,
            ) {
                Ok(bundle) => {
                    generate.set_master_bytes(bundle.files[0].1.len() as i32);
                    generate.set_sales_bytes(bundle.files[1].1.len() as i32);
                    generate.set_artifact_count(bundle.artifacts.len() as i32);
                    let errors = bundle.findings.error_count();
                    let warnings = bundle.findings.warning_count();
                    generate.set_finding_error_count(errors as i32);
                    generate.set_finding_warning_count(warnings as i32);
                    generate.set_finding_info_count(
                        (bundle.findings.findings.len() - errors - warnings) as i32,
                    );
                    generate.set_run_state("Completed".into());
                    push_result(&ui, &bundle);
                    *result.borrow_mut() = Some(bundle);
                }
                Err(error) => {
                    generate.set_run_state("Failed".into());
                    generate.set_error_code(error.code().into());
                }
            }
        });
    }
}

/// Builds the desktop shell with its globals wired up.
pub fn ui() -> Result<MainWindow, slint::PlatformError> {
    let ui = MainWindow::new()?;
    ui.global::<Motion>()
        .set_enabled(platform::animations_enabled());
    register_generate_callbacks(
        &ui,
        &Rc::new(RefCell::new(FlowState::new())),
        &Rc::new(RefCell::new(None)),
    );
    Ok(ui)
}

/// Builds and runs the event loop. Tasks 4-5 add the result screen wiring.
pub fn run() -> Result<(), slint::PlatformError> {
    ui()?.run()
}
