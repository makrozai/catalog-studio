//! Regression coverage for the Settings save path (S3/S4 of
//! odd/tasks/desktop-ui-config.md) plus the review correction for
//! `R4-silent-config-wipe`: a `country-config.json` that exists but cannot
//! be parsed must be surfaced at startup and never silently replaced.
//!
//! NOTE: both on-disk scenarios share the fixed `country-config.json` name
//! next to the test binary, so they live in ONE sequential test — separate
//! functions or binaries would race each other's file.

use catalog_countries::config::{set_image_override, uninstall};
use catalog_countries::effective_rules;
use catalog_domain::Country;
use catalog_studio::{GenerateState, SettingsState};
use slint::ComponentHandle;

#[test]
fn saving_config_refreshes_the_picker_and_a_corrupt_file_is_never_replaced() {
    uninstall();
    set_image_override(None);
    let cfg = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join("country-config.json");
    std::fs::remove_file(&cfg).ok();

    // --- Clean save: the picker must re-default immediately (S3/S4). ---
    {
        let ui = catalog_studio::ui().expect("window constructs");
        let generate = ui.global::<GenerateState>();
        let settings = ui.global::<SettingsState>();
        settings.set_editing_country("NI".into());
        settings.set_image_external_url("https://cdn.test/ni/".into());
        settings.invoke_save();
        assert!(
            settings.get_status().to_string().starts_with("Guardado en"),
            "save must succeed, got: {}",
            settings.get_status()
        );
        assert_eq!(
            effective_rules(Country::Ni).image_external_url,
            Some("https://cdn.test/ni/"),
            "the overlay must carry the saved url"
        );
        assert!(
            generate.get_image_external_available(),
            "picker must unlock after save"
        );
        assert_eq!(
            generate.get_image_mode().to_string(),
            "external",
            "picker must re-default after save"
        );
    }

    // --- Corrupt file: surfaced at startup, save refuses, bytes intact. ---
    std::fs::write(&cfg, "{ not json").unwrap();
    {
        let ui = catalog_studio::ui().expect("window constructs");
        let settings = ui.global::<SettingsState>();
        assert!(
            settings.get_status_error(),
            "startup must flag the unreadable config"
        );
        assert!(
            settings.get_status().to_string().contains("Error"),
            "startup status must explain the rejection, got: {}",
            settings.get_status()
        );

        settings.set_editing_country("NI".into());
        settings.set_currency("XCO".into());
        settings.invoke_save();
        assert!(
            settings.get_status().to_string().starts_with("Error"),
            "save must refuse a corrupt config, got: {}",
            settings.get_status()
        );
        assert_eq!(
            std::fs::read_to_string(&cfg).unwrap(),
            "{ not json",
            "the corrupt file must stay byte-identical"
        );
    }

    uninstall();
    std::fs::remove_file(&cfg).ok();
}
