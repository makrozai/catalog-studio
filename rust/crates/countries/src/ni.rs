use crate::{CountrySpec, canonical};
use catalog_domain::Country;

pub static SPEC: CountrySpec = CountrySpec {
    country: Country::Ni,
    currency: "NIO",
    required_tabs: &canonical::CANONICAL_TABS,
    required_columns: canonical::REQUIRED_COLUMNS,
    source_available: true,
};
