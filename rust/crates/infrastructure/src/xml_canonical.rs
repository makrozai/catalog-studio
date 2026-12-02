use catalog_domain::{AllowedDifference, ComparisonReport, DifferenceKind};
use quick_xml::Reader;
use quick_xml::events::Event;
use std::collections::BTreeMap;

/// One element with attributes sorted by name and comments removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalNode {
    pub name: String,
    pub attributes: BTreeMap<String, String>,
    pub children: Vec<CanonicalNode>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalDocument {
    pub roots: Vec<CanonicalNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalError {
    message: String,
}

impl CanonicalError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl std::fmt::Display for CanonicalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CanonicalError {}

/// Canonicalizes an XML document:
///
/// - attributes sorted by name (`BTreeMap`),
/// - comments, declarations, and processing instructions dropped,
/// - whitespace-only text between tags dropped; other text trimmed at the
///   edges but otherwise compared exactly,
/// - self-closing and empty elements equivalent.
pub fn canonicalize(xml: &str) -> Result<CanonicalDocument, CanonicalError> {
    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<CanonicalNode> = Vec::new();
    let mut roots: Vec<CanonicalNode> = Vec::new();

    loop {
        let event = reader
            .read_event()
            .map_err(|err| CanonicalError::new(err.to_string()))?;

        match event {
            Event::Start(element) => {
                stack.push(node_from(&element)?);
            }
            Event::Empty(element) => {
                let node = node_from(&element)?;
                attach(node, &mut stack, &mut roots);
            }
            Event::End(_) => {
                let Some(mut node) = stack.pop() else {
                    return Err(CanonicalError::new("unbalanced end tag"));
                };
                node.text = node.text.trim().to_string();
                attach(node, &mut stack, &mut roots);
            }
            Event::Text(text) => {
                let raw = text.as_ref().to_string();
                let decoded = quick_xml::escape::unescape(&raw)
                    .map(|value| value.to_string())
                    .unwrap_or(raw);
                if let Some(current) = stack.last_mut() {
                    current.text.push_str(&decoded);
                }
            }
            Event::GeneralRef(reference) => {
                // quick-xml 0.42 emits entity references as their own event,
                // so `&lt;` never arrives inside a Text event.
                let value = resolve_reference(&reference);
                if let Some(current) = stack.last_mut() {
                    current.text.push_str(&value);
                }
            }
            Event::CData(text) => {
                if let Some(current) = stack.last_mut() {
                    current.text.push_str(text.as_ref());
                }
            }
            Event::Comment(_) | Event::PI(_) | Event::Decl(_) | Event::DocType(_) => {}
            Event::Eof => break,
        }
    }

    if !stack.is_empty() {
        return Err(CanonicalError::new("unclosed elements at end of document"));
    }

    Ok(CanonicalDocument { roots })
}

fn node_from(element: &quick_xml::events::BytesStart<'_>) -> Result<CanonicalNode, CanonicalError> {
    let mut attributes = BTreeMap::new();
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|err| CanonicalError::new(err.to_string()))?;
        attributes.insert(
            attribute.key.as_ref().to_string(),
            attribute
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .map(|value| value.to_string())
                .map_err(|err| CanonicalError::new(err.to_string()))?,
        );
    }

    Ok(CanonicalNode {
        name: element.name().as_ref().to_string(),
        attributes,
        children: Vec::new(),
        text: String::new(),
    })
}

fn attach(node: CanonicalNode, stack: &mut [CanonicalNode], roots: &mut Vec<CanonicalNode>) {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(node);
    } else {
        roots.push(node);
    }
}

/// Resolves `Event::GeneralRef` payloads: the event carries the reference
/// body without `&` and `;` (`amp`, `#60`, `x1F`).
fn resolve_reference(reference: &str) -> String {
    match reference {
        "amp" => "&".to_string(),
        "lt" => "<".to_string(),
        "gt" => ">".to_string(),
        "quot" => "\"".to_string(),
        "apos" => "'".to_string(),
        numeric if numeric.starts_with('#') => decode_numeric(&numeric[1..]),
        other => format!("&{other};"),
    }
}

