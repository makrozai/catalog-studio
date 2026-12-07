use crate::engine::{GenerateError, dedup_by, derive_category_code, rows_na_only, rows_normalized};
use catalog_countries::effective_rules;
use catalog_countries::rules::{Rules, image_location};
use catalog_domain::normalize::normalizar_marca;
use catalog_domain::{
    ProductRow, Severity, SourceLocation, ValidationFinding, ValidationReport, Workbook, XmlNode,
};
use std::collections::{BTreeSet, HashMap, HashSet};

/// Builds the NI sales `<catalog>` document, mirroring
/// `legacy/NI/ni_core_category_sales.py:9-420`.
pub fn build_sales(
    workbook: &Workbook,
    spec: &CountrySpec,
) -> Result<(XmlNode, ValidationReport), GenerateError> {
    if !spec.source_available {
        return Err(GenerateError::new(
            "UNSUPPORTED_COUNTRY",
            format!("no sales source for {}", spec.country.code()),
        ));
    }

    let rules = effective_rules(spec.country);
    let mut findings = ValidationReport { findings: vec![] };

    let equipment = sheet(workbook, catalog_countries::canonical::CANONICAL_TABS[0])?;
    let planes = sheet(workbook, catalog_countries::canonical::CANONICAL_TABS[1])?;
    let categories_sheet = sheet(workbook, catalog_countries::canonical::CANONICAL_TABS[3])?;

    let (mut products, _) = dedup_by(rows_normalized(equipment), "ITEM_CODE");
    for row in &mut products {
        let path = derive_category_code(row);
        row.set("CATEGORY_CODE", path);
    }

    let (plan_rows, _) = dedup_by(rows_normalized(planes), "ITEM_CODE");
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

    let categories = rows_na_only(categories_sheet);
    let mut hierarchy: HashMap<String, String> = HashMap::new();
    let mut descriptions: HashMap<String, String> = HashMap::new();
    let mut discarded: Vec<String> = Vec::new();

    let deduced = build_hierarchy(
        &categories,
        &mut hierarchy,
        &mut descriptions,
        &mut discarded,
    );
    for code in &discarded {
        findings.findings.push(ValidationFinding {
            code: "CATEGORY_ROW_INVALID",
            severity: Severity::Warning,
            country: Some(spec.country),
            flow: Some("clean"),
            location: SourceLocation::sheet(catalog_countries::canonical::CANONICAL_TABS[3]),
            entity: Some(code.clone()),
            raw_value: None,
            consequence: "the category row does not match its real path, so it is discarded",
            remediation: "fix the CATEGORY_CODE/PARENT_CODE pair in CATEGORY_SALES",
        });
    }

    let mut out_of_tree: BTreeSet<String> = BTreeSet::new();
    prune_unused_deduced_branches(&mut hierarchy, &[&products, &plan_fijo, &plans], &deduced);

    let mut root = XmlNode::new("catalog");
    root.attr(
        "xmlns",
        "http://www.demandware.com/xml/impex/catalog/2006-10-31",
    );
    root.attr("catalog-id", rules.sales_catalog);
    add_header(&mut root, rules);
    add_static_root_category(&mut root);

    for name in sorted_by_depth(&hierarchy) {
        let mut category = XmlNode::new("category");
        category.attr("category-id", &name);
        let mut display = XmlNode::text_node("display-name", &name);
        display.attr("xml:lang", "x-default");
        category.child(display);
        if let Some(description) = descriptions.get(&name) {
            let mut node = XmlNode::text_node("description", description);
            node.attr("xml:lang", "x-default");
            category.child(node);
        }
        category.child(XmlNode::text_node("online-flag", "true"));
        category.child(XmlNode::text_node(
            "parent",
            hierarchy.get(&name).map(String::as_str).unwrap_or("root"),
        ));
        category.child(XmlNode::new("template"));
        category.child(XmlNode::new("page-attributes"));
        add_category_attributes(&mut category);
        root.child(category);
    }

    // Brand categories from FILT_MARCA: one root-level category per distinct
    // normalized brand, whatever sheet the row came from.
    let mut brand_slugs: BTreeSet<String> = BTreeSet::new();
    for row in products.iter().chain(&plan_fijo).chain(&plans) {
        if let Some(slug) = brand_slug(row) {
            brand_slugs.insert(slug);
        }
    }
    for slug in &brand_slugs {
        let mut category = XmlNode::new("category");
        category.attr("category-id", slug);
        let mut display = XmlNode::text_node("display-name", slug);
        display.attr("xml:lang", "x-default");
        category.child(display);
        category.child(XmlNode::text_node("online-flag", "true"));
        category.child(XmlNode::text_node("parent", "root"));
        category.child(XmlNode::new("template"));
        category.child(XmlNode::new("page-attributes"));
        add_category_attributes(&mut category);
        root.child(category);
    }

    // Product assignments, in the reference's five passes.
    let mut assigned: HashSet<(String, String)> = HashSet::new();
    let mut primaries: HashSet<String> = HashSet::new();

    let prepago_pospago: Vec<&ProductRow> = products
        .iter()
        .filter(|row| matches!(row.get("ATTR_CONF_TIPOPRODUCTO"), "PREPAGO" | "POSPAGO"))
        .collect();
    let otros: Vec<&ProductRow> = products
        .iter()
        .filter(|row| row.get("ATTR_CONF_TIPOPRODUCTO") == "OTRO")
        .collect();

    assign(
        &mut root,
        &prepago_pospago,
        "PRODUCT_CODE_TELV2",
        &hierarchy,
        &mut assigned,
        &mut primaries,
        &mut out_of_tree,
    );
    assign(
        &mut root,
        &prepago_pospago,
        "ITEM_CODE",
        &hierarchy,
        &mut assigned,
        &mut primaries,
        &mut out_of_tree,
    );
    assign(
        &mut root,
        &otros,
        "ITEM_CODE",
        &hierarchy,
        &mut assigned,
        &mut primaries,
        &mut out_of_tree,
    );
    assign(
        &mut root,
        &plan_fijo.iter().collect::<Vec<_>>(),
        "ITEM_CODE",
        &hierarchy,
        &mut assigned,
        &mut primaries,
        &mut out_of_tree,
    );
    assign(
        &mut root,
        &plans.iter().collect::<Vec<_>>(),
        "ITEM_CODE",
        &hierarchy,
        &mut assigned,
        &mut primaries,
        &mut out_of_tree,
    );

    // Brand links mirror the id spaces the family passes use: prepago/pospago
    // rows link under PRODUCT_CODE_TELV2 and ITEM_CODE, the rest under
    // ITEM_CODE. A brand category always exists (created above), so no
    // route check applies here.
    for row in &prepago_pospago {
        assign_brand(
            &mut root,
            row,
            "PRODUCT_CODE_TELV2",
            &mut assigned,
            &mut primaries,
        );
        assign_brand(&mut root, row, "ITEM_CODE", &mut assigned, &mut primaries);
    }
    for row in &otros {
        assign_brand(&mut root, row, "ITEM_CODE", &mut assigned, &mut primaries);
    }
    for row in plan_fijo.iter().chain(&plans) {
        assign_brand(&mut root, row, "ITEM_CODE", &mut assigned, &mut primaries);
    }

    for route in &out_of_tree {
        findings.findings.push(ValidationFinding {
            code: "CATEGORY_PATH_UNMATCHED",
            severity: Severity::Warning,
            country: Some(spec.country),
            flow: Some("clean"),
            location: SourceLocation::sheet(catalog_countries::canonical::CANONICAL_TABS[0]),
            entity: Some(route.clone()),
            raw_value: None,
            consequence: "the product is not assigned to this category path",
            remediation: "add the missing CATEGORY_SALES row or fix the product CATEGORY_CODE",
        });
    }

    Ok((root, findings))
}

