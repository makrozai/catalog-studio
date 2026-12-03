use crate::ni::{
    AttributeValue, OptionEntry, collect_attributes, datasheet_html, dedup_by,
    derive_category_code, product_options_for, rows_na_only, rows_normalized, shared_options,
};
use catalog_countries::rules::Rules;
use catalog_countries::{CountrySpec, rules_for};
use catalog_domain::{
    ProductRow, Severity, SourceLocation, ValidationFinding, ValidationReport, Workbook, XmlNode,
    is_empty,
};

/// Failure to build a clean bundle. Codes are stable and machine-readable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerateError {
    code: &'static str,
    message: String,
}

impl GenerateError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn code(&self) -> &'static str {
        self.code
    }
}

impl std::fmt::Display for GenerateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for GenerateError {}

/// Builds the NI master `<catalog>` document from the canonical workbook,
/// mirroring `NI/ni_core_cabecera_master_sales.py:155-213` and
/// `NI/ni_core_master_sales.py:950-1094`.
pub fn build_master(
    workbook: &Workbook,
    spec: &CountrySpec,
) -> Result<(XmlNode, ValidationReport), GenerateError> {
    if !spec.source_available {
        return Err(GenerateError::new(
            "UNSUPPORTED_COUNTRY",
            format!("no master source for {}", spec.country.code()),
        ));
    }

    let rules = rules_for(spec.country);
    let mut findings = ValidationReport { findings: vec![] };

    let equipment = sheet(workbook, catalog_countries::canonical::CANONICAL_TABS[0])?;
    let planes = sheet(workbook, catalog_countries::canonical::CANONICAL_TABS[1])?;
    let relations_sheet = sheet(workbook, catalog_countries::canonical::CANONICAL_TABS[2])?;

    // Equipment: clean, drop duplicate ITEM_CODE, derive the category path,
    // then add the three derived CEN_* columns.
    let (mut products, dropped) = dedup_by(rows_normalized(equipment), "ITEM_CODE");
    for code in dropped {
        findings.findings.push(duplicate_finding(
            spec,
            catalog_countries::canonical::CANONICAL_TABS[0],
            &code,
            "product",
        ));
    }
    for row in &mut products {
        let path = derive_category_code(row);
        row.set("CATEGORY_CODE", path);
    }
    let products: Vec<ProductRow> = products.into_iter().map(derived_columns).collect();

    // Plans: clean, drop duplicates, then split by product type.
    let (plan_rows, dropped) = dedup_by(rows_normalized(planes), "ITEM_CODE");
    for code in dropped {
        findings.findings.push(duplicate_finding(
            spec,
            catalog_countries::canonical::CANONICAL_TABS[1],
            &code,
            "plan",
        ));
    }
    let plan_rows: Vec<ProductRow> = plan_rows.into_iter().map(derived_columns).collect();

    let plan_fijo: Vec<ProductRow> = plan_rows
        .iter()
        .filter(|row| row.get("ATTR_CONF_TIPOPRODUCTO") == "PLANFIJO")
        .cloned()
        .collect();
    let plans: Vec<ProductRow> = plan_rows
        .iter()
        .filter(|row| row.get("ATTR_CONF_TIPOPRODUCTO") == "PLAN")
        .cloned()
        .collect();

    // Relations are read but never cleaned by the reference.
    let relations: Vec<ProductRow> = rows_na_only(relations_sheet);

    let equipment_parents = first_per(&products, "PRODUCT_CODE_TELV2");
    let plan_fijo_parents = first_per(&plan_fijo, "PRODUCT_CODE");
    let plan_parents = first_per(&plans, "PRODUCT_CODE");

    let mut root = XmlNode::new("catalog");
    root.attr(
        "xmlns",
        "http://www.demandware.com/xml/impex/catalog/2006-10-31",
    );
    root.attr("catalog-id", rules.master_catalog);
    add_header(&mut root, rules);
    add_root_category(&mut root);

    // Parents first, in the reference's dataframe order.
    for parent in &equipment_parents {
        let children: Vec<ProductRow> = products
            .iter()
            .filter(|child| child.get("PRODUCT_CODE_TELV2") == parent.get("PRODUCT_CODE_TELV2"))
            .cloned()
            .collect();
        add_parent(&mut root, parent, ParentKind::Equipment, &children);
    }
    for parent in &plan_fijo_parents {
        let children: Vec<ProductRow> = plan_fijo
            .iter()
            .filter(|child| child.get("PRODUCT_CODE") == parent.get("PRODUCT_CODE"))
            .cloned()
            .collect();
        add_parent(&mut root, parent, ParentKind::Plan, &children);
    }
    for parent in &plan_parents {
        let children: Vec<ProductRow> = plans
            .iter()
            .filter(|child| child.get("PRODUCT_CODE") == parent.get("PRODUCT_CODE"))
            .cloned()
            .collect();
        add_parent(&mut root, parent, ParentKind::Plan, &children);
    }

    // Then every child product.
    for row in products.iter().chain(plan_fijo.iter()).chain(plans.iter()) {
        add_child(&mut root, row, &relations, &plans, &products, rules);
    }

    // Finally the five shared product-options.
    for group in shared_options(rules) {
        root.child(shared_option_node(&group, rules));
    }

    Ok((root, findings))
}

