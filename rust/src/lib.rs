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