use catalog_countries::CountrySpec;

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

/// The static `categories` table at `legacy/NI/ni_core_category_sales.py:37-191`,
/// including the ten root refinement definitions in their exact order.
fn add_static_root_category(root: &mut XmlNode) {
    let mut category = XmlNode::new("category");
    category.attr("category-id", "root");
    let mut display = XmlNode::text_node("display-name", "Sales Catalog");
    display.attr("xml:lang", "x-default");
    category.child(display);
    category.child(XmlNode::text_node("online-flag", "true"));
    add_category_attributes(&mut category);

    let mut definitions = XmlNode::new("refinement-definitions");
    for definition in refinement_definitions() {
        definitions.child(definition);
    }
    category.child(definitions);
    root.child(category);
}

fn add_category_attributes(category: &mut XmlNode) {
    let mut attributes = XmlNode::new("custom-attributes");
    for (id, value) in [("enableCompare", "false"), ("showInMenu", "true")] {
        let mut attribute = XmlNode::new("custom-attribute");
        attribute.attr("attribute-id", id);
        attribute.text = value.to_string();
        attributes.child(attribute);
    }
    category.child(attributes);
}

fn refinement_definitions() -> Vec<XmlNode> {
    #[derive(Clone, Copy)]
    struct Definition {
        kind: &'static str,
        bucket_type: &'static str,
        attribute_id: Option<&'static str>,
        system: Option<&'static str>,
        display_name: &'static str,
        value_set: Option<&'static str>,
        sort_mode: &'static str,
        sort_direction: &'static str,
        unbucketed: Option<&'static str>,
        cutoff: &'static str,
    }

    const ATTRIBUTE: &str = "attribute";
    const NONE: &str = "none";
    const SEARCH_RESULT: &str = "search-result";
    const VALUE_COUNT: &str = "value-count";
    const VALUE_NAME: &str = "value-name";
    const DESCENDING: &str = "descending";
    const ASCENDING: &str = "ascending";

    let definitions: [Definition; 10] = [
        Definition {
            kind: ATTRIBUTE,
            bucket_type: NONE,
            attribute_id: Some("attr_tipo_tecnologia"),
            system: Some("false"),
            display_name: "Tipo de plan",
            value_set: Some(SEARCH_RESULT),
            sort_mode: VALUE_COUNT,
            sort_direction: DESCENDING,
            unbucketed: None,
            cutoff: "5",
        },
        Definition {
            kind: ATTRIBUTE,
            bucket_type: NONE,
            attribute_id: Some("attr_conf_modalidad"),
            system: Some("false"),
            display_name: "Modalidad",
            value_set: Some(SEARCH_RESULT),
            sort_mode: VALUE_COUNT,
            sort_direction: DESCENDING,
            unbucketed: None,
            cutoff: "5",
        },
        Definition {
            kind: ATTRIBUTE,
            bucket_type: NONE,
            attribute_id: Some("attr_chars_titulo_internet"),
            system: Some("false"),
            display_name: "Internet",
            value_set: Some(SEARCH_RESULT),
            sort_mode: VALUE_COUNT,
            sort_direction: DESCENDING,
            unbucketed: None,
            cutoff: "5",
        },
        Definition {
            kind: ATTRIBUTE,
            bucket_type: NONE,
            attribute_id: Some("brand"),
            system: Some("true"),
            display_name: "Marca",
            value_set: Some(SEARCH_RESULT),
            sort_mode: VALUE_NAME,
            sort_direction: ASCENDING,
            unbucketed: None,
            cutoff: "5",
        },
        Definition {
            kind: ATTRIBUTE,
            bucket_type: NONE,
            attribute_id: Some("cenPromotions"),
            system: Some("false"),
            display_name: "Promociones",
            value_set: Some(SEARCH_RESULT),
            sort_mode: VALUE_NAME,
            sort_direction: ASCENDING,
            unbucketed: None,
            cutoff: "5",
        },
        Definition {
            kind: "promotion",
            bucket_type: NONE,
            attribute_id: None,
            system: None,
            display_name: "Promociones",
            value_set: None,
            sort_mode: VALUE_COUNT,
            sort_direction: ASCENDING,
            unbucketed: None,
            cutoff: "5",
        },
        Definition {
            kind: ATTRIBUTE,
            bucket_type: "values",
            attribute_id: Some("cen_storage"),
            system: Some("false"),
            display_name: "Capacidad de almacenamiento",
            value_set: Some(SEARCH_RESULT),
            sort_mode: VALUE_NAME,
            sort_direction: ASCENDING,
            unbucketed: Some("show-values"),
            cutoff: "5",
        },
        Definition {
            kind: ATTRIBUTE,
            bucket_type: NONE,
            attribute_id: Some("cen_color"),
            system: Some("false"),
            display_name: "Color",
            value_set: Some(SEARCH_RESULT),
            sort_mode: VALUE_NAME,
            sort_direction: ASCENDING,
            unbucketed: None,
            cutoff: "5",
        },
        Definition {
            kind: ATTRIBUTE,
            bucket_type: NONE,
            attribute_id: Some("cenReleaseYear"),
            system: Some("false"),
            display_name: "Año",
            value_set: Some(SEARCH_RESULT),
            sort_mode: VALUE_NAME,
            sort_direction: ASCENDING,
            unbucketed: None,
            cutoff: "5",
        },
        Definition {
            kind: "price",
            bucket_type: NONE,
            attribute_id: None,
            system: None,
            display_name: "Precio",
            value_set: None,
            sort_mode: VALUE_COUNT,
            sort_direction: ASCENDING,
            unbucketed: None,
            cutoff: "0",
        },
    ];

    definitions
        .iter()
        .map(|definition| {
            let mut node = XmlNode::new("refinement-definition");
            node.attr("type", definition.kind);
            node.attr("bucket-type", definition.bucket_type);
            if let Some(attribute_id) = definition.attribute_id {
                node.attr("attribute-id", attribute_id);
            }
            if let Some(system) = definition.system {
                node.attr("system", system);
            }

            let mut display = XmlNode::text_node("display-name", definition.display_name);
            display.attr("xml:lang", "x-default");
            node.child(display);

            if let Some(value_set) = definition.value_set {
                node.child(XmlNode::text_node("value-set", value_set));
            }
            node.child(XmlNode::text_node("sort-mode", definition.sort_mode));
            node.child(XmlNode::text_node(
                "sort-direction",
                definition.sort_direction,
            ));
            if let Some(unbucketed) = definition.unbucketed {
                node.child(XmlNode::text_node("unbucketed-values-mode", unbucketed));
            }
            node.child(XmlNode::text_node("cutoff-threshold", definition.cutoff));
            node
        })
        .collect()
}

