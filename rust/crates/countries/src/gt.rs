use crate::{CountrySpec, canonical};
use catalog_domain::Country;

/// GT uses the same canonical four-tab model as NI/HN. No real GT source
/// files exist yet, so the spec is declared for structure checks and template
/// generation stays deferred to Stage 6 rather than fabricating data.
pub static SPEC: CountrySpec = CountrySpec {
    country: Country::Gt,
    currency: "GTQ",
    required_tabs: &canonical::CANONICAL_TABS,
    required_columns: canonical::REQUIRED_COLUMNS,
    source_available: false,
};
