//! Runtime country-configuration overlay.
//!
//! The embedded defaults stay in [`crate::rules`] (byte-identical to the
//! legacy constants); this module layers an optional `country-config.json`
//! on top so the Settings view can change per-country values without a code
//! change. Without an installed overlay [`effective_rules`] is identical to
//! [`crate::rules::rules_for`].
//!
//! File location (portable-first): `country-config.json` next to the
//! executable when that directory is writable, otherwise
//! `%APPDATA%\Catalog Studio\country-config.json` (or the XDG equivalent).

use std::path::{Path, PathBuf};
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

use crate::rules::{HN_RULES, NI_RULES, Rules};

/// Partial overrides for one country.
///
/// Tri-state semantics: an absent field keeps the embedded default, a JSON
/// `null` clears an `Option` field, and a value replaces the default. The
/// Settings view always writes every field, so a saved file is explicit.
/// The four `Option`-of-`Option` fields need a custom deserializer because
/// serde's plain `Option<Option<T>>` maps `null` to the outer `None` (keep),
/// which would silently lose an explicit clear on roundtrip.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RuleOverrides {
    pub currency: Option<String>,
    pub master_catalog: Option<String>,
    pub sales_catalog: Option<String>,
    pub payment_term: Option<String>,
    pub fixed_option_price: Option<String>,
    pub prln_price: Option<String>,
    pub output_prefix: Option<String>,
    pub pricebook_list: Option<String>,
    pub pricebook_sale: Option<String>,
    pub pricebook_list_suffix: Option<String>,
    pub pricebook_sale_suffix: Option<String>,
    pub inventory_list: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_tri_state"
    )]
    pub inventory_allocation: Option<Option<String>>,
    pub inventory_default_instock: Option<String>,
    pub inventory_description: Option<String>,
    pub inventory_full_header: Option<bool>,
    pub inventory_full_record: Option<bool>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_tri_state"
    )]
    pub phone_pricing: Option<Option<String>>,
    pub image_base_path: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_tri_state"
    )]
    pub image_external_url: Option<Option<String>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_tri_state"
    )]
    pub image_check_url: Option<Option<String>>,
}

/// Present field only (absent fields hit `serde(default)`): `null` becomes
/// `Some(None)` (explicit clear), a value becomes `Some(Some(value))`.
fn deserialize_tri_state<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Option<String>>, D::Error> {
    let inner = Option::<String>::deserialize(deserializer)?;
    Ok(Some(inner))
}

/// The on-disk document: the global output root plus one override block
/// per generating country.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CountryConfig {
    /// Global output root (S1): absent in files written before this field
    /// existed and skipped when `None`, so old documents stay valid and
    /// resaving one never injects the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_root: Option<String>,
    pub ni: RuleOverrides,
    pub hn: RuleOverrides,
}

struct Installed {
    ni: &'static Rules,
    hn: &'static Rules,
    /// The document's global output root, kept with the overlay so
    /// [`output_root`] reads the same live state the rules came from.
    output_root: Option<String>,
}

static INSTALLED: RwLock<Option<Installed>> = RwLock::new(None);

fn leak(value: String) -> &'static str {
    Box::leak(value.into_boxed_str())
}

fn tri(
    override_value: Option<Option<String>>,
    default: Option<&'static str>,
) -> Option<&'static str> {
    match override_value {
        None => default,
        Some(None) => None,
        Some(Some(value)) => Some(leak(value)),
    }
}