fn sheet<'a>(
    workbook: &'a Workbook,
    name: &str,
) -> Result<&'a catalog_domain::Worksheet, GenerateError> {
    workbook
        .sheets
        .iter()
        .find(|sheet| sheet.name == name)
        .ok_or_else(|| {
            GenerateError::new(
                "BUILD_FAILED",
                format!("canonical workbook tab {name:?} is missing"),
            )
        })
}

fn duplicate_finding(
    spec: &CountrySpec,
    sheet: &str,
    code: &str,
    entity: &str,
) -> ValidationFinding {
    ValidationFinding {
        code: "ROW_DUPLICATE_ITEM",
        severity: Severity::Warning,
        country: Some(spec.country),
        flow: Some("clean"),
        location: SourceLocation::sheet(sheet),
        entity: Some(format!("{entity} {code}")),
        raw_value: Some(code.to_string()),
        consequence: "the duplicate row is skipped, so only one entry is emitted",
        remediation: "remove the repeated ITEM_CODE from the workbook",
    }
}

#[derive(Clone, Copy)]
enum ParentKind {
    Equipment,
    Plan,
}

/// Adds the three derived columns the reference assigns at
/// `NI/ni_core_cabecera_master_sales.py:166-176`.
fn derived_columns(mut row: ProductRow) -> ProductRow {
    let color = row.get("DEF_COLOR").to_string();
    let storage = row.get("DEF_CAPACIDAD").to_string();
    let modality = row.get("ATTR_CONF_TIPOPRODUCTO").to_string();
    row.set("CEN_COLOR", color);
    row.set("CEN_STORAGE", storage);
    row.set("CEN_MODALITY", modality);
    row
}

/// `drop_duplicates(..., keep='first')` without a warning.
fn first_per(rows: &[ProductRow], key: &str) -> Vec<ProductRow> {
    let (kept, _dropped) = dedup_by(rows.to_vec(), key);
    kept
}

fn add_header(root: &mut XmlNode, rules: &Rules) {
    let mut header = XmlNode::new("header");
    let mut image_settings = XmlNode::new("image-settings");

    let mut location = XmlNode::new("internal-location");
    location.attr("base-path", rules.image_base_path);
    image_settings.child(location);

    let mut view_types = XmlNode::new("view-types");
    for view_type in ["swatch", "small", "medium", "large"] {
        view_types.child(XmlNode::text_node("view-type", view_type));
    }
    image_settings.child(view_types);
    image_settings.child(XmlNode::text_node("alt-pattern", "${productName}"));
    image_settings.child(XmlNode::text_node("title-pattern", "${productName}"));

    header.child(image_settings);
    root.child(header);
}

fn add_root_category(root: &mut XmlNode) {
    let mut category = XmlNode::new("category");
    category.attr("category-id", "root");
    category.child(XmlNode::text_node("online-flag", "true"));
    root.child(category);
}

