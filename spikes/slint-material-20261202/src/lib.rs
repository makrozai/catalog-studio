#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

use slint::ComponentHandle;
use state::View;

pub mod state;

slint::include_modules!();

fn ui() -> MainWindow {
    let ui = MainWindow::new().unwrap();
    ui.global::<Navigation>()
        .set_current_view(View::Generate.as_str().into());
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
