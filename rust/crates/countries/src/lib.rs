pub mod canonical;
pub mod config;
pub mod gt;
pub mod hn;
pub mod ni;
pub mod ni_order;
pub mod rules;

pub use rules::{BundleNames, Rules, bundle_names, effective_rules, rules_for};

use catalog_domain::{Country, TemplateSheet, TemplateSpec};

/// Everything a country adapter contributes to inspection: identity,
/// currency, and the tabs/columns a workbook must provide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountrySpec {
    pub country: Country,
    pub currency: &'static str,
    pub required_tabs: &'static [&'static str],
    pub required_columns: &'static [(&'static str, &'static [&'static str])],
    pub source_available: bool,
}

pub fn spec(country: Country) -> &'static CountrySpec {
    match country {
        Country::Ni => &ni::SPEC,
        Country::Hn => &hn::SPEC,
        Country::Gt => &gt::SPEC,
    }
}

/// Synthetic, valid template data for a country.
///
/// Returns `None` for GT: no real GT source files exist, so Stage 6 builds
/// that template from actual data instead of fabricating any.
pub fn template_spec(country: Country) -> Option<TemplateSpec> {
    let spec = spec(country);
    if !spec.source_available {
        return None;
    }

    let prefix = spec.country.code();
    let sheets = spec
        .required_columns
        .iter()
        .map(|(tab, columns)| TemplateSheet {
            name: (*tab).to_string(),
            headers: columns.iter().map(|column| (*column).to_string()).collect(),
            rows: synthetic_rows(tab, prefix, spec.currency),
        })
        .collect();

    Some(TemplateSpec {
        country: spec.country,
        currency: spec.currency.to_string(),
        sheets,
    })
}

fn synthetic_rows(tab: &str, prefix: &str, currency: &str) -> Vec<Vec<String>> {
    if tab == canonical::CANONICAL_TABS[0] {
        vec![vec![
            format!("{prefix}-EQ-0001"),
            "Galaxy Phone 1".into(),
            "Synthetic template device".into(),
            "es".into(),
            "1000".into(),
            "900".into(),
            currency.into(),
            "telefonos".into(),
            "phone".into(),
            "true".into(),
            "true".into(),
        ]]
    } else if tab == canonical::CANONICAL_TABS[1] {
        vec![vec![
            format!("{prefix}-PL-0001"),
            "Plan Postpago 10GB".into(),
            "Synthetic template plan".into(),
            "es".into(),
            "500".into(),
            currency.into(),
            "planes".into(),
            "plan".into(),
        ]]
    } else if tab == canonical::CANONICAL_TABS[2] {
        vec![vec![
            format!("{prefix}-EQ-0001"),
            "1000".into(),
            "900".into(),
            format!("{prefix}-PL-0001"),
            "1".into(),
        ]]
    } else {
        vec![
            vec![
                "catalogo".into(),
                String::new(),
                "Catalogo".into(),
                "Synthetic template root category".into(),
            ],
            vec![
                "telefonos".into(),
                "catalogo".into(),
                "Telefonos".into(),
                "Synthetic template leaf category".into(),
            ],
        ]
    }
}