fn add_parent(root: &mut XmlNode, row: &ProductRow, kind: ParentKind, children: &[ProductRow]) {
    let (product_id, display_name) = match kind {
        ParentKind::Equipment => (
            row.get("PRODUCT_CODE_TELV2").to_string(),
            row.get("NOMBRE_RESUMIDO").replace('\n', "<br />"),
        ),
        ParentKind::Plan => (
            row.get("PRODUCT_CODE").to_string(),
            row.get("NAME").to_string(),
        ),
    };

    let mut product = XmlNode::new("product");
    product.attr("product-id", &product_id);
    add_basic_product_info(&mut product);
    let mut display = XmlNode::text_node("display-name", &display_name);
    display.attr("xml:lang", "x-default");
    product.child(display);
    add_descriptions(&mut product, row);
    add_product_flags(&mut product);

    let folder = children
        .first()
        .map(|child| child.get("ITEM_CODE"))
        .unwrap_or(&product_id);
    add_images(&mut product, folder);

    if row.has("FILT_MARCA") {
        let brand = text_value(row.get("FILT_MARCA"));
        product.child(XmlNode::text_node("brand", brand));
    }

    let mut custom = XmlNode::new("custom-attributes");
    if row.has("ATTR_TEXTO_CUOTAS") {
        let value = text_value(row.get("ATTR_TEXTO_CUOTAS")).to_string();
        push_attribute(
            &mut custom,
            "attr_texto_cuotas",
            &AttributeValue::Text(value),
        );
    }
    if row.has("cen_5g") {
        let value = text_value(row.get("cen_5g")).to_string();
        push_attribute(&mut custom, "cen_5g", &AttributeValue::Text(value));
    }
    if row.has("cen_esim") {
        let value = text_value(row.get("cen_esim")).to_string();
        push_attribute(&mut custom, "cen_esim", &AttributeValue::Text(value));
    }
    if row.get("ATTR_CONF_TIPOPRODUCTO") == "OTRO" {
        push_attribute(
            &mut custom,
            "attr_conf_tipoproducto",
            &AttributeValue::Text("ACCESORIOS".to_string()),
        );
    }
    product.child(custom);

    add_variations(&mut product, children);
    add_store_attributes(&mut product);
    root.child(product);
}

fn add_child(
    root: &mut XmlNode,
    row: &ProductRow,
    relations: &[ProductRow],
    plans: &[ProductRow],
    phones: &[ProductRow],
    rules: &Rules,
) {
    let mut product = XmlNode::new("product");
    product.attr("product-id", row.get("ITEM_CODE"));
    add_basic_product_info(&mut product);
    let mut display = XmlNode::text_node("display-name", row.get("NAME"));
    display.attr("xml:lang", "x-default");
    product.child(display);
    add_descriptions(&mut product, row);
    add_product_flags(&mut product);

    if row.has("FILT_MARCA") {
        let brand = text_value(row.get("FILT_MARCA"));
        product.child(XmlNode::text_node("brand", brand));
    }

    let mut custom = XmlNode::new("custom-attributes");
    for (id, value) in collect_attributes(row) {
        push_attribute(&mut custom, &id, &value);
    }
    let mut datasheet = XmlNode::new("custom-attribute");
    datasheet.attr("attribute-id", "cenDataSheet");
    datasheet.text = datasheet_html().to_string();
    custom.child(datasheet);
    product.child(custom);

    if let Some(entries) = product_options_for(row, relations, plans, phones, rules) {
        let mut options = XmlNode::new("options");
        for entry in entries {
            match entry {
                OptionEntry::Shared(id) => {
                    let mut shared = XmlNode::new("shared-option");
                    shared.attr("option-id", id);
                    options.child(shared);
                }
                OptionEntry::Concrete(option) => {
                    options.child(concrete_option_node(&option, rules));
                }
            }
        }
        product.child(options);
    }

    add_store_attributes(&mut product);
    root.child(product);
}

fn add_basic_product_info(product: &mut XmlNode) {
    product.child(XmlNode::new("ean"));
    product.child(XmlNode::new("upc"));
    product.child(XmlNode::new("unit"));
    product.child(XmlNode::text_node("min-order-quantity", "1"));
    product.child(XmlNode::text_node("step-quantity", "1"));
}

fn add_descriptions(product: &mut XmlNode, row: &ProductRow) {
    if !row.has("DESCRIPTION") {
        return;
    }
    let description = text_value(row.get("DESCRIPTION")).trim().to_string();
    let mut short = XmlNode::text_node("short-description", &description);
    short.attr("xml:lang", "x-default");
    product.child(short);
    let mut long = XmlNode::text_node("long-description", &description);
    long.attr("xml:lang", "x-default");
    product.child(long);
}

