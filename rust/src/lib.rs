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

/// Builds the desktop shell with its globals wired up.
pub fn ui() -> Result<MainWindow, slint::PlatformError> {
    let ui = MainWindow::new()?;
    ui.global::<Motion>()
        .set_enabled(platform::animations_enabled());
    Ok(ui)
}

/// Builds and runs the event loop. Tasks 3-5 register the flow callbacks
/// inside `ui()`; today it shows the branded window with navigation and About.
pub fn run() -> Result<(), slint::PlatformError> {
    ui()?.run()
}