fn add_header(root: &mut XmlNode, rules: &Rules) {
    let mut header = XmlNode::new("header");
    let mut image_settings = XmlNode::new("image-settings");

    image_settings.child(image_location(rules));

    let mut view_types = XmlNode::new("view-types");
    for view_type in ["large", "medium", "small", "swatch"] {
        view_types.child(XmlNode::text_node("view-type", view_type));
    }
    image_settings.child(view_types);
    image_settings.child(XmlNode::text_node("alt-pattern", "${productname}"));
    image_settings.child(XmlNode::text_node("title-pattern", "${productname}"));

    header.child(image_settings);
    root.child(header);
}

/// `filas_validas_de_categorias` at `legacy/NI/ni_core_category_sales.py:196-238`:
/// a row is valid when its `CATEGORY_CODE` is exactly the chain of parent codes
/// up to the root followed by its own `NAME`. Returns the branches that only
/// exist as a `PARENT_CODE` (the deduced ones).
pub fn build_hierarchy(
    categories: &[ProductRow],
    hierarchy: &mut HashMap<String, String>,
    descriptions: &mut HashMap<String, String>,
    discarded: &mut Vec<String>,
) -> BTreeSet<String> {
    let mut code_of: HashMap<String, String> = HashMap::new();
    let mut parent_of: HashMap<String, Option<String>> = HashMap::new();

    for row in categories {
        let name = row.get("NAME").trim().to_string();
        let code = row
            .get("CATEGORY_CODE")
            .trim()
            .trim_matches('/')
            .to_string();
        let parent_raw = row.get("PARENT_CODE").trim().to_string();
        let parent = if parent_raw.is_empty() {
            None
        } else {
            Some(parent_raw)
        };

        let segments: Vec<&str> = code.split('/').collect();
        let last = segments.last().copied().unwrap_or("");
        let previous = if segments.len() > 1 {
            Some(segments[segments.len() - 2])
        } else {
            None
        };

        if last == name && parent.as_deref() == previous {
            code_of.insert(name.clone(), code);
            parent_of.insert(name.clone(), parent);
        } else {
            discarded.push(format!("{code} -> {name}"));
        }
    }

    let route = |start: &str| -> String {
        let mut chain: Vec<String> = Vec::new();
        let mut visited: HashSet<String> = HashSet::new();
        let mut current = start.to_string();
        while !current.is_empty() && visited.insert(current.clone()) {
            let next = parent_of.get(&current).cloned().flatten();
            chain.push(current.clone());
            current = next.unwrap_or_default();
        }
        chain.reverse();
        chain.join("/")
    };

    for (name, code) in &code_of {
        if route(name) == *code {
            let parent = parent_of
                .get(name)
                .cloned()
                .flatten()
                .unwrap_or_else(|| "root".to_string());
            hierarchy.insert(name.clone(), parent);
        } else {
            discarded.push(format!("{code} -> {name}"));
        }
    }

    for row in categories {
        let name = row.get("NAME").trim().to_string();
        if !hierarchy.contains_key(&name) {
            continue;
        }
        let description = row.get("DESCRIPTION");
        if !description.trim().is_empty() {
            descriptions.insert(name, description.to_string());
        }
    }

    // Branches that only appear as a PARENT_CODE hang from root
    // (`legacy/NI/ni_core_category_sales.py:260-264`).
    let mut deduced: BTreeSet<String> = BTreeSet::new();
    let parents: Vec<String> = categories
        .iter()
        .map(|row| row.get("PARENT_CODE").trim().to_string())
        .filter(|parent| !parent.is_empty())
        .collect();
    for parent in parents {
        if !hierarchy.contains_key(&parent) {
            hierarchy.insert(parent.clone(), "root".to_string());
            deduced.insert(parent);
        }
    }

    deduced
}

