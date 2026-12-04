//! The NI merge engine: fold the baseline's manual settings into the
//! generated master and sales catalogs, with the Sheet winning on everything
//! it generates.
//!
//! Master port of `legacy/NI/ni_staging_merge.py:111-178` (+ helpers `:83-97`),
//! sales port of `:214-318` (+ helpers `:183-211`, `:104-106`). The
//! reference is the authority for ordering and for the "generated wins even
//! if empty" rule.

use crate::merge_review::{Decision, DecisionJournal, EntityId, MergeSource, ProposedChange};
use catalog_countries::ni_order::{ORDEN_CATEGORIA, ORDEN_PRODUCTO};
use catalog_domain::normalize::strip_to_ascii;
use catalog_domain::xml_tree::{by_id, has_children, insert_in_order, replace};
use catalog_domain::{MasterReport, SalesReport, XmlDocument, XmlNode, to_xml_string};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Merges the baseline's manual settings into a copy of `generated`.
///
/// Returns the new tree — both inputs stay untouched — plus the decision
/// report. Baseline-only products are reported but never added; generated
/// products are never removed. Every change is approved: this is the
/// Stage 4A behavior.
pub fn merge_master(generated: &XmlNode, baseline: &XmlNode) -> (XmlNode, MasterReport) {
    let mut decide = |_: &ProposedChange| Decision::Approved;
    let mut journal = DecisionJournal::new(&mut decide);
    merge_master_decided(generated, baseline, &mut journal)
}