fn add_product_flags(product: &mut XmlNode) {
    product.child(XmlNode::text_node("online-flag", "true"));
    product.child(XmlNode::text_node("available-flag", "true"));
    product.child(XmlNode::text_node("searchable-flag", "true"));
}

fn add_store_attributes(product: &mut XmlNode) {
    let mut store = XmlNode::new("store-attributes");
    for flag in [
        "force-price-flag",
        "non-inventory-flag",
        "non-revenue-flag",
        "non-discountable-flag",
    ] {
        store.child(XmlNode::text_node(flag, "false"));
    }
    product.child(store);
}

/// General image groups only: NI runs with no image check URL, so the color
/// groups are never verified and never emitted (`IMAGE_CHECK_BASE_URL = None`).
fn add_images(product: &mut XmlNode, folder: &str) {
    let mut images = XmlNode::new("images");
    for view_type in ["large", "medium", "small"] {
        let mut group = XmlNode::new("image-group");
        group.attr("view-type", view_type);
        for path in general_image_paths(folder, view_type) {
            let mut image = XmlNode::new("image");
            image.attr("path", &path);
            group.child(image);
        }
        images.child(group);
    }
    product.child(images);
}

fn general_image_paths(folder: &str, view_type: &str) -> Vec<String> {
    if view_type == "large" {
        (1..=3)
            .map(|index| format!("{folder}/{folder}_{index}_312x400.jpg"))
            .collect()
    } else {
        vec![format!("{folder}/{folder}_1_210x180.jpg")]
    }
}

fn add_variations(product: &mut XmlNode, children: &[ProductRow]) {
    let mut variations = XmlNode::new("variations");
    let mut attributes = XmlNode::new("attributes");

    let prepago_pospago: Vec<&ProductRow> = children
        .iter()
        .filter(|row| matches!(row.get("ATTR_CONF_TIPOPRODUCTO"), "PREPAGO" | "POSPAGO"))
        .collect();
    let otro: Vec<&ProductRow> = children
        .iter()
        .filter(|row| row.get("ATTR_CONF_TIPOPRODUCTO") == "OTRO")
        .collect();

    if !prepago_pospago.is_empty() {
        variation_attribute(
            &mut attributes,
            "cen_color",
            "Color",
            unique_values(&prepago_pospago, "DEF_COLOR"),
        );
        variation_attribute(
            &mut attributes,
            "cen_storage",
            "Almacenamiento",
            unique_values(&prepago_pospago, "DEF_CAPACIDAD"),
        );
        variation_attribute(
            &mut attributes,
            "cen_modality",
            "Modalidad",
            unique_values(&prepago_pospago, "ATTR_CONF_TIPOPRODUCTO"),
        );
    }
    if !otro.is_empty() {
        variation_attribute(
            &mut attributes,
            "cen_color",
            "Color",
            unique_values(&otro, "DEF_COLOR"),
        );
    }

    variations.child(attributes);

    let mut variants = XmlNode::new("variants");
    for (index, row) in children.iter().enumerate() {
        let mut variant = XmlNode::new("variant");
        variant.attr("product-id", row.get("ITEM_CODE"));
        variant.attr("default", if index == 0 { "true" } else { "false" });
        variants.child(variant);
    }
    variations.child(variants);
    product.child(variations);
}

/// `pandas.Series.unique()`: keep the first occurrence of each value.
fn unique_values(rows: &[&ProductRow], column: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut values = Vec::new();
    for row in rows {
        let value = row.get(column).to_string();
        if seen.insert(value.clone()) {
            values.push(value);
        }
    }
    values
}