fn merge(defaults: &'static Rules, overrides: &RuleOverrides) -> &'static Rules {
    Box::leak(Box::new(Rules {
        currency: overrides
            .currency
            .clone()
            .map(leak)
            .unwrap_or(defaults.currency),
        master_catalog: overrides
            .master_catalog
            .clone()
            .map(leak)
            .unwrap_or(defaults.master_catalog),
        sales_catalog: overrides
            .sales_catalog
            .clone()
            .map(leak)
            .unwrap_or(defaults.sales_catalog),
        payment_term: overrides
            .payment_term
            .clone()
            .map(leak)
            .unwrap_or(defaults.payment_term),
        fixed_option_price: overrides
            .fixed_option_price
            .clone()
            .map(leak)
            .unwrap_or(defaults.fixed_option_price),
        prln_price: overrides
            .prln_price
            .clone()
            .map(leak)
            .unwrap_or(defaults.prln_price),
        output_prefix: overrides
            .output_prefix
            .clone()
            .map(leak)
            .unwrap_or(defaults.output_prefix),
        pricebook_list: overrides
            .pricebook_list
            .clone()
            .map(leak)
            .unwrap_or(defaults.pricebook_list),
        pricebook_sale: overrides
            .pricebook_sale
            .clone()
            .map(leak)
            .unwrap_or(defaults.pricebook_sale),
        pricebook_list_suffix: overrides
            .pricebook_list_suffix
            .clone()
            .map(leak)
            .unwrap_or(defaults.pricebook_list_suffix),
        pricebook_sale_suffix: overrides
            .pricebook_sale_suffix
            .clone()
            .map(leak)
            .unwrap_or(defaults.pricebook_sale_suffix),
        inventory_list: overrides
            .inventory_list
            .clone()
            .map(leak)
            .unwrap_or(defaults.inventory_list),
        inventory_allocation: tri(
            overrides.inventory_allocation.clone(),
            defaults.inventory_allocation,
        ),
        inventory_default_instock: overrides
            .inventory_default_instock
            .clone()
            .map(leak)
            .unwrap_or(defaults.inventory_default_instock),
        inventory_description: overrides
            .inventory_description
            .clone()
            .map(leak)
            .unwrap_or(defaults.inventory_description),
        inventory_full_header: overrides
            .inventory_full_header
            .unwrap_or(defaults.inventory_full_header),
        inventory_full_record: overrides
            .inventory_full_record
            .unwrap_or(defaults.inventory_full_record),
        phone_pricing: tri(overrides.phone_pricing.clone(), defaults.phone_pricing),
        image_base_path: overrides
            .image_base_path
            .clone()
            .map(leak)
            .unwrap_or(defaults.image_base_path),
        image_external_url: tri(
            overrides.image_external_url.clone(),
            defaults.image_external_url,
        ),
        image_check_url: tri(overrides.image_check_url.clone(), defaults.image_check_url),
    }))
}

/// Install an overlay: both countries are merged once and every later
/// [`crate::rules::effective_rules`] call reads the result until the next
/// install (or [`uninstall`]). The document's global `output_root` rides
/// along so [`output_root`] reads the same live state.
pub fn install(config: CountryConfig) {
    let installed = Installed {
        ni: merge(&NI_RULES, &config.ni),
        hn: merge(&HN_RULES, &config.hn),
        output_root: config.output_root,
    };
    *INSTALLED.write().expect("config overlay lock poisoned") = Some(installed);
}

/// Drop the overlay (back to pure embedded defaults). Used by tests and by
/// a future "reset to defaults" action.
pub fn uninstall() {
    *INSTALLED.write().expect("config overlay lock poisoned") = None;
}

/// The installed merged rules for a country, if any overlay is active.
pub fn merged_for(country: catalog_domain::Country) -> Option<&'static Rules> {
    let guard = INSTALLED.read().expect("config overlay lock poisoned");
    guard.as_ref().map(|installed| match country {
        catalog_domain::Country::Hn => installed.hn,
        _ => installed.ni,
    })
}

/// Candidate config file locations, portable-first.
pub fn config_file_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("country-config.json"));
    }
    if let Some(base) = config_base_dir() {
        candidates.push(base.join("Catalog Studio").join("country-config.json"));
    }
    candidates
}

fn config_base_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
}

/// The first existing config file on disk.
///
/// `Ok(None)` means no file exists; `Err` means a file exists but cannot be
/// read or parsed. Callers must not treat `Err` as "no configuration" —
/// silently falling back to defaults is what let a later save wipe the
/// other country's stored overrides (`R4-silent-config-wipe`).
pub fn load_from_disk() -> Result<Option<CountryConfig>, String> {
    load_from_candidates(&config_file_candidates())
}

/// Candidate-aware primitive so tests can inject the search list.
fn load_from_candidates(paths: &[PathBuf]) -> Result<Option<CountryConfig>, String> {
    let Some(path) = paths.iter().find(|path| path.is_file()) else {
        return Ok(None);
    };
    load_from_path(path).map(Some)
}

/// Parse a config document from an explicit path (testable primitive).
pub fn load_from_path(path: &Path) -> Result<CountryConfig, String> {
    let raw = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    serde_json::from_str(&raw).map_err(|error| error.to_string())
}