/// Drops whole deduced branches that no product uses
/// (`legacy/NI/ni_core_category_sales.py:268-288`).
fn prune_unused_deduced_branches(
    hierarchy: &mut HashMap<String, String>,
    product_sets: &[&[ProductRow]],
    deduced: &BTreeSet<String>,
) {
    let used_roots: HashSet<String> = product_sets
        .iter()
        .flat_map(|rows| rows.iter())
        .flat_map(|row| row.get("CATEGORY_CODE").split('\n'))
        .filter_map(|route| route.split('/').find(|segment| !segment.trim().is_empty()))
        .map(|segment| segment.trim().to_string())
        .collect();

    let branch_root = |start: &str, hierarchy: &HashMap<String, String>| -> String {
        let mut current = start.to_string();
        let mut visited: HashSet<String> = HashSet::new();
        while let Some(parent) = hierarchy.get(&current) {
            if parent == "root" || !visited.insert(current.clone()) {
                break;
            }
            current = parent.clone();
        }
        current
    };

    let unused: BTreeSet<String> = deduced
        .iter()
        .filter(|branch| !used_roots.contains(*branch))
        .cloned()
        .collect();

    if unused.is_empty() {
        return;
    }

    let to_remove: Vec<String> = hierarchy
        .keys()
        .filter(|name| unused.contains(&branch_root(name, hierarchy)))
        .cloned()
        .collect();

    for name in to_remove {
        hierarchy.remove(&name);
    }
}

