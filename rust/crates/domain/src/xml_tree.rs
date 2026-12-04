//! Order-preserving XML tree operations the merge engine needs.
//!
//! The reference implementation is `legacy/NI/ni_staging_merge.py:61-80`
//! (`insertar_en_orden`, `reemplazar`, `por_id`); these helpers mirror it on
//! `XmlNode` so child order stays part of the contract.

use crate::xml::XmlNode;

/// Inserts `node` before the first existing child whose rank in `order` is
/// higher, or appends it when no child ranks higher.
///
/// Children whose names are not in `order` are skipped and never act as
/// barriers (reference guard `if nombre in orden and orden.index(nombre) >
/// posicion`, `legacy/NI/ni_staging_merge.py:66`). If `node`'s own name is not in
/// `order`, it is appended: the reference raises `ValueError` there
/// (`:63`), but every call site passes an in-table tag, so the fallback is
/// unreachable in practice.
pub fn insert_in_order(parent: &mut XmlNode, order: &[&str], node: XmlNode) {
    let Some(position) = order.iter().position(|name| *name == node.name) else {
        parent.children.push(node);
        return;
    };

    let index = parent
        .children
        .iter()
        .position(|child| {
            order
                .iter()
                .position(|name| *name == child.name)
                .is_some_and(|rank| rank > position)
        })
        .unwrap_or(parent.children.len());

    parent.children.insert(index, node);
}

/// Removes every same-name child, then inserts `node` in order.
///
/// Reference: `legacy/NI/ni_staging_merge.py:72-76`.
pub fn replace(parent: &mut XmlNode, order: &[&str], node: XmlNode) {
    parent.children.retain(|child| child.name != node.name);
    insert_in_order(parent, order, node);
}

/// The root's direct children carrying `element`, in document order.
///
/// Duplicate ids keep the first position with the last value, mirroring
/// Python's dict-comprehension semantics (`legacy/NI/ni_staging_merge.py:79-80`).
pub fn by_id<'a>(root: &'a XmlNode, element: &str, attribute: &str) -> Vec<(String, &'a XmlNode)> {
    let mut entries: Vec<(String, &'a XmlNode)> = Vec::new();
    for child in root.children.iter().filter(|child| child.name == element) {
        let Some((_, value)) = child.attributes.iter().find(|(key, _)| key == attribute) else {
            continue;
        };
        match entries.iter_mut().find(|(id, _)| id == value) {
            Some(slot) => slot.1 = child,
            None => entries.push((value.clone(), child)),
        }
    }
    entries
}

/// Whether the node has child elements.
///
/// This is the reference's `tiene_contenido` (`legacy/NI/ni_staging_merge.py:100-101`),
/// which counts child elements only — text alone is not content. The
/// classification check (non-blank text) lives in `merge_master` instead.
pub fn has_children(node: &XmlNode) -> bool {
    !node.children.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORDER: &[&str] = &["first", "second", "third"];

    #[test]
    fn insertion_goes_before_the_first_higher_ranked_child() {
        let mut parent = XmlNode::new("p");
        parent.child(XmlNode::new("first"));
        parent.child(XmlNode::new("third"));
        insert_in_order(&mut parent, ORDER, XmlNode::new("second"));
        let names: Vec<&str> = parent.children.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["first", "second", "third"]);
    }

    #[test]
    fn children_outside_the_order_table_never_block() {
        let mut parent = XmlNode::new("p");
        parent.child(XmlNode::new("mystery"));
        parent.child(XmlNode::new("third"));
        insert_in_order(&mut parent, ORDER, XmlNode::new("second"));
        let names: Vec<&str> = parent.children.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["mystery", "second", "third"]);
    }

    #[test]
    fn a_node_outside_the_order_table_is_appended() {
        // The reference raises ValueError here; every call site passes an
        // in-table tag, so append is the documented unreachable fallback.
        let mut parent = XmlNode::new("p");
        parent.child(XmlNode::new("first"));
        insert_in_order(&mut parent, ORDER, XmlNode::new("fourth"));
        let names: Vec<&str> = parent.children.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["first", "fourth"]);
    }

    #[test]
    fn replace_keeps_only_one_element_of_that_name_and_preserves_rank() {
        let mut parent = XmlNode::new("p");
        parent.child(XmlNode::new("first"));
        parent.child(XmlNode::new("second"));
        replace(&mut parent, ORDER, XmlNode::text_node("first", "new"));
        let firsts: Vec<_> = parent
            .children
            .iter()
            .filter(|c| c.name == "first")
            .collect();
        assert_eq!(firsts.len(), 1);
        assert_eq!(firsts[0].text, "new");
    }

    #[test]
    fn by_id_is_document_ordered_and_last_value_wins() {
        let mut root = XmlNode::new("catalog");
        for (seq, id) in ["A", "B", "A"].iter().enumerate() {
            let mut product = XmlNode::new("product");
            product.attr("product-id", *id);
            product.attr("marker", format!("m{seq}"));
            root.child(product);
        }
        let index = by_id(&root, "product", "product-id");
        assert_eq!(index.len(), 2);
        assert_eq!(index[0].0, "A");
        assert_eq!(index[0].1.attributes[1].1, "m2"); // first position, last value wins
        assert_eq!(index[1].0, "B");
    }

    #[test]
    fn by_id_skips_children_without_the_attribute() {
        let mut root = XmlNode::new("catalog");
        root.child(XmlNode::new("header"));
        let mut product = XmlNode::new("product");
        product.attr("product-id", "A");
        root.child(product);
        let index = by_id(&root, "product", "product-id");
        assert_eq!(index.len(), 1);
        assert_eq!(index[0].0, "A");
    }

    #[test]
    fn has_children_counts_elements_only() {
        assert!(!has_children(&XmlNode::new("images")));
        let mut container = XmlNode::new("images");
        container.child(XmlNode::new("image"));
        assert!(has_children(&container));
        // Text without children is NOT content for tiene_contenido; the
        // classification check (non-blank text) lives in merge_master instead.
        assert!(!has_children(&XmlNode::text_node(
            "classification-category",
            "x"
        )));
    }
}