fn variation_attribute(
    attributes: &mut XmlNode,
    attribute_id: &str,
    display_name: &str,
    values: Vec<String>,
) {
    if values.is_empty() {
        return;
    }

    let values = if attribute_id == "cen_modality" {
        let mut ordered = Vec::new();
        for preferred in ["PREPAGO", "POSPAGO"] {
            if values.iter().any(|value| value == preferred) {
                ordered.push(preferred.to_string());
            }
        }
        for value in values {
            if value != "PREPAGO" && value != "POSPAGO" {
                ordered.push(value);
            }
        }
        ordered
    } else {
        values
    };

    let mut attribute = XmlNode::new("variation-attribute");
    attribute.attr("attribute-id", attribute_id);
    attribute.attr("variation-attribute-id", attribute_id);
    let mut name = XmlNode::text_node("display-name", display_name);
    name.attr("xml:lang", "x-default");
    attribute.child(name);

    let mut attribute_values = XmlNode::new("variation-attribute-values");
    let mut emitted = std::collections::HashSet::new();
    for value in values {
        let mut formatted = text_value(&value).to_string();
        if attribute_id == "cen_modality" {
            formatted = match formatted.as_str() {
                "PREPAGO" => "Prepago".to_string(),
                "POSPAGO" => "Postpago".to_string(),
                "OTRO" => "Accesorios".to_string(),
                other => other.to_string(),
            };
        }
        if !emitted.insert(formatted.clone()) {
            continue;
        }
        let mut variation_value = XmlNode::new("variation-attribute-value");
        variation_value.attr("value", &formatted);
        let mut display = XmlNode::text_node("display-value", &formatted);
        display.attr("xml:lang", "x-default");
        variation_value.child(display);
        attribute_values.child(variation_value);
    }

    attribute.child(attribute_values);
    attributes.child(attribute);
}

fn push_attribute(custom: &mut XmlNode, id: &str, value: &AttributeValue) {
    let mut attribute = XmlNode::new("custom-attribute");
    attribute.attr("attribute-id", id);
    match value {
        AttributeValue::BareTag => {}
        AttributeValue::Text(text) => attribute.text = text.clone(),
        AttributeValue::Bool(flag) => {
            attribute.text = if *flag {
                "true".to_string()
            } else {
                "false".to_string()
            };
        }
        AttributeValue::List(items) => {
            for item in items {
                attribute.child(XmlNode::text_node("value", item));
            }
        }
    }
    custom.child(attribute);
}

fn concrete_option_node(option: &crate::ni::ProductOption, rules: &Rules) -> XmlNode {
    let mut node = XmlNode::new("option");
    node.attr("option-id", &option.option_id);
    if let Some(sort_mode) = &option.sort_mode {
        node.child(XmlNode::text_node("sort-mode", sort_mode));
    }

    let mut values = XmlNode::new("option-values");
    for value in &option.values {
        let mut option_value = XmlNode::new("option-value");
        option_value.attr("value-id", &value.value_id);
        option_value.attr("default", if value.default { "true" } else { "false" });

        let mut display = XmlNode::text_node("display-value", &value.display);
        display.attr("xml:lang", "x-default");
        option_value.child(display);

        if let Some(modifier) = &value.product_id_modifier {
            option_value.child(XmlNode::text_node("product-id-modifier", modifier));
        }

        let mut prices = XmlNode::new("option-value-prices");
        let mut price = XmlNode::text_node("option-value-price", &value.price);
        price.attr("currency", rules.currency);
        prices.child(price);
        option_value.child(prices);
        values.child(option_value);
    }

    node.child(values);
    node
}

fn shared_option_node(group: &crate::ni::SharedOptionGroup, rules: &Rules) -> XmlNode {
    let mut node = XmlNode::new("product-option");
    node.attr("option-id", group.option_id);

    let mut display = XmlNode::text_node("display-name", group.option_id);
    display.attr("xml:lang", "x-default");
    node.child(display);

    let mut values = XmlNode::new("option-values");
    for value in &group.values {
        let mut option_value = XmlNode::new("option-value");
        option_value.attr("value-id", &value.value_id);
        option_value.attr("default", if value.default { "true" } else { "false" });

        let mut display_value = XmlNode::text_node("display-value", &value.display);
        display_value.attr("xml:lang", "x-default");
        option_value.child(display_value);

        let mut prices = XmlNode::new("option-value-prices");
        let mut price = XmlNode::text_node("option-value-price", &value.price);
        price.attr("currency", rules.currency);
        prices.child(price);
        option_value.child(prices);
        values.child(option_value);
    }

    node.child(values);
    node
}

/// `texto_atributo` at `NI/ni_core_master_sales.py:27-32`.
fn text_value(raw: &str) -> &str {
    if is_empty(raw) { "" } else { raw }
}
