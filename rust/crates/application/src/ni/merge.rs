//! The NI master merge: fold the baseline's manual settings into the
//! generated catalog, with the Sheet winning on everything it generates.
//!
//! Port of `NI/ni_staging_merge.py:111-178` and its helpers (`texto_attr`
//! `:83-90`, `custom_attrs` `:93-97`, `completar_atributos` `:156-178`).
//! The reference is the authority for ordering and for the "generated wins
//! even if empty" rule.

use catalog_countries::ni_order::ORDEN_PRODUCTO;
use catalog_domain::xml_tree::{by_id, has_children, insert_in_order, replace};
use catalog_domain::{MasterReport, XmlNode};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Merges the baseline's manual settings into a copy of `generated`.
///
/// Returns the new tree — both inputs stay untouched — plus the decision
/// report. Baseline-only products are reported but never added; generated
/// products are never removed.
pub fn merge_master(generated: &XmlNode, baseline: &XmlNode) -> (XmlNode, MasterReport) {
    let mut out = generated.clone();

    // Index both sides by product id. The baseline keeps node references
    // (`by_id`); the generated tree is mutated in place, so its side carries
    // child positions instead — `by_id` only lends shared references.
    let stg_index = by_id(baseline, "product", "product-id");
    let gen_slots = positions_by_id(&out, "product", "product-id");

    let gen_pids: BTreeSet<&str> = gen_slots.iter().map(|(id, _)| id.as_str()).collect();
    let stg_pids: BTreeSet<&str> = stg_index.iter().map(|(id, _)| id.as_str()).collect();

    let mut report = MasterReport {
        solo_staging: stg_pids
            .difference(&gen_pids)
            .map(|pid| pid.to_string())
            .collect(),
        solo_generado: gen_pids
            .difference(&stg_pids)
            .map(|pid| pid.to_string())
            .collect(),
        ..MasterReport::default()
    };

    // Sorted intersection (`:121`). Both maps are lookups only: iteration
    // order comes from the BTreeSets above, never from a HashMap.
    let gen_pos: HashMap<&str, usize> = gen_slots
        .iter()
        .map(|(id, pos)| (id.as_str(), *pos))
        .collect();
    let stg_by_pid: HashMap<&str, &XmlNode> = stg_index
        .iter()
        .map(|(id, node)| (id.as_str(), *node))
        .collect();

    for &pid in gen_pids.intersection(&stg_pids) {
        let generated_product = &mut out.children[gen_pos[pid]];
        let stg = stg_by_pid[pid];

        // `:124-127` — baseline images replace the generated ones when the
        // baseline element has child content (`tiene_contenido`).
        if let Some(images) = child_named(stg, "images")
            && has_children(images)
        {
            replace(generated_product, ORDEN_PRODUCTO, images.clone());
            report.imagenes_de_staging.push(pid.to_string());
        }

        // `:129-132` — same rule for the SEO page attributes.
        if let Some(seo) = child_named(stg, "page-attributes")
            && has_children(seo)
        {
            replace(generated_product, ORDEN_PRODUCTO, seo.clone());
            report.seo_de_staging.push(pid.to_string());
        }

        // `:134-137` — classification copies on non-blank *text*, not on
        // child content.
        if let Some(classification) = child_named(stg, "classification-category")
            && !classification.text.trim().is_empty()
        {
            replace(generated_product, ORDEN_PRODUCTO, classification.clone());
            report.classification_de_staging.push(pid.to_string());
        }

        // `:139-140` — baseline attributes the Sheet does not generate.
        for attr_id in completar_atributos(generated_product, stg) {
            report
                .atributos_de_staging
                .entry(attr_id)
                .or_default()
                .push(pid.to_string());
        }

        // `:142-150` — report-only: what the Sheet changes versus the
        // baseline, computed *after* completion so it only lists attributes
        // the generated XML carries.
        let attrs_gen = custom_attrs(generated_product);
        let attrs_stg = custom_attrs(stg);
        for (attr, gen_value) in &attrs_gen {
            let stg_value = attrs_stg.get(attr).map(String::as_str).unwrap_or("");
            if gen_value.as_str() != stg_value {
                report
                    .diferencias_atributos
                    .entry(attr.clone())
                    .or_default()
                    .push(pid.to_string());
            }
        }

        // `:148-150` — `online-flag` is never copied from the baseline; it is
        // only reported, and the comparison is raw untrimmed text.
        if let (Some(generated_flag), Some(baseline_flag)) = (
            child_named(generated_product, "online-flag"),
            child_named(stg, "online-flag"),
        ) && generated_flag.text != baseline_flag.text
        {
            report.online_flag_distinto.push(pid.to_string());
        }
    }

    // `:152` — keys come out ordered from the BTreeMap; the reference also
    // sorts each pid list (they are appended in sorted order already).
    for pids in report.atributos_de_staging.values_mut() {
        pids.sort();
    }

    (out, report)
}

