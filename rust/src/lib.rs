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

/// Builds and runs the desktop shell. Tasks 2-5 extend `ui()` with globals
/// and callbacks; today it simply shows the branded window.
pub fn run() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    ui.run()
}
