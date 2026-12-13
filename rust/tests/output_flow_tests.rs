//! Output-flow coverage for the "carpeta de salida" feature (T5 of
//! odd/tasks/output-path.md, S3): `plan_today`/`exists_today` resolve
//! `<root>\<YYYY-MM-DD>\<país>\<modo>` from the configured root and refuse
//! with `RootMissing` when no root is configured.
//!
//! NOTE: the config overlay is process-global, so both tests share one
//! lock (pattern of `config.rs` and `desktop_ui_config_probe.rs`); they
//! only touch the in-memory overlay, never the shared config file.

use std::sync::Mutex;

use catalog_countries::config::{CountryConfig, install, uninstall};
use catalog_infrastructure::{OutputError, OutputStrategy};

static LOCK: Mutex<()> = Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

#[test]
fn plan_today_reports_a_missing_root() {
    let _guard = lock();
    // An installed document without `output_root` is the deterministic
    // "no root" state: `output_root()` reads the overlay and must not
    // fall through to any config file on disk.
    install(CountryConfig::default());

    let error = catalog_studio::plan_today("NI", "limpia", OutputStrategy::Replace)
        .expect_err("without a configured root there is no plan");
    assert_eq!(error, OutputError::RootMissing);
    assert!(
        !catalog_studio::exists_today("NI", "limpia"),
        "exists_today must be false when no root is configured"
    );

    uninstall();
}

#[test]
fn plan_today_uses_the_configured_root() {
    let _guard = lock();
    let root = std::env::temp_dir().join(format!("output-flow-today-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("temp root must be creatable");
    install(CountryConfig {
        output_root: Some(root.to_string_lossy().to_string()),
        ..CountryConfig::default()
    });

    let date = today();
    let plan = catalog_studio::plan_today("NI", "limpia", OutputStrategy::Replace)
        .expect("a configured root must plan today's folder");
    assert_eq!(plan.dir, root.join(&date).join("NI").join("limpia"));
    assert_eq!(plan.date_dir, root.join(&date));
    assert_eq!(plan.country, "NI");
    assert!(
        !plan.date_dir.exists(),
        "plan must be side-effect free: nothing is created before the write"
    );

    // The conflict check T6 consumes: the mode folder does not exist yet...
    assert!(!catalog_studio::exists_today("NI", "limpia"));
    // ...and reports true once the key folder is taken.
    std::fs::create_dir_all(&plan.dir).unwrap();
    assert!(catalog_studio::exists_today("NI", "limpia"));
    assert!(!catalog_studio::exists_today("NI", "merge"));
    assert!(!catalog_studio::exists_today("HN", "limpia"));

    uninstall();
    let _ = std::fs::remove_dir_all(&root);
}