/// Copies the baseline's custom attributes the generated product does not
/// carry — an attribute the Sheet generates wins even when its value is
/// blank — and whose own value is non-blank. Returns the copied ids in
/// baseline document order (`NI/ni_staging_merge.py:156-178`).
fn completar_atributos(generated_product: &mut XmlNode, stg: &XmlNode) -> Vec<String> {
    let Some(stg_attrs) = child_named(stg, "custom-attributes") else {
        return Vec::new();
    };

    let mut existentes: HashSet<String> = child_named(generated_product, "custom-attributes")
        .map(|container| {
            container
                .children
                .iter()
                .filter(|attr| attr.name == "custom-attribute")
                .filter_map(|attr| attr_of(attr, "attribute-id").map(String::from))
                .collect()
        })
        .unwrap_or_default();

    let mut copied = Vec::new();
    for attr in stg_attrs
        .children
        .iter()
        .filter(|child| child.name == "custom-attribute")
    {
        // `attribute-id` is required by the catalog XSD; a generated product
        // never carries an id-less attribute either.
        let Some(attr_id) = attr_of(attr, "attribute-id") else {
            continue;
        };
        if existentes.contains(attr_id) || texto_attr(attr).trim().is_empty() {
            continue;
        }
        if child_named(generated_product, "custom-attributes").is_none() {
            insert_in_order(
                generated_product,
                ORDEN_PRODUCTO,
                XmlNode::new("custom-attributes"),
            );
        }
        let container = generated_product
            .children
            .iter_mut()
            .find(|child| child.name == "custom-attributes")
            .expect("custom-attributes container ensured above");
        container.child(attr.clone());
        existentes.insert(attr_id.to_string());
        copied.push(attr_id.to_string());
    }
    copied
}

/// The comparable value of a `custom-attribute`: `<value>` children joined
/// with `\n` (each trimmed), otherwise the element's own trimmed text, with
/// line endings normalized — `NI/ni_staging_merge.py:83-90`.
fn texto_attr(node: &XmlNode) -> String {
    let texts: Vec<&str> = node
        .children
        .iter()
        .filter(|child| child.name == "value")
        .map(|value| value.text.trim())
        .collect();
    let text = if texts.is_empty() {
        node.text.trim().to_string()
    } else {
        texts.join("\n")
    };
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// The `custom-attribute` children of a `custom-attributes` container as
/// `attribute-id -> texto_attr` (`NI/ni_staging_merge.py:93-97`).
fn custom_attrs(node: &XmlNode) -> BTreeMap<String, String> {
    let Some(container) = child_named(node, "custom-attributes") else {
        return BTreeMap::new();
    };
    container
        .children
        .iter()
        .filter(|child| child.name == "custom-attribute")
        .filter_map(|attr| Some((attr_of(attr, "attribute-id")?.to_string(), texto_attr(attr))))
        .collect()
}

/// The first direct child named `name` — the reference's `el.find(q(tag))`.
fn child_named<'a>(node: &'a XmlNode, name: &str) -> Option<&'a XmlNode> {
    node.children.iter().find(|child| child.name == name)
}

/// The value of attribute `key` — the reference's `el.get(key)`.
fn attr_of<'a>(node: &'a XmlNode, key: &str) -> Option<&'a str> {
    node.attributes
        .iter()
        .find(|(candidate, _)| candidate == key)
        .map(|(_, value)| value.as_str())
}

/// `by_id`'s positional counterpart: the child index of each `element`
/// carrying `attribute`, in document order with the last duplicate winning —
/// the Python dict semantics of `NI/ni_staging_merge.py:79-80`. `by_id` only
/// lends shared references, but the merge mutates the generated tree in
/// place, so that side needs indices.
fn positions_by_id(root: &XmlNode, element: &str, attribute: &str) -> Vec<(String, usize)> {
    let mut slots: Vec<(String, usize)> = Vec::new();
    for (index, child) in root.children.iter().enumerate() {
        if child.name != element {
            continue;
        }
        let Some(id) = attr_of(child, attribute) else {
            continue;
        };
        // The entry keeps its first position (document order); only the
        // index moves to the last duplicate, which is the node the reference
        // dictionary would hand out.
        if let Some(pos) = slots.iter().position(|(slot, _)| slot == id) {
            slots[pos].1 = index;
        } else {
            slots.push((id.to_string(), index));
        }
    }
    slots
}
