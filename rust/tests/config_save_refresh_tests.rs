//! Regression probe for the desktop-ui-config blocker: saving an
//! `image_external_url` from the Settings view must reach the Generate
//! picker immediately (S3 "los flujos usan los valores vigentes" + S4
//! country-default preselection), not only after re-selecting the country.

use catalog_countries::config::{set_image_override, uninstall};
use catalog_countries::effective_rules;
use catalog_domain::Country;
use catalog_studio::{GenerateState, SettingsState};
use slint::ComponentHandle;

#[test]
fn saving_an_external_url_reaches_the_generate_picker() {
    uninstall();
    set_image_override(None);
    let cfg = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join("country-config.json");
    std::fs::remove_file(&cfg).ok();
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
    // S3 "los flujos usan los valores vigentes" + S4 default preselected:
    assert!(
        generate.get_image_external_available(),
        "picker must unlock after save"
    );
    assert_eq!(
        generate.get_image_mode().to_string(),
        "external",
        "picker must re-default after save"
    );
    uninstall();
    std::fs::remove_file(&cfg).ok();
}