fn sorted_by_depth(hierarchy: &HashMap<String, String>) -> Vec<String> {
    let depth = |start: &str| -> usize {
        let mut levels = 0;
        let mut visited = HashSet::new();
        let mut current = start.to_string();
        while let Some(parent) = hierarchy.get(&current) {
            if !visited.insert(current.clone()) {
                break;
            }
            current = parent.clone();
            levels += 1;
        }
        levels
    };

    let mut names: Vec<String> = hierarchy.keys().cloned().collect();
    names.sort_by(|left, right| depth(left).cmp(&depth(right)).then_with(|| left.cmp(right)));
    names
}

/// The normalized FILT_MARCA brand of a row, or `None` when the cell holds
/// no brand (empty or `vacio` after normalization).
fn brand_slug(row: &ProductRow) -> Option<String> {
    if !row.has("FILT_MARCA") {
        return None;
    }
    let raw = row.get("FILT_MARCA").trim();
    if raw.is_empty() || raw.eq_ignore_ascii_case("vacio") {
        return None;
    }
    let slug = normalizar_marca(raw);
    if slug.is_empty() { None } else { Some(slug) }
}

/// Links one product to its brand category under `column`'s id space,
/// sharing the `assigned`/`primaries` bookkeeping with `assign`.
fn assign_brand(
    root: &mut XmlNode,
    row: &ProductRow,
    column: &str,
    assigned: &mut HashSet<(String, String)>,
    primaries: &mut HashSet<String>,
) {
    let Some(slug) = brand_slug(row) else {
        return;
    };
    let product_id = row.get(column).to_string();
    if product_id.is_empty() {
        return;
    }
    if !assigned.insert((slug.clone(), product_id.clone())) {
        return;
    }
    let mut assignment = XmlNode::new("category-assignment");
    assignment.attr("category-id", &slug);
    assignment.attr("product-id", &product_id);
    if primaries.insert(product_id.clone()) {
        assignment.child(XmlNode::text_node("primary-flag", "true"));
    }
    root.child(assignment);
}

