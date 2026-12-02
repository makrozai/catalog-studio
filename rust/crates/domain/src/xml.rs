/// One XML element with its attributes in emission order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlNode {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<XmlNode>,
    pub text: String,
}

impl XmlNode {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attributes: Vec::new(),
            children: Vec::new(),
            text: String::new(),
        }
    }

    pub fn text_node(name: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::new(name)
        }
    }

    pub fn attr(&mut self, key: impl Into<String>, value: impl Into<String>) -> &mut Self {
        self.attributes.push((key.into(), value.into()));
        self
    }

    pub fn child(&mut self, node: XmlNode) -> &mut Self {
        self.children.push(node);
        self
    }
}

/// A document ready to serialize: optional XML declaration plus one root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlDocument {
    pub declaration: bool,
    pub root: XmlNode,
}

/// Serializes a document with an optional declaration and two-space
/// indentation. Escaping is the only rewriting: element and attribute text
/// must survive a `canonicalize` round trip unchanged.
///
/// This is pure string building, so it lives in `domain` and is re-exported by
/// `infrastructure` for callers that already use that crate.
pub fn to_xml_string(document: &XmlDocument) -> String {
    let mut out = String::new();
    if document.declaration {
        out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    }
    write_node(&mut out, &document.root, 0);
    out
}

fn write_node(out: &mut String, node: &XmlNode, depth: usize) {
    out.push_str(&"  ".repeat(depth));
    out.push('<');
    out.push_str(&node.name);
    for (key, value) in &node.attributes {
        out.push(' ');
        out.push_str(key);
        out.push_str("=\"");
        out.push_str(&escape(value, true));
        out.push('"');
    }

    if node.children.is_empty() && node.text.is_empty() {
        out.push_str("/>\n");
        return;
    }

    out.push('>');
    if node.text.is_empty() {
        out.push('\n');
        for child in &node.children {
            write_node(out, child, depth + 1);
        }
        out.push_str(&"  ".repeat(depth));
    } else {
        out.push_str(&escape(&node.text, false));
    }
    out.push_str("</");
    out.push_str(&node.name);
    out.push_str(">\n");
}

fn escape(value: &str, attribute: bool) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            '\'' if attribute => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nodes_keep_insertion_order_for_attributes_and_children() {
        let mut root = XmlNode::new("catalog");
        root.attr("z", "1").attr("a", "2");
        root.child(XmlNode::text_node("name", "x"));
        root.child(XmlNode::new("empty"));
        assert_eq!(
            root.attributes,
            vec![
                ("z".to_string(), "1".to_string()),
                ("a".to_string(), "2".to_string())
            ]
        );
        assert_eq!(root.children.len(), 2);
        assert_eq!(root.children[0].text, "x");
        assert_eq!(root.children[1].name, "empty");
    }
}