fn decode_numeric(body: &str) -> String {
    let code = match body.strip_prefix('x') {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => body.parse::<u32>().ok(),
    };
    code.and_then(char::from_u32)
        .map(String::from)
        .unwrap_or_else(|| format!("&#{body};"))
}

/// Depth-first comparison producing one [`AllowedDifference`] per divergence.
pub fn compare(left: &CanonicalDocument, right: &CanonicalDocument) -> ComparisonReport {
    let mut differences = Vec::new();
    match (left.roots.first(), right.roots.first()) {
        (Some(left_root), Some(right_root)) => {
            compare_node(left_root, right_root, "", &mut differences)
        }
        (Some(left_root), None) => differences.push(missing(left_root, "")),
        (None, Some(right_root)) => differences.push(extra(right_root, "")),
        (None, None) => {}
    }

    ComparisonReport {
        equal: differences.is_empty(),
        differences,
    }
}

fn compare_node(
    left: &CanonicalNode,
    right: &CanonicalNode,
    parent: &str,
    out: &mut Vec<AllowedDifference>,
) {
    let path = format!("{parent}/{}", left.name);

    if left.name != right.name {
        out.push(missing(left, parent));
        out.push(extra(right, parent));
        return;
    }

    let mut keys: Vec<&String> = left.attributes.keys().collect();
    for key in right.attributes.keys() {
        if !left.attributes.contains_key(key) {
            keys.push(key);
        }
    }

    for key in keys {
        let path = format!("{path}/@{key}");
        match (left.attributes.get(key), right.attributes.get(key)) {
            (Some(left_value), Some(right_value)) if left_value != right_value => {
                out.push(AllowedDifference {
                    path,
                    kind: DifferenceKind::AttributeValue,
                    left: left_value.clone(),
                    right: right_value.clone(),
                });
            }
            (Some(left_value), None) => out.push(AllowedDifference {
                path,
                kind: DifferenceKind::MissingElement,
                left: left_value.clone(),
                right: String::new(),
            }),
            (None, Some(right_value)) => out.push(AllowedDifference {
                path,
                kind: DifferenceKind::ExtraElement,
                left: String::new(),
                right: right_value.clone(),
            }),
            _ => {}
        }
    }

    if left.text != right.text {
        out.push(AllowedDifference {
            path: path.clone(),
            kind: DifferenceKind::TextValue,
            left: left.text.clone(),
            right: right.text.clone(),
        });
    }

    compare_children(&left.children, &right.children, &path, out);
}

fn compare_children(
    left: &[CanonicalNode],
    right: &[CanonicalNode],
    parent: &str,
    out: &mut Vec<AllowedDifference>,
) {
    let mut used = vec![false; right.len()];

    for left_child in left {
        let matching = right
            .iter()
            .enumerate()
            .find(|(index, right_child)| !used[*index] && right_child.name == left_child.name);

        match matching {
            Some((index, right_child)) => {
                used[index] = true;
                compare_node(left_child, right_child, parent, out);
            }
            None => out.push(missing(left_child, parent)),
        }
    }

    for (index, right_child) in right.iter().enumerate() {
        if !used[index] {
            out.push(extra(right_child, parent));
        }
    }
}

fn missing(node: &CanonicalNode, parent: &str) -> AllowedDifference {
    AllowedDifference {
        path: format!("{parent}/{}", node.name),
        kind: DifferenceKind::MissingElement,
        left: node.text.clone(),
        right: String::new(),
    }
}

fn extra(node: &CanonicalNode, parent: &str) -> AllowedDifference {
    AllowedDifference {
        path: format!("{parent}/{}", node.name),
        kind: DifferenceKind::ExtraElement,
        left: String::new(),
        right: node.text.clone(),
    }
}
