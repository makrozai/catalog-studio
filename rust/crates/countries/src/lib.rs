pub mod canonical;
pub mod gt;
pub mod hn;
pub mod ni;

use catalog_domain::Country;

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
