#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

use catalog::{filter_catalog, synthetic_catalog};
use generate::{clamp_selected, xlsx_filter};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use state::{transition, RunEvent, RunState, View};

pub mod catalog;
pub mod generate;
pub mod state;

slint::include_modules!();

fn run_state_from_label(value: &str) -> Option<RunState> {
    match value {
        "Idle" => Some(RunState::Idle),
        "Inspecting" => Some(RunState::Inspecting),
        "ValidationReady" => Some(RunState::ValidationReady),
        "Generating" => Some(RunState::Generating),
        "Completed" => Some(RunState::Completed),
        "Failed" => Some(RunState::Failed),
        _ => None,
    }
}

fn run_state_label(state: RunState) -> &'static str {
    match state {
        RunState::Idle => "Idle",
        RunState::Inspecting => "Inspecting",
        RunState::ValidationReady => "ValidationReady",
        RunState::Generating => "Generating",
        RunState::Completed => "Completed",
        RunState::Failed => "Failed",
    }
}

fn register_generate_callbacks(ui: &MainWindow) {
    let (filter_name, filter_extensions) = xlsx_filter();
    let weak = ui.as_weak();
    ui.global::<GenerateState>().on_select_workbook(move || {
        let selection = rfd::FileDialog::new()
            .add_filter(filter_name, filter_extensions)
            .pick_file();

        if let Some(path) = selection {
            if let Some(ui) = weak.upgrade() {
                let state = ui.global::<GenerateState>();
                state.set_selected_workbook(path.to_string_lossy().into_owned().into());
                state.set_run_state("Inspecting".into());
                state.set_summary_tabs(0);
                state.set_summary_products(0);
                state.set_summary_warnings(0);
            }
        }
    });

    let weak = ui.as_weak();
    ui.global::<GenerateState>().on_cancel_run(move || {
        let next = weak.upgrade().and_then(|ui| {
            let state = ui.global::<GenerateState>();
            let current = run_state_from_label(state.get_run_state().as_str())?;
            transition(current, RunEvent::Cancel).ok()
        });

        if let (Some(ui), Some(next)) = (weak.upgrade(), next) {
            let state = ui.global::<GenerateState>();
            state.set_run_state(run_state_label(next).into());
            state.set_selected_workbook("".into());
            state.set_summary_tabs(0);
            state.set_summary_products(0);
            state.set_summary_warnings(0);
        }
    });

    let weak = ui.as_weak();
    ui.global::<GenerateState>().on_confirm_run(move || {
        let next = weak.upgrade().and_then(|ui| {
            let state = ui.global::<GenerateState>();
            let current = run_state_from_label(state.get_run_state().as_str())?;
            transition(current, RunEvent::ConfirmGenerate).ok()
        });

        if let (Some(ui), Some(next)) = (weak.upgrade(), next) {
            ui.global::<GenerateState>()
                .set_run_state(run_state_label(next).into());
        }
    });
}

fn ui() -> MainWindow {
    let ui = MainWindow::new().unwrap();
    ui.global::<Navigation>()
        .set_current_view(View::Generate.as_str().into());

    let catalog_model = synthetic_catalog(2000);
    let all_rows: Vec<CatalogRow> = (0..catalog_model.row_count())
        .map(|index| catalog_model.row_data(index).unwrap())
        .collect();
    ui.set_catalog_count(catalog_model.row_count() as i32);
    ui.set_catalog(ModelRc::new(catalog_model));

    let weak = ui.as_weak();
    ui.on_filter_catalog(move |query| {
        if let Some(ui) = weak.upgrade() {
            let filtered = filter_catalog(&all_rows, query.as_str());
            let count = filtered.len();
            let model = VecModel::default();
            for row in filtered {
                model.push(row);
            }

            ui.set_catalog_count(count as i32);
            ui.set_catalog(ModelRc::new(model));
            ui.set_selected_row(clamp_selected(0, count) as i32);
        }
    });

    register_generate_callbacks(&ui);
    ui
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen(start))]
pub fn main() {
    let ui = ui();
    ui.run().unwrap();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android_app: slint::android::AndroidApp) {
    slint::android::init(android_app).unwrap();
    let ui = ui();
    MaterialWindowAdapter::get(&ui).set_disable_hover(true);
    ui.run().unwrap();
}

#[cfg(test)]
mod tests {
    use super::MainWindow;
    use std::path::Path;

    #[test]
    fn branded_shell_assets_exist_and_about_state_is_exposed() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        for relative in [
            "assets/brand/Recurso 14.svg",
            "assets/fonts/Outfit.ttf",
            "assets/fonts/WorkSans.ttf",
            "assets/fonts/JetBrainsMono.ttf",
            "assets/fonts/OFL-Outfit.txt",
            "assets/fonts/OFL-WorkSans.txt",
            "assets/fonts/OFL-JetBrainsMono.txt",
        ] {
            let path = root.join(relative);
            assert!(path.is_file(), "missing asset: {relative}");
            assert!(
                path.metadata().expect("asset metadata").len() > 0,
                "empty asset: {relative}"
            );
        }

        let ui = MainWindow::new().expect("create branded shell");
        ui.set_show_about(true);
        assert!(ui.get_show_about());
    }
}
