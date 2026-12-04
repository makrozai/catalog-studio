/// Canonical workbook tabs. Tab **name** is the identifier: NI and HN place
/// the same four tabs at different positions, so position is never checked.
pub const CANONICAL_TABS: [&str; 4] = [
    "BASE EQUIPOS_ACC_EQUIPOS HOGAR",
    "PLANES POSTPAGO",
    "price_master_claroni",
    "CATEGORY_SALES",
];

pub const EQUIPMENT_COLUMNS: &[&str] = &[
    "ITEM_CODE",
    "NAME",
    "DESCRIPTION",
    "LANGUAGE",
    "LIST_PRICE",
    "OFFER_PRICE",
    "CURRENCY",
    "CATEGORY_CODE",
    "TYPE",
    "BUYABLE",
    "ENABLED",
];

pub const PLANS_COLUMNS: &[&str] = &[
    "ITEM_CODE",
    "NAME",
    "DESCRIPTION",
    "LANGUAGE",
    "LIST_PRICE",
    "CURRENCY",
    "CATEGORY_CODE",
    "TYPE",
];

pub const PRICE_COLUMNS: &[&str] = &[
    "ITEM_CODE",
    "LIST_PRICE",
    "OFFER_PRICE",
    "PLAN_CODE",
    "SEQUENCE",
];

pub const CATEGORY_COLUMNS: &[&str] = &["CATEGORY_CODE", "PARENT_CODE", "NAME", "DESCRIPTION"];

/// Required columns per canonical tab, derived from
/// `fixtures/ni/source/formatted-values.json`.
pub const REQUIRED_COLUMNS: &[(&str, &[&str])] = &[
    (CANONICAL_TABS[0], EQUIPMENT_COLUMNS),
    (CANONICAL_TABS[1], PLANS_COLUMNS),
    (CANONICAL_TABS[2], PRICE_COLUMNS),
    (CANONICAL_TABS[3], CATEGORY_COLUMNS),
];
