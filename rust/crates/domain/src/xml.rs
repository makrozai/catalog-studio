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