#[allow(clippy::too_many_arguments)]
fn assign(
    root: &mut XmlNode,
    rows: &[&ProductRow],
    column: &str,
    hierarchy: &HashMap<String, String>,
    assigned: &mut HashSet<(String, String)>,
    primaries: &mut HashSet<String>,
    out_of_tree: &mut BTreeSet<String>,
) {
    for row in rows {
        let product_id = row.get(column).to_string();
        if product_id.is_empty() {
            continue;
        }
        for category in categories_of_product(row.get("CATEGORY_CODE"), hierarchy, out_of_tree) {
            if !assigned.insert((category.clone(), product_id.clone())) {
                continue;
            }
            let mut assignment = XmlNode::new("category-assignment");
            assignment.attr("category-id", &category);
            assignment.attr("product-id", &product_id);
            if primaries.insert(product_id.clone()) {
                assignment.child(XmlNode::text_node("primary-flag", "true"));
            }
            root.child(assignment);
        }
    }
}

/// `categorias_de_producto` at `legacy/NI/ni_core_category_sales.py:350-376`: every
/// cell may hold several `/`-separated paths separated by newlines; each leaf
/// expands to its full chain, and a path that does not exist exactly in the
/// tree is skipped and reported.
pub fn categories_of_product(
    category_code: &str,
    hierarchy: &HashMap<String, String>,
    out_of_tree: &mut BTreeSet<String>,
) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    if category_code.trim().is_empty() {
        return result;
    }

    for route in category_code.split('\n') {
        let segments: Vec<&str> = route
            .split('/')
            .map(str::trim)
            .filter(|segment| !segment.is_empty())
            .collect();
        if segments.is_empty() {
            continue;
        }
        let leaf = segments[segments.len() - 1];
        let chain = chain_of(leaf, hierarchy);
        if !hierarchy.contains_key(leaf) || chain != segments {
            out_of_tree.insert(segments.join("/"));
            continue;
        }
        for category in chain {
            if !result.contains(&category) {
                result.push(category.to_string());
            }
        }
    }

    result
}

/// `cadena_de_categorias`: the category and all its ancestors, most general
/// first, stopping before `root`.
pub fn chain_of(leaf: &str, hierarchy: &HashMap<String, String>) -> Vec<String> {
    let mut chain: Vec<String> = Vec::new();
    let mut current = leaf.to_string();
    while !current.is_empty() && current != "root" && !chain.contains(&current) {
        chain.push(current.clone());
        current = hierarchy.get(&current).cloned().unwrap_or_default();
    }
    chain.reverse();
    chain
}
