#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

use catalog::{filter_catalog, synthetic_catalog};
use generate::{clamp_selected, xlsx_filter};
use merge::{
    MergeChange, MergeDecision, apply_attribute_action, apply_entity_action, apply_global_action,
    can_finalize, counters,
};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use state::{RunEvent, RunState, View, transition};
use std::{cell::RefCell, rc::Rc};

pub mod catalog;
pub mod generate;
pub mod merge;
pub mod platform;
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

        if let Some(path) = selection
            && let Some(ui) = weak.upgrade()
        {
            let state = ui.global::<GenerateState>();
            state.set_selected_workbook(path.to_string_lossy().into_owned().into());
            state.set_run_state("Inspecting".into());
            state.set_summary_tabs(0);
            state.set_summary_products(0);
            state.set_summary_warnings(0);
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

fn merge_change(entity: &str, attribute: &str, old_value: &str, new_value: &str) -> MergeChange {
    MergeChange {
        entity: entity.to_string(),
        attribute: attribute.to_string(),
        old_value: old_value.to_string(),
        new_value: new_value.to_string(),
        decision: MergeDecision::Pending,
        overridden: false,
    }
}

fn synthetic_merge_changes() -> Vec<MergeChange> {
    vec![
        merge_change("product-100", "price", "100.00", "120.00"),
        merge_change("product-100", "brand", "Legacy", "Makrozai"),
        merge_change("product-101", "online-flag", "false", "true"),
        merge_change("category-home", "display-name", "Inicio", "Home"),
        merge_change("category-home", "showInMenu", "false", "true"),
        merge_change("category-home", "seo-description", "", "Catálogo principal"),
    ]
}

fn decision_value(decision: MergeDecision) -> i32 {
    match decision {
        MergeDecision::Pending => 0,
        MergeDecision::Approved => 1,
        MergeDecision::Rejected => 2,
    }
}

fn sync_merge_state(ui: &MainWindow, changes: &[MergeChange]) {
    let model = VecModel::default();
    for change in changes {
        model.push(MergeChangeRow {
            entity: change.entity.clone().into(),
            attribute: change.attribute.clone().into(),
            old_value: change.old_value.clone().into(),
            new_value: change.new_value.clone().into(),
            decision: decision_value(change.decision),
            overridden: change.overridden,
        });
    }

    let (pending, approved, rejected, overridden) = counters(changes);
    let state = ui.global::<MergeReviewState>();
    state.set_changes(ModelRc::new(model));
    state.set_pending(pending as i32);
    state.set_approved(approved as i32);
    state.set_rejected(rejected as i32);
    state.set_overridden(overridden as i32);
    state.set_finalized(false);
}

fn register_merge_callbacks(ui: &MainWindow, changes: &Rc<RefCell<Vec<MergeChange>>>) {
    let shared = Rc::clone(changes);
    let weak = ui.as_weak();
    ui.global::<MergeReviewState>()
        .on_global_approve(move |approve| {
            let snapshot = {
                let mut changes = shared.borrow_mut();
                apply_global_action(&mut changes, approve);
                changes.clone()
            };
            if let Some(ui) = weak.upgrade() {
                sync_merge_state(&ui, &snapshot);
            }
        });

    let shared = Rc::clone(changes);
    let weak = ui.as_weak();
    ui.global::<MergeReviewState>()
        .on_entity_approve(move |entity, approve| {
            let snapshot = {
                let mut changes = shared.borrow_mut();
                apply_entity_action(&mut changes, entity.as_str(), approve);
                changes.clone()
            };
            if let Some(ui) = weak.upgrade() {
                sync_merge_state(&ui, &snapshot);
            }
        });

    let shared = Rc::clone(changes);
    let weak = ui.as_weak();
    ui.global::<MergeReviewState>()
        .on_attribute_approve(move |index, approve| {
            let snapshot = {
                let mut changes = shared.borrow_mut();
                if let Some(change) = changes.get_mut(index as usize) {
                    apply_attribute_action(change, approve);
                }
                changes.clone()
            };
            if let Some(ui) = weak.upgrade() {
                sync_merge_state(&ui, &snapshot);
            }
        });

    let shared = Rc::clone(changes);
    let weak = ui.as_weak();
    ui.global::<MergeReviewState>().on_finalize(move || {
        let allowed = can_finalize(&shared.borrow());
        if let Some(ui) = weak.upgrade() {
            let snapshot = shared.borrow().clone();
            sync_merge_state(&ui, &snapshot);
            if allowed {
                ui.global::<MergeReviewState>().set_finalized(true);
            }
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

    let merge_changes = Rc::new(RefCell::new(synthetic_merge_changes()));
    sync_merge_state(&ui, &merge_changes.borrow());
    register_merge_callbacks(&ui, &merge_changes);

    ui.global::<Motion>()
        .set_enabled(platform::animations_enabled());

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
