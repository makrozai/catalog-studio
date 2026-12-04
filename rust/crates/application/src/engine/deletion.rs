//! Common sales-deletion engine (S1 + S2): the port of
//! `legacy/HN/hn_eliminar_sales.py:18-66`.
//!
//! Input is any pair of catalog documents — an old storefront export and
//! the current sales XML. Output is a `<catalog>` carrying the old
//! export's id whose children are the categories and assignments present
//! only in the old export, ordered for the deletion XSD (categories before
//! assignments, children before parents). The reference refuses to write
//! anything when a current category hangs from a doomed one; this engine
//! mirrors that with [`DeletionError`] and no document.

use catalog_domain::XmlNode;
use std::collections::{HashMap, HashSet};

/// The DemandWare catalog namespace every input and output document
/// declares (`hn_eliminar_sales.py:14`).
const CATALOG_NAMESPACE: &str = "http://www.demandware.com/xml/impex/catalog/2006-10-31";

/// Failure to build a deletion document. Codes are stable and
/// machine-readable, mirroring `GenerateError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletionError {
    code: &'static str,
    message: String,
}

impl DeletionError {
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

impl std::fmt::Display for DeletionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for DeletionError {}

/// One parsed catalog document, mirroring `leer` at
/// `hn_eliminar_sales.py:18-22`.
struct Catalog {
    catalog_id: String,
    /// The `<category-assignment>` pairs of direct children.
    assignments: HashSet<(String, String)>,
    /// Category id → `<parent>` text (`None` when the category carries no
    /// `<parent>` element, exactly like `findtext` returning `None`).
    categories: HashMap<String, Option<String>>,
    /// Category ids in document order at first occurrence with the last
    /// occurrence's parent — the insertion order Python's dict comprehension
    /// preserves, which orders the guard's report.
    category_order: Vec<String>,
}

fn attribute(node: &XmlNode, key: &str) -> Option<String> {
    node.attributes
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.clone())
}

fn parse_catalog(root: &XmlNode) -> Catalog {
    let catalog_id = attribute(root, "catalog-id").unwrap_or_default();
    let mut assignments = HashSet::new();
    let mut categories: HashMap<String, Option<String>> = HashMap::new();
    let mut category_order: Vec<String> = Vec::new();

    for child in &root.children {
        match child.name.as_str() {
            "category" => {
                // A malformed element without its id attribute is skipped;
                // the reference crashes on it instead.
                let Some(id) = attribute(child, "category-id") else {
                    continue;
                };
                if !categories.contains_key(&id) {
                    category_order.push(id.clone());
                }
                let parent = child
                    .children
                    .iter()
                    .find(|node| node.name == "parent")
                    .map(|node| node.text.clone());
                categories.insert(id, parent);
            }
            "category-assignment" => {
                if let (Some(category_id), Some(product_id)) = (
                    attribute(child, "category-id"),
                    attribute(child, "product-id"),
                ) {
                    assignments.insert((category_id, product_id));
                }
            }
            _ => {}
        }
    }

    Catalog {
        catalog_id,
        assignments,
        categories,
        category_order,
    }
}

/// `profundidad` at `hn_eliminar_sales.py:25-31`: the number of parent
/// hops in `categories` while the chain stays defined, non-empty, and
/// acyclic.
fn depth(start: &str, categories: &HashMap<String, Option<String>>) -> usize {
    let mut levels = 0;
    let mut seen: HashSet<String> = HashSet::new();
    let mut current = start.to_string();
    while let Some(parent) = categories.get(&current) {
        let Some(parent) = parent else { break };
        if parent.is_empty() || !seen.insert(current.clone()) {
            break;
        }
        current = parent.clone();
        levels += 1;
    }
    levels
}

/// Builds the deletion `<catalog>` document from an old storefront export
/// and the current sales document, porting `main` at
/// `hn_eliminar_sales.py:43-60`:
///
/// - categories and assignments present only in the old export
///   (`:52-54`),
/// - the dependency guard: a current category hanging from a doomed one
///   refuses the run with [`DeletionError`] and no document (`:48-50`),
/// - categories by descending depth in the old export's parent graph,
///   then id ascending (`:54`), followed by assignments sorted by
///   `(category-id, product-id)` (`:52`) — `<category>` before
///   `<category-assignment>` as the XSD requires (`:56-59`).
pub fn build_deletion(
    old_export: &XmlNode,
    current_sales: &XmlNode,
) -> Result<XmlNode, DeletionError> {
    let old = parse_catalog(old_export);
    let current = parse_catalog(current_sales);

    if old.catalog_id.is_empty() {
        return Err(DeletionError::new(
            "MISSING_CATALOG_ID",
            "the old export has no catalog-id attribute",
        ));
    }

    // `viejas` (`:47`): old categories absent from the current sales.
    let viejas: HashSet<&str> = old
        .categories
        .keys()
        .filter(|id| !current.categories.contains_key(id.as_str()))
        .map(String::as_str)
        .collect();

    // The dependency guard (`:48-50`): current categories whose parent is
    // doomed, reported in document order like the reference's dict.
    let colgadas: Vec<&str> = current
        .category_order
        .iter()
        .filter(|id| {
            current
                .categories
                .get(id.as_str())
                .and_then(Option::as_deref)
                .is_some_and(|parent| viejas.contains(parent))
        })
        .map(String::as_str)
        .collect();
    if !colgadas.is_empty() {
        let listed: Vec<String> = colgadas.iter().map(|id| format!("'{id}'")).collect();
        return Err(DeletionError::new(
            "HANGING_CATEGORIES",
            format!(
                "categorias vigentes cuelgan de categorias a borrar: [{}]",
                listed.join(", ")
            ),
        ));
    }

    // The assignment set difference, sorted like the reference's
    // `sorted(ex_asig - nv_asig)` (`:52`): tuple order on UTF-8 byte order
    // matches Python's codepoint order.
    let mut assignments: Vec<(String, String)> = old
        .assignments
        .difference(&current.assignments)
        .cloned()
        .collect();
    assignments.sort();

    // `viejas` ordered by descending depth then id ascending (`:54`).
    let mut categories: Vec<String> = old
        .categories
        .keys()
        .filter(|id| !current.categories.contains_key(id.as_str()))
        .cloned()
        .collect();
    categories.sort_by(|left, right| {
        depth(right, &old.categories)
            .cmp(&depth(left, &old.categories))
            .then_with(|| left.cmp(right))
    });

    let mut root = XmlNode::new("catalog");
    root.attr("xmlns", CATALOG_NAMESPACE);
    root.attr("catalog-id", old.catalog_id.as_str());
    for id in &categories {
        let mut category = XmlNode::new("category");
        category.attr("category-id", id.as_str());
        root.child(category);
    }
    for (category_id, product_id) in &assignments {
        let mut assignment = XmlNode::new("category-assignment");
        assignment.attr("category-id", category_id.as_str());
        assignment.attr("product-id", product_id.as_str());
        root.child(assignment);
    }
    Ok(root)
}

/// The output file name of a deletion run: `<prefix>-sales-ELIMINAR.xml`
/// (`hn_eliminar_sales.py:57`).
pub fn deletion_file_name(output_prefix: &str) -> String {
    format!("{output_prefix}-sales-ELIMINAR.xml")
}