/// Persist the config where the next load will read it: an existing file
/// is updated in place (a second location would shadow it on the next
/// launch), otherwise the first writable candidate wins (exe-dir for
/// portable use; AppData when the install dir is read-only).
pub fn save_to_disk(config: &CountryConfig) -> Result<PathBuf, String> {
    let candidates = config_file_candidates();
    if let Some(existing) = candidates.iter().find(|path| path.is_file()) {
        save_to_path(config, existing)?;
        return Ok(existing.clone());
    }
    let mut last_error = String::from("no config location available");
    for path in &candidates {
        match save_to_path(config, path) {
            Ok(()) => return Ok(path.clone()),
            Err(error) => last_error = error,
        }
    }
    Err(last_error)
}

/// Serialize and write a config document to an explicit path. The write
/// goes to a sibling temp file first and is renamed over the target, so an
/// interrupted save can never leave a truncated config behind (a truncated
/// file would parse-fail on the next launch and block every later save).
pub fn save_to_path(config: &CountryConfig, path: &Path) -> Result<(), String> {
    let json = serde_json::to_string_pretty(config).map_err(|error| error.to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, format!("{json}\n")).map_err(|error| error.to_string())?;
    std::fs::rename(&temp, path).map_err(|error| {
        let _ = std::fs::remove_file(&temp);
        error.to_string()
    })
}

/// The configured global output root (S1).
///
/// Reads the installed overlay first — the live document the app loaded —
/// and falls back to the on-disk file when no overlay is active. A file
/// that exists but cannot be parsed yields `None` (spec §1): never a
/// claimed root, never a silent fallback to defaults.
pub fn output_root() -> Option<String> {
    let installed = INSTALLED
        .read()
        .expect("config overlay lock poisoned")
        .as_ref()
        .map(|overlay| overlay.output_root.clone());
    match installed {
        Some(value) => value,
        None => load_from_disk()
            .ok()
            .flatten()
            .and_then(|config| config.output_root),
    }
}

/// Persist the global output root (S1): read the current document, replace
/// only `output_root`, save it (tmp + rename through [`save_to_path`]),
/// and re-install so the overlay [`output_root`] reads matches the file.
///
/// R4: a document that exists but cannot be parsed surfaces here as `Err`
/// before any write — an unreadable file is never rewritten.
pub fn set_output_root(value: Option<String>) -> Result<(), String> {
    let mut config = load_from_disk()?.unwrap_or_default();
    config.output_root = value;
    save_to_disk(&config)?;
    install(config);
    Ok(())
}

/// Per-run image location override pushed by the Generate view (S4): the
/// country default stays in the rules; this flips one generation run only
/// and is cleared right after the run returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageMode {
    Internal,
    External,
}

static IMAGE_OVERRIDE: RwLock<Option<ImageMode>> = RwLock::new(None);

/// Set (or clear with `None`) the image-location override for upcoming
/// `effective_rules` reads.
pub fn set_image_override(mode: Option<ImageMode>) {
    *IMAGE_OVERRIDE
        .write()
        .expect("image override lock poisoned") = mode;
}

/// The active per-run override, if any.
pub fn image_override() -> Option<ImageMode> {
    *IMAGE_OVERRIDE.read().expect("image override lock poisoned")
}

