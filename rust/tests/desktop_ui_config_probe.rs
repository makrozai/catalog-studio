//! Independent verifier probes for odd/tasks/desktop-ui-config.md (S2/S3/S4).
//! Adopted from the independent verifier's scratch probes during the
//! desktop-ui-config review; kept as durable contract coverage.
use std::path::PathBuf;
use std::sync::Mutex;

use catalog_countries::config::{
    CountryConfig, ImageMode, RuleOverrides, config_file_candidates, install, load_from_path,
    save_to_path, set_image_override, uninstall,
};
use catalog_countries::{effective_rules, rules_for};
use catalog_domain::Country;

static LOCK: Mutex<()> = Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

fn ui(name: &str) -> String {
    std::fs::read_to_string(format!("{}/ui/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

// ---- S3: rules_for contract stays byte-identical when no overlay exists ----

#[test]
fn s3_defaults_stay_pointer_identical_without_any_overlay() {
    let _g = lock();
    uninstall();
    set_image_override(None);
    assert!(std::ptr::eq(
        effective_rules(Country::Ni),
        rules_for(Country::Ni)
    ));
    assert!(std::ptr::eq(
        effective_rules(Country::Hn),
        rules_for(Country::Hn)
    ));
    // values the suites depend on
    assert_eq!(rules_for(Country::Ni).output_prefix, "NI-cargaX");
    assert_eq!(rules_for(Country::Hn).output_prefix, "HN-cargaX");
    uninstall();
}

// ---- S3: tri-state (absent = keep, null = clear, value = replace) ----

#[test]
fn s3_tri_state_absent_keeps_null_clears_value_replaces_and_roundtrips() {
    let _g = lock();
    uninstall();
    let dir = std::env::temp_dir().join(format!("verifier-tri-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("country-config.json");

    // Raw document: HN null-clears image_external_url, replaces phone_pricing,
    // leaves inventory_allocation absent (must keep HN's "1000" default).
    std::fs::write(
        &path,
        "{\"ni\":{},\"hn\":{\"image_external_url\":null,\"phone_pricing\":\"custom\"}}\n",
    )
    .unwrap();
    let loaded = load_from_path(&path).unwrap();
    install(loaded);
    let hn = effective_rules(Country::Hn);
    assert_eq!(hn.image_external_url, None, "null must CLEAR the url");
    assert_eq!(hn.phone_pricing, Some("custom"), "value must REPLACE");
    assert_eq!(
        hn.inventory_allocation,
        Some("1000"),
        "absent must KEEP the embedded default"
    );
    assert_eq!(hn.currency, "HNL", "untouched field keeps its default");
    let ni = effective_rules(Country::Ni);
    assert_eq!(ni.image_external_url, None, "other country keeps defaults");
    uninstall();

    // Round-trip: a clear survives save -> load (the Option<Option<T>> trap).
    let original = CountryConfig {
        ni: RuleOverrides::default(),
        hn: RuleOverrides {
            image_external_url: Some(None),
            inventory_allocation: Some(None),
            ..RuleOverrides::default()
        },
        ..CountryConfig::default()
    };
    save_to_path(&original, &path).unwrap();
    let raw = std::fs::read_to_string(&path).unwrap();
    assert!(
        raw.contains("\"image_external_url\": null"),
        "clear must serialize as null, got:\n{raw}"
    );
    let reloaded = load_from_path(&path).unwrap();
    assert_eq!(reloaded, original, "save/load must roundtrip the clear");
    install(reloaded);
    assert_eq!(effective_rules(Country::Hn).image_external_url, None);
    uninstall();
    std::fs::remove_dir_all(&dir).ok();
}

// ---- S3: malformed config is rejected, never silently half-applied ----

#[test]
fn s3_malformed_config_is_an_error_and_the_file_is_never_touched() {
    let _g = lock();
    let dir = std::env::temp_dir().join(format!("verifier-bad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("country-config.json");
    for bad in ["{ not json", "", "{\"ni\":\"x\"}"] {
        std::fs::write(&path, bad).unwrap();
        let before = std::fs::read(&path).unwrap();
        let err = load_from_path(&path);
        assert!(err.is_err(), "malformed config must be rejected: {bad:?}");
        assert!(!err.unwrap_err().is_empty());
        let after = std::fs::read(&path).unwrap();
        assert_eq!(before, after, "a rejected load must not modify the file");
    }
    std::fs::remove_dir_all(&dir).ok();
}

// ---- S3: save location = exe dir first, else the per-user config dir ----

#[test]
fn s3_config_location_is_exe_dir_then_appdata() {
    let candidates = config_file_candidates();
    assert!(
        candidates.len() >= 2,
        "expected exe-dir + per-user candidates: {candidates:?}"
    );
    let exe = std::env::current_exe().unwrap();
    let expect_first = exe.parent().unwrap().join("country-config.json");
    assert_eq!(candidates[0], expect_first, "exe-dir must be first");
    // Mirror config_base_dir(): %APPDATA% on Windows, XDG_CONFIG_HOME or
    // $HOME/.config elsewhere — the suite runs on Linux CI too.
    let user_base = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA").expect("APPDATA must be set on Windows"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .expect("XDG_CONFIG_HOME or HOME must be set")
    };
    let expect_second = user_base.join("Catalog Studio").join("country-config.json");
    assert_eq!(
        candidates[1], expect_second,
        "per-user config fallback must be second"
    );
}

// ---- S4: per-run image override matrix ----

#[test]
fn s4_image_override_is_per_run_and_respects_the_country_default() {
    let _g = lock();
    uninstall();
    // NI has no url: External can only mean internal.
    set_image_override(Some(ImageMode::External));
    assert_eq!(effective_rules(Country::Ni).image_external_url, None);
    // HN has a url: Internal hides it for the run, None restores it.
    set_image_override(Some(ImageMode::Internal));
    assert_eq!(effective_rules(Country::Hn).image_external_url, None);
    set_image_override(None);
    assert!(effective_rules(Country::Hn).image_external_url.is_some());
    set_image_override(Some(ImageMode::External));
    assert!(effective_rules(Country::Hn).image_external_url.is_some());
    set_image_override(None);
    // Overlay + override compose: a configured url can be cleared for one run.
    install(CountryConfig {
        ni: RuleOverrides::default(),
        hn: RuleOverrides {
            image_external_url: Some(Some("https://cdn.test/x/".into())),
            ..RuleOverrides::default()
        },
        ..CountryConfig::default()
    });
    set_image_override(Some(ImageMode::Internal));
    assert_eq!(effective_rules(Country::Hn).image_external_url, None);
    set_image_override(None);
    assert_eq!(
        effective_rules(Country::Hn).image_external_url,
        Some("https://cdn.test/x/")
    );
    uninstall();
}

// ---- S2: picker text contract + domain gates stay ----

#[test]
fn s2_gt_is_out_of_the_picker_but_stays_gated_in_the_domain() {
    let source = ui("generate.slint");
    assert!(!source.contains("label: \"GT\""), "GT must not be offered");
    assert!(source.contains("label: \"NI\"") && source.contains("label: \"HN\""));
    // domain gate untouched: no template spec for GT, Gt still exists
    assert!(catalog_countries::template_spec(Country::Gt).is_none());
    assert_eq!(catalog_countries::spec(Country::Gt).country, Country::Gt);
    let main = ui("main.slint");
    assert_eq!(
        main.matches("NavItem {").count(),
        5,
        "rail must have 5 items"
    );
    assert!(main.contains("icons/settings.svg"));
}

// ---- S4/S3: generate view carries the image selector wiring ----

#[test]
fn s4_generate_view_has_the_image_selector_and_country_callback() {
    let source = ui("generate.slint");
    for needle in [
        "label: \"Internal\"",
        "label: \"External\"",
        "enabled: GenerateState.image_external_available",
        "callback country-changed(string)",
        "GenerateState.country-changed(\"HN\")",
    ] {
        assert!(source.contains(needle), "missing {needle}");
    }
    // Settings view edits all 21 Rules fields.
    let settings = ui("settings.slint");
    for field in [
        "currency",
        "master_catalog",
        "sales_catalog",
        "payment_term",
        "fixed_option_price",
        "prln_price",
        "output_prefix",
        "pricebook_list",
        "pricebook_sale",
        "pricebook_list_suffix",
        "pricebook_sale_suffix",
        "inventory_list",
        "inventory_allocation",
        "inventory_default_instock",
        "inventory_description",
        "inventory_full_header",
        "inventory_full_record",
        "phone_pricing",
        "image_base_path",
        "image_external_url",
        "image_check_url",
    ] {
        assert!(settings.contains(field), "settings form misses {field}");
    }
}