/// [`merge_master`] with every application site routed through `journal`.
///
/// The report lists only what was applied, so a rejected change disappears
/// from it; the journal holds every asked change with its decision.
pub fn merge_master_decided(
    generated: &XmlNode,
    baseline: &XmlNode,
    journal: &mut DecisionJournal<'_>,
) -> (XmlNode, MasterReport) {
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
            let change = node_change(
                MergeSource::Master,
                EntityId::Product(pid.to_string()),
                "images",
                child_named(generated_product, "images"),
                images,
            );
            if journal.ask(change) == Decision::Approved {
                replace(generated_product, ORDEN_PRODUCTO, images.clone());
                report.imagenes_de_staging.push(pid.to_string());
            }
        }

        // `:129-132` — same rule for the SEO page attributes.
        if let Some(seo) = child_named(stg, "page-attributes")
            && has_children(seo)
        {
            let change = node_change(
                MergeSource::Master,
                EntityId::Product(pid.to_string()),
                "page-attributes",
                child_named(generated_product, "page-attributes"),
                seo,
            );
            if journal.ask(change) == Decision::Approved {
                replace(generated_product, ORDEN_PRODUCTO, seo.clone());
                report.seo_de_staging.push(pid.to_string());
            }
        }

        // `:134-137` — classification copies on non-blank *text*, not on
        // child content.
        if let Some(classification) = child_named(stg, "classification-category")
            && !classification.text.trim().is_empty()
        {
            let change = text_change(
                MergeSource::Master,
                EntityId::Product(pid.to_string()),
                "classification-category",
                child_named(generated_product, "classification-category"),
                &classification.text,
            );
            if journal.ask(change) == Decision::Approved {
                replace(generated_product, ORDEN_PRODUCTO, classification.clone());
                report.classification_de_staging.push(pid.to_string());
            }
        }

        // `:139-140` — baseline attributes the Sheet does not generate.
        for attr_id in completar_atributos(generated_product, stg, pid, journal) {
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

/// Merges the baseline's sales catalog into a copy of `generated`, using
/// `merged_master` for product membership and brand rules.
///
/// Returns the new tree — inputs stay untouched — plus the sales decision
/// report. Reference: `legacy/NI/ni_staging_merge.py:214-318`. Every change is
/// approved: this is the Stage 4A behavior.
pub fn merge_sales(
    generated: &XmlNode,
    baseline: &XmlNode,
    merged_master: &XmlNode,
) -> (XmlNode, SalesReport) {
    let mut decide = |_: &ProposedChange| Decision::Approved;
    let mut journal = DecisionJournal::new(&mut decide);
    merge_sales_decided(generated, baseline, merged_master, &mut journal)
}

/// [`merge_sales`] with every application site routed through `journal`.
///
/// The report lists only what was applied: a rejected baseline-only category
/// leaves both `categorias_de_staging` and the output's category set, and a
/// rejected text change keeps its category out of
/// `categorias_con_textos_de_staging` when nothing else applied.
pub fn merge_sales_decided(
    generated: &XmlNode,
    baseline: &XmlNode,
    merged_master: &XmlNode,
    journal: &mut DecisionJournal<'_>,
) -> (XmlNode, SalesReport) {
    let mut out = generated.clone();
    let mut report = SalesReport::default();

    // Index both sides by category id: the baseline keeps node references
    // (`by_id`), the generated side keeps child positions (`positions_by_id`)
    // because it is mutated in place. `categorias` is the union that
    // `agregar` uses to reject assignments to unknown categories (`:259`).
    let gen_positions = positions_by_id(&out, "category", "category-id");
    let stg_index = by_id(baseline, "category", "category-id");
    let gen_ids: BTreeSet<&str> = gen_positions.iter().map(|(id, _)| id.as_str()).collect();
    let stg_ids: BTreeSet<&str> = stg_index.iter().map(|(id, _)| id.as_str()).collect();
    let mut categorias: BTreeSet<String> = gen_ids
        .iter()
        .chain(stg_ids.iter())
        .map(|id| (*id).to_string())
        .collect();
    let productos_master: BTreeSet<String> = by_id(merged_master, "product", "product-id")
        .into_iter()
        .map(|(id, _)| id)
        .collect();

    // Lookups only: every iteration order below comes from the sorted sets
    // or from document order, never from a HashMap.
    let gen_pos: HashMap<&str, usize> = gen_positions
        .iter()
        .map(|(id, pos)| (id.as_str(), *pos))
        .collect();
    let stg_by_cid: HashMap<&str, &XmlNode> = stg_index
        .iter()
        .map(|(id, node)| (id.as_str(), *node))
        .collect();

    // 1) Common categories in sorted order (`:223`). `root` is exempt: only
    //    its refinement signature is compared and the generated side stays
    //    (`:225-228`).
    for &cid in gen_ids.intersection(&stg_ids) {
        let stg = stg_by_cid[cid];
        if cid == "root" {
            if refinements(&out.children[gen_pos[cid]]) != refinements(stg) {
                report.refinements_distintos.push(cid.to_string());
            }
            continue;
        }
        let generated_category = &mut out.children[gen_pos[cid]];
        // The category joins the report when it had no reviewable text
        // change at all (approve-all parity for the degenerate case) or when
        // at least one of its text changes was applied.
        let mut had_change = false;
        let mut applied_any = false;

        // Baseline display-names replace every generated one and go to the
        // front in baseline order (`:229-234` — direct insert, not in order).
        let nombres: Vec<XmlNode> = stg
            .children
            .iter()
            .filter(|child| child.name == "display-name")
            .cloned()
            .collect();
        if !nombres.is_empty() {
            let actuales: Vec<&XmlNode> = generated_category
                .children
                .iter()
                .filter(|child| child.name == "display-name")
                .collect();
            let change = names_change(EntityId::Category(cid.to_string()), &actuales, &nombres);
            had_change = true;
            if journal.ask(change) == Decision::Approved {
                generated_category
                    .children
                    .retain(|child| child.name != "display-name");
                for (i, nombre) in nombres.into_iter().enumerate() {
                    generated_category.children.insert(i, nombre);
                }
                applied_any = true;
            }
        }

        // Baseline SEO replaces the generated page-attributes when it has
        // children (`:235-237`).
        if let Some(seo) = child_named(stg, "page-attributes")
            && has_children(seo)
        {
            let change = node_change(
                MergeSource::Sales,
                EntityId::Category(cid.to_string()),
                "page-attributes",
                child_named(generated_category, "page-attributes"),
                seo,
            );
            had_change = true;
            if journal.ask(change) == Decision::Approved {
                replace(generated_category, ORDEN_CATEGORIA, seo.clone());
                applied_any = true;
            }
        }

        // Baseline custom attributes win per id: the generated entry is
        // removed, then the baseline copy is appended (`:238-248`).
        if let Some(attrs_stg) = child_named(stg, "custom-attributes")
            && has_children(attrs_stg)
        {
            // Snapshot of the generated values: the "old" side of every
            // per-attribute decision, taken before any push mutates them.
            let attrs_gen = custom_attrs(generated_category);
            for attr in attrs_stg
                .children
                .iter()
                .filter(|child| child.name == "custom-attribute")
            {
                // The XSD requires `attribute-id`; an id-less baseline copy
                // has no identity to key a decision on, so it is applied
                // exactly as the reference does.
                let Some(attr_id) = attr_of(attr, "attribute-id") else {
                    push_custom_attribute(generated_category, None, attr);
                    continue;
                };
                let change = ProposedChange {
                    source: MergeSource::Sales,
                    entity: EntityId::Category(cid.to_string()),
                    attribute: format!("custom-attribute:{attr_id}"),
                    kind: if attrs_gen.contains_key(attr_id) {
                        "updated"
                    } else {
                        "added"
                    },
                    old: attrs_gen.get(attr_id).cloned().unwrap_or_default(),
                    proposed: texto_attr(attr),
                };
                had_change = true;
                if journal.ask(change) != Decision::Approved {
                    continue;
                }
                push_custom_attribute(
                    generated_category,
                    attrs_gen.contains_key(attr_id).then_some(attr_id),
                    attr,
                );
                applied_any = true;
            }
        }

        if !had_change || applied_any {
            report
                .categorias_con_textos_de_staging
                .push(cid.to_string());
        }
    }

    // 2) Baseline-only categories after the last generated category, in
    //    baseline document order; the report list itself is sorted and
    //    lists only the applied ones (`:251-258`).
    let posicion = out
        .children
        .iter()
        .rposition(|child| child.name == "category")
        .map_or(out.children.len(), |index| index + 1);
    let solo: Vec<(&str, &XmlNode)> = stg_index
        .iter()
        .filter(|(id, _)| !gen_ids.contains(id.as_str()))
        .map(|(id, node)| (id.as_str(), *node))
        .collect();
    let mut applied: Vec<String> = Vec::new();
    let mut rejected: Vec<String> = Vec::new();
    for (id, node) in &solo {
        let change = ProposedChange {
            source: MergeSource::Sales,
            entity: EntityId::Category((*id).to_string()),
            attribute: "category".to_string(),
            kind: "added",
            old: String::new(),
            proposed: serialize(node),
        };
        if journal.ask(change) == Decision::Approved {
            applied.push((*id).to_string());
        } else {
            rejected.push((*id).to_string());
        }
    }
    applied.sort();
    let applied_set: HashSet<String> = applied.iter().cloned().collect();
    report.categorias_de_staging = applied;
    // A rejected category leaves the output's category set, so no later step
    // can propose an assignment to a category the bundle does not contain.
    for id in rejected {
        categorias.remove(&id);
    }
    let mut insert_at = posicion;
    for (id, node) in solo {
        if applied_set.contains(id) {
            out.children.insert(insert_at, node.clone());
            insert_at += 1;
        }
    }

    // Assignments already present in the generated file (`:261`).
    let mut asignaciones: BTreeSet<(String, String)> = out
        .children
        .iter()
        .filter(|child| child.name == "category-assignment")
        .filter_map(|child| {
            Some((
                attr_of(child, "category-id")?.to_string(),
                attr_of(child, "product-id")?.to_string(),
            ))
        })
        .collect();

    // Keys already asked of the journal. A rejected key never enters
    // `asignaciones`, and sales step 5 re-reaches brand assignments, so this
    // set is what keeps one decision per identical key (`agregar`).
    let mut preguntadas: BTreeSet<(String, String)> = BTreeSet::new();

    // 3) Fallback: master products with no assignment inherit the baseline's
    //    (`:270-281`). `asignados` is a snapshot taken before the loop, so a
    //    product may inherit several categories; only the first assignment
    //    flagged primary keeps the flag (`con_primaria`).
    let asignados: BTreeSet<String> = asignaciones.iter().map(|(_, pid)| pid.clone()).collect();
    let mut con_primaria: BTreeSet<String> = BTreeSet::new();
    for asig in baseline
        .children
        .iter()
        .filter(|child| child.name == "category-assignment")
    {
        let (Some(pid), Some(cid)) = (attr_of(asig, "product-id"), attr_of(asig, "category-id"))
        else {
            continue;
        };
        if productos_master.contains(pid) && !asignados.contains(pid) {
            let primaria =
                child_named(asig, "primary-flag").is_some() && !con_primaria.contains(pid);
            if agregar(
                &mut out,
                &mut asignaciones,
                &mut preguntadas,
                &categorias,
                cid,
                pid,
                primaria,
                journal,
            ) {
                report
                    .fallback_staging
                    .entry(pid.to_string())
                    .or_default()
                    .push(cid.to_string());
                if primaria {
                    con_primaria.insert(pid.to_string());
                }
            }
        }
    }

    // 4) Baseline assignments to baseline-only categories, for master
    //    products only, formatted `cid:pid` in baseline document order
    //    (`:283-288`).
    for asig in baseline
        .children
        .iter()
        .filter(|child| child.name == "category-assignment")
    {
        let (Some(pid), Some(cid)) = (attr_of(asig, "product-id"), attr_of(asig, "category-id"))
        else {
            continue;
        };
        if report.categorias_de_staging.iter().any(|solo| solo == cid)
            && productos_master.contains(pid)
            && agregar(
                &mut out,
                &mut asignaciones,
                &mut preguntadas,
                &categorias,
                cid,
                pid,
                false,
                journal,
            )
        {
            report.asignaciones_de_staging.push(format!("{cid}:{pid}"));
        }
    }

    // 5) Brand categories (`:290-312`).
    let mut padre_de: BTreeMap<String, String> = BTreeMap::new();
    for cid in &categorias {
        // The generated category wins over the baseline's parent (`:293`).
        let elemento = gen_pos
            .get(cid.as_str())
            .map(|pos| &out.children[*pos])
            .or_else(|| stg_by_cid.get(cid.as_str()).copied());
        let padre = match elemento.and_then(|node| child_named(node, "parent")) {
            Some(parent) => parent.text.trim().to_string(),
            None => "root".to_string(),
        };
        padre_de.insert(cid.clone(), padre);
    }
    let mut asignado_a: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (cid, pid) in &asignaciones {
        asignado_a
            .entry(pid.clone())
            .or_default()
            .insert(cid.clone());
    }

    let marcas = marcas_de_productos(merged_master);
    for pid in asignado_a.keys() {
        let Some(marca) = marcas.get(pid) else {
            continue;
        };
        if !categorias.contains(marca) || !stg_ids.contains(marca.as_str()) {
            continue;
        }
        let padre = padre_de.get(marca).map(String::as_str).unwrap_or("root");
        if padre != "root" && !asignado_a[pid].contains(padre) {
            continue;
        }
        agregar(
            &mut out,
            &mut asignaciones,
            &mut preguntadas,
            &categorias,
            marca,
            pid,
            false,
            journal,
        );
    }
    for (cid, pid) in &asignaciones {
        if marcas.values().any(|slug| slug == cid)
            && stg_ids.contains(cid.as_str())
            && marcas.get(pid).is_some_and(|slug| slug == cid)
        {
            report
                .marcas
                .entry(cid.clone())
                .or_default()
                .push(pid.clone());
        }
    }
    for pids in report.marcas.values_mut() {
        pids.sort();
    }

    // The XSD wants assignments after categories/products: move them to the
    // end preserving their relative order (`:314-317`).
    let (assignments, rest): (Vec<XmlNode>, Vec<XmlNode>) = out
        .children
        .into_iter()
        .partition(|child| child.name == "category-assignment");
    out.children = rest;
    out.children.extend(assignments);

    (out, report)
}

/// Appends a `<category-assignment>` when the pair is new and the category
/// exists in the union (`agregar`, `legacy/NI/ni_staging_merge.py:263-268`). The
/// pair is a change: a rejected one is not appended, not recorded in
/// `asignaciones`, and therefore never reported.
/// One category assignment through the journal. The two key sets stay
/// separate parameters because they answer different questions: applied
/// (approved and written) vs asked (seen by the decider at least once).
#[allow(clippy::too_many_arguments)]
fn agregar(
    out: &mut XmlNode,
    asignaciones: &mut BTreeSet<(String, String)>,
    preguntadas: &mut BTreeSet<(String, String)>,
    categorias: &BTreeSet<String>,
    categoria: &str,
    producto: &str,
    primaria: bool,
    journal: &mut DecisionJournal<'_>,
) -> bool {
    let clave = (categoria.to_string(), producto.to_string());
    if asignaciones.contains(&clave) || !categorias.contains(categoria) {
        return false;
    }
    // One ask per key per merge: a rejected key is not in `asignaciones`,
    // and step 5 re-reaches brand assignments, so the asked-set stops an
    // identical key from being re-proposed (Stage 4B review minor).
    if !preguntadas.insert(clave) {
        return false;
    }
    let change = ProposedChange {
        source: MergeSource::Sales,
        entity: EntityId::Product(producto.to_string()),
        attribute: format!("category-assignment:{categoria}"),
        kind: "added",
        old: String::new(),
        proposed: categoria.to_string(),
    };
    if journal.ask(change) != Decision::Approved {
        return false;
    }
    asignaciones.insert((categoria.to_string(), producto.to_string()));
    out.children
        .push(nueva_asignacion(categoria, producto, primaria));
    true
}

/// A new `<category-assignment>` element, carrying `<primary-flag>` when
/// primary (`legacy/NI/ni_staging_merge.py:207-211`).
fn nueva_asignacion(categoria: &str, producto: &str, primaria: bool) -> XmlNode {
    let mut asignacion = XmlNode::new("category-assignment");
    asignacion
        .attr("category-id", categoria)
        .attr("product-id", producto);
    if primaria {
        asignacion.child(XmlNode::text_node("primary-flag", "true"));
    }
    asignacion
}

/// `to_xml_string` of one node, without the XML declaration.
fn serialize(node: &XmlNode) -> String {
    to_xml_string(&XmlDocument {
        declaration: false,
        root: node.clone(),
    })
}

/// The change for a node the merge would take from the baseline. `current`
/// is the clean side: absent means the merge adds the element.
fn node_change(
    source: MergeSource,
    entity: EntityId,
    attribute: &str,
    current: Option<&XmlNode>,
    proposed: &XmlNode,
) -> ProposedChange {
    let (kind, old) = match current {
        Some(node) => ("updated", serialize(node)),
        None => ("added", String::new()),
    };
    ProposedChange {
        source,
        entity,
        attribute: attribute.to_string(),
        kind,
        old,
        proposed: serialize(proposed),
    }
}

/// The change for a text value the merge would take from the baseline.
fn text_change(
    source: MergeSource,
    entity: EntityId,
    attribute: &str,
    current: Option<&XmlNode>,
    proposed: &str,
) -> ProposedChange {
    let (kind, old) = match current {
        Some(node) => ("updated", node.text.clone()),
        None => ("added", String::new()),
    };
    ProposedChange {
        source,
        entity,
        attribute: attribute.to_string(),
        kind,
        old,
        proposed: proposed.to_string(),
    }
}

/// The change for a set of sibling `display-name` nodes, each side
/// serialized and joined with `"\n"`.
fn names_change(entity: EntityId, current: &[&XmlNode], proposed: &[XmlNode]) -> ProposedChange {
    let (kind, old) = if current.is_empty() {
        ("added", String::new())
    } else {
        (
            "updated",
            current
                .iter()
                .map(|node| serialize(node))
                .collect::<Vec<_>>()
                .join("\n"),
        )
    };
    ProposedChange {
        source: MergeSource::Sales,
        entity,
        attribute: "display-names".to_string(),
        kind,
        old,
        proposed: proposed
            .iter()
            .map(serialize)
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

/// The baseline's custom attribute wins in place: the generated copy with
/// the same id is removed first (only when the generated side had one, the
/// reference's `existentes` gate), then the baseline copy is appended. The
/// container is created only when something is actually pushed, so a
/// category whose changes are all rejected keeps the clean shape.
fn push_custom_attribute(
    generated_category: &mut XmlNode,
    remove_id: Option<&str>,
    attr: &XmlNode,
) {
    if child_named(generated_category, "custom-attributes").is_none() {
        insert_in_order(
            generated_category,
            ORDEN_CATEGORIA,
            XmlNode::new("custom-attributes"),
        );
    }
    let container = generated_category
        .children
        .iter_mut()
        .find(|child| child.name == "custom-attributes")
        .expect("custom-attributes container ensured above");
    if let Some(id) = remove_id
        && let Some(pos) = container.children.iter().position(|child| {
            child.name == "custom-attribute" && attr_of(child, "attribute-id") == Some(id)
        })
    {
        container.children.remove(pos);
    }
    container.children.push(attr.clone());
}

/// The comparable refinement signature of a category: `(type, attribute-id)`
/// pairs in document order (`legacy/NI/ni_staging_merge.py:183-186`).
fn refinements(node: &XmlNode) -> Vec<(Option<String>, Option<String>)> {
    node.children
        .iter()
        .filter(|child| child.name == "refinement-definitions")
        .flat_map(|container| {
            container
                .children
                .iter()
                .filter(|child| child.name == "refinement-definition")
        })
        .map(|r| {
            (
                attr_of(r, "type").map(String::from),
                attr_of(r, "attribute-id").map(String::from),
            )
        })
        .collect()
}

/// `product-id -> normalized brand`; a product without `<brand>` inherits
/// from its first branded variant (`legacy/NI/ni_staging_merge.py:189-204`).
fn marcas_de_productos(master: &XmlNode) -> BTreeMap<String, String> {
    let productos = by_id(master, "product", "product-id");
    let mut marcas: BTreeMap<String, String> = BTreeMap::new();
    for (pid, producto) in &productos {
        if let Some(brand) = child_named(producto, "brand")
            && !brand.text.trim().is_empty()
        {
            marcas.insert(pid.clone(), normalizar_marca(&brand.text));
        }
    }
    for (pid, producto) in &productos {
        if marcas.contains_key(pid) {
            continue;
        }
        let hereda = producto
            .children
            .iter()
            .filter(|child| child.name == "variations")
            .flat_map(|variants| variants.children.iter().filter(|c| c.name == "variants"))
            .flat_map(|variants| variants.children.iter().filter(|c| c.name == "variant"))
            .find_map(|variante| {
                attr_of(variante, "product-id").and_then(|vid| marcas.get(vid).cloned())
            });
        if let Some(slug) = hereda {
            marcas.insert(pid.clone(), slug);
        }
    }
    marcas
}

/// `normalizar_marca` (`legacy/NI/ni_staging_merge.py:104-106`): NFKD-fold to
/// ASCII, trim, lowercase, whitespace runs become `-`.
fn normalizar_marca(texto: &str) -> String {
    let folded = strip_to_ascii(texto);
    let trimmed = folded.trim().to_lowercase();
    trimmed.split_whitespace().collect::<Vec<_>>().join("-")
}

/// Copies the baseline's custom attributes the generated product does not
/// carry — an attribute the Sheet generates wins even when its value is
/// blank — and whose own value is non-blank. Returns the copied ids in
/// baseline document order (`legacy/NI/ni_staging_merge.py:156-178`). Each copy is
/// a change: a rejected one is not copied and not reported.
fn completar_atributos(
    generated_product: &mut XmlNode,
    stg: &XmlNode,
    pid: &str,
    journal: &mut DecisionJournal<'_>,
) -> Vec<String> {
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
        let change = ProposedChange {
            source: MergeSource::Master,
            entity: EntityId::Product(pid.to_string()),
            attribute: format!("custom-attribute:{attr_id}"),
            kind: "added",
            old: String::new(),
            proposed: texto_attr(attr),
        };
        if journal.ask(change) != Decision::Approved {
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
/// line endings normalized — `legacy/NI/ni_staging_merge.py:83-90`.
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
/// `attribute-id -> texto_attr` (`legacy/NI/ni_staging_merge.py:93-97`).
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
/// the Python dict semantics of `legacy/NI/ni_staging_merge.py:79-80`. `by_id` only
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