/// Apply the active override on top of the merged rules. `Internal` clears a
/// configured external url; `External` is a no-op when the country has no
/// url (the Generate view keeps the segment disabled in that case).
pub fn apply_image_override(base: &'static Rules) -> &'static Rules {
    match image_override() {
        None => base,
        Some(ImageMode::Internal) => {
            if base.image_external_url.is_none() {
                base
            } else {
                let mut rules = (*base).clone();
                rules.image_external_url = None;
                Box::leak(Box::new(rules))
            }
        }
        Some(ImageMode::External) => base,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// The overlay is process-global; these tests must not run concurrently
    /// with each other or they would install/uninstall over one another.
    static LOCK: Mutex<()> = Mutex::new(());

    fn lock() -> std::sync::MutexGuard<'static, ()> {
        LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    #[test]
    fn without_an_overlay_effective_rules_are_the_embedded_defaults() {
        let _guard = lock();
        uninstall();
        let defaults = crate::rules::effective_rules(catalog_domain::Country::Ni);
        assert!(std::ptr::eq(
            defaults,
            crate::rules::rules_for(catalog_domain::Country::Ni)
        ));
        let hn = crate::rules::effective_rules(catalog_domain::Country::Hn);
        assert!(std::ptr::eq(
            hn,
            crate::rules::rules_for(catalog_domain::Country::Hn)
        ));
        uninstall();
    }

    #[test]
    fn an_overlay_replaces_only_the_fields_it_names() {
        let _guard = lock();
        uninstall();
        install(CountryConfig {
            ni: RuleOverrides {
                output_prefix: Some("NI-custom".into()),
                ..RuleOverrides::default()
            },
            hn: RuleOverrides::default(),
            ..CountryConfig::default()
        });
        let ni = crate::rules::effective_rules(catalog_domain::Country::Ni);
        assert_eq!(ni.output_prefix, "NI-custom");
        assert_eq!(ni.currency, "NIO");
        // The defaults accessor never changes: parity suites pin it.
        assert_eq!(
            crate::rules::rules_for(catalog_domain::Country::Ni).output_prefix,
            "NI-cargaX"
        );
        uninstall();
    }

    #[test]
    fn null_clears_an_option_field_while_absent_keeps_the_default() {
        let _guard = lock();
        uninstall();
        install(CountryConfig {
            ni: RuleOverrides::default(),
            hn: RuleOverrides {
                // Clear HN's external url: images flip to internal.
                image_external_url: Some(None),
                ..RuleOverrides::default()
            },
            ..CountryConfig::default()
        });
        let hn = crate::rules::effective_rules(catalog_domain::Country::Hn);
        assert_eq!(hn.image_external_url, None);
        // Absent field keeps the default.
        assert_eq!(hn.phone_pricing, Some("phonepricingmatrix"));
        uninstall();
    }

    #[test]
    fn save_and_load_roundtrip_through_a_path() {
        let dir =
            std::env::temp_dir().join(format!("catalog-studio-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("country-config.json");
        let config = CountryConfig {
            ni: RuleOverrides {
                output_prefix: Some("NI-roundtrip".into()),
                inventory_allocation: Some(None),
                ..RuleOverrides::default()
            },
            hn: RuleOverrides::default(),
            ..CountryConfig::default()
        };
        save_to_path(&config, &path).unwrap();
        let loaded = load_from_path(&path).unwrap();
        assert_eq!(loaded, config);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_loaded_file_drives_effective_rules_after_install() {
        let _guard = lock();
        uninstall();
        let dir =
            std::env::temp_dir().join(format!("catalog-studio-config-load-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("country-config.json");
        let config = CountryConfig {
            ni: RuleOverrides {
                currency: Some("XCO".into()),
                ..RuleOverrides::default()
            },
            hn: RuleOverrides::default(),
            ..CountryConfig::default()
        };
        save_to_path(&config, &path).unwrap();
        install(load_from_path(&path).unwrap());
        assert_eq!(
            crate::rules::effective_rules(catalog_domain::Country::Ni).currency,
            "XCO"
        );
        uninstall();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_image_override_flips_a_country_to_internal_for_one_run() {
        let _guard = lock();
        uninstall();
        set_image_override(Some(ImageMode::Internal));
        let hn = crate::rules::effective_rules(catalog_domain::Country::Hn);
        assert_eq!(hn.image_external_url, None);
        // Only the location flips; the rest of the rules stay untouched.
        assert_eq!(hn.image_base_path, "/");
        assert_eq!(hn.currency, "HNL");
        set_image_override(None);
        assert!(
            crate::rules::effective_rules(catalog_domain::Country::Hn)
                .image_external_url
                .is_some()
        );
        uninstall();
    }

    #[test]
    fn external_without_a_configured_url_keeps_internal() {
        let _guard = lock();
        uninstall();
        set_image_override(Some(ImageMode::External));
        // NI has no url: External cannot invent one, so it stays internal.
        assert_eq!(
            crate::rules::effective_rules(catalog_domain::Country::Ni).image_external_url,
            None
        );
        set_image_override(None);
    }

    /// Points the config-file search (`APPDATA` / `XDG_CONFIG_HOME`) at a
    /// temp directory for one scope and restores the previous values on
    /// drop: the only way to drive the public `load_from_disk` /
    /// `save_to_disk` at an isolated path. Test-only code, kept out of the
    /// production module.
    struct RedirectedConfigDir {
        previous: Vec<(&'static str, Option<std::ffi::OsString>)>,
    }

    impl RedirectedConfigDir {
        fn new(base: &Path) -> Self {
            let keys = ["APPDATA", "XDG_CONFIG_HOME"];
            let previous = keys
                .iter()
                .map(|&key| (key, std::env::var_os(key)))
                .collect();
            // SAFETY: inside this test binary the redirected keys are only
            // read through config_file_candidates(), which every caller
            // (load_from_disk, save_to_disk, output_root) reaches while
            // holding the LOCK these tests share; the guard is created
            // after the lock and dropped before it, so the environment is
            // only ever mutated inside that critical section. Other test
            // binaries are separate processes with their own environments.
            for &key in &keys {
                unsafe { std::env::set_var(key, base) };
            }
            Self { previous }
        }
    }

    impl Drop for RedirectedConfigDir {
        fn drop(&mut self) {
            for (key, value) in self.previous.drain(..) {
                // SAFETY: same critical-section reasoning as new(): the
                // restore runs before the owning test releases LOCK.
                unsafe {
                    match value {
                        Some(value) => std::env::set_var(key, value),
                        None => std::env::remove_var(key),
                    }
                }
            }
        }
    }

    #[test]
    fn output_root_round_trips_and_old_files_stay_valid() {
        let _guard = lock();
        uninstall();
        let dir = std::env::temp_dir().join(format!(
            "catalog-studio-output-root-roundtrip-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("country-config.json");

        // Save with Some("C:/cargas"), reload, compare.
        let config = CountryConfig {
            output_root: Some("C:/cargas".into()),
            ..CountryConfig::default()
        };
        save_to_path(&config, &path).unwrap();
        let reloaded = load_from_path(&path).unwrap();
        assert_eq!(reloaded, config);

        // output_root() reads the installed overlay (spec §1).
        install(reloaded);
        assert_eq!(output_root(), Some("C:/cargas".to_string()));
        uninstall();

        // A document written before this field existed stays valid: the
        // absent field deserializes to None.
        std::fs::write(&path, "{\"ni\":{},\"hn\":{}}\n").unwrap();
        let old = load_from_path(&path).unwrap();
        assert_eq!(old.output_root, None);
        install(old);
        assert_eq!(output_root(), None);
        uninstall();

        // And a None root serializes away, so resaving never injects the
        // field into an old document.
        let raw = serde_json::to_string_pretty(&CountryConfig::default()).unwrap();
        assert!(!raw.contains("output_root"), "None must be skipped: {raw}");

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn set_output_root_refuses_to_overwrite_an_unreadable_file() {
        let _guard = lock();
        uninstall();
        let base = std::env::temp_dir().join(format!(
            "catalog-studio-output-root-unreadable-{}",
            std::process::id()
        ));
        let dir = base.join("Catalog Studio");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("country-config.json");
        std::fs::write(&path, "{ not json").unwrap();
        let before = std::fs::read(&path).unwrap();
        let _redirect = RedirectedConfigDir::new(&base);

        // R4: an unreadable document must refuse the save, untouched.
        let error = set_output_root(Some("C:/cargas".into()))
            .expect_err("an unreadable config must refuse the write");
        assert!(!error.is_empty(), "the refusal must carry the read error");
        let after = std::fs::read(&path).unwrap();
        assert_eq!(before, after, "a refused save must not touch the bytes");
        // And it never claims a root either (spec §1: unreadable → None).
        assert_eq!(output_root(), None);

        drop(_redirect);
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn set_output_root_saves_and_syncs_the_installed_overlay() {
        let _guard = lock();
        uninstall();
        let base = std::env::temp_dir().join(format!(
            "catalog-studio-output-root-save-{}",
            std::process::id()
        ));
        let dir = base.join("Catalog Studio");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("country-config.json");
        // Pre-existing document: save_to_disk must update it in place (and
        // never fall through to the test executable's directory).
        std::fs::write(&path, "{\"ni\":{},\"hn\":{}}\n").unwrap();
        let _redirect = RedirectedConfigDir::new(&base);

        set_output_root(Some("C:/cargas".into())).unwrap();
        // The overlay is re-installed with the document, so output_root()
        // sees the new value immediately (T1 controller ruling).
        assert_eq!(output_root(), Some("C:/cargas".to_string()));
        let saved = load_from_path(&path).unwrap();
        assert_eq!(saved.output_root, Some("C:/cargas".into()));
        assert_eq!(saved.ni, RuleOverrides::default(), "ni overrides preserved");
        assert_eq!(saved.hn, RuleOverrides::default(), "hn overrides preserved");

        set_output_root(None).unwrap();
        assert_eq!(output_root(), None);
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(
            !raw.contains("output_root"),
            "clearing must drop the field: {raw}"
        );

        drop(_redirect);
        std::fs::remove_dir_all(&base).unwrap();
        uninstall();
    }
}
