//! XML file reading for the merge port: parse one document into an
//! [`XmlNode`] with ElementTree-compatible semantics, and read it from disk
//! through the application's [`XmlReader`] port.

use catalog_application::XmlReader;
use catalog_domain::{ReadError, XmlNode};
use quick_xml::Reader;
use quick_xml::events::Event;
use std::path::Path;

/// Parses one XML document into an [`XmlNode`].
///
/// The merge port needs the reference parser's semantics (Task 1 Review
/// Focus 5), which differ from the canonicalizer on purpose:
///
/// - text is unescaped and **never trimmed** — the reference compares raw
///   values such as `online-flag`,
/// - line endings are normalized to `\n` before unescaping, so a literal
///   break matches expat while a `&#13;` reference keeps its CR,
/// - container text is cleared when children exist (the serializer emits
///   its own indentation),
/// - attributes keep document order through `normalized_value`,
/// - comments, PIs, declarations, and doctypes are dropped,
/// - exactly one root element is required,
/// - mixed content (non-blank text alongside children) is rejected instead
///   of being silently dropped by the serializer.
pub fn parse_xml(xml: &str) -> Result<XmlNode, ReadError> {
    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<XmlNode> = Vec::new();
    let mut roots: Vec<XmlNode> = Vec::new();

    loop {
        let event = reader
            .read_event()
            .map_err(|err| ReadError::new("PARSE_FAILED", err.to_string()))?;

        match event {
            Event::Start(element) => stack.push(node_from(&element)?),
            Event::Empty(element) => {
                let node = node_from(&element)?;
                attach(node, &mut stack, &mut roots);
            }
            Event::End(_) => {
                let Some(mut node) = stack.pop() else {
                    return Err(ReadError::new("PARSE_FAILED", "unbalanced end tag"));
                };
                if !node.children.is_empty() {
                    if !node.text.trim().is_empty() {
                        return Err(ReadError::new(
                            "PARSE_FAILED",
                            format!("mixed content in <{}>", node.name),
                        ));
                    }
                    node.text = String::new();
                }
                attach(node, &mut stack, &mut roots);
            }
            Event::Text(text) => {
                let raw = text.as_ref().to_string();
                // Normalize the literal bytes first: expat normalizes line
                // breaks before parsing, so `&#13;` (resolved later) keeps CR.
                let literal = normalize_line_endings(&raw);
                let decoded = quick_xml::escape::unescape(&literal)
                    .map(|value| value.to_string())
                    .unwrap_or(literal);
                push_text(&mut stack, &decoded)?;
            }
            Event::GeneralRef(reference) => {
                // A character reference bypasses line-ending normalization.
                let value = resolve_reference(&reference);
                push_text(&mut stack, &value)?;
            }
            Event::CData(text) => {
                let literal = normalize_line_endings(text.as_ref());
                push_text(&mut stack, &literal)?;
            }
            Event::Comment(_) | Event::PI(_) | Event::Decl(_) | Event::DocType(_) => {}
            Event::Eof => break,
        }
    }

    if !stack.is_empty() {
        return Err(ReadError::new(
            "PARSE_FAILED",
            "unclosed elements at end of document",
        ));
    }
    match roots.len() {
        1 => Ok(roots.pop().expect("length checked above")),
        0 => Err(ReadError::new(
            "PARSE_FAILED",
            "document has no root element",
        )),
        count => Err(ReadError::new(
            "PARSE_FAILED",
            format!("document has {count} root elements, expected exactly one"),
        )),
    }
}

/// Reads an XML file from disk and parses it. Missing input, I/O failures,
/// and parse failures surface as distinct stable codes.
pub struct XmlFileReader;

impl XmlReader for XmlFileReader {
    fn read(&self, path: &Path) -> Result<XmlNode, ReadError> {
        let content = std::fs::read_to_string(path).map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                ReadError::new(
                    "MISSING_INPUT",
                    format!("missing input: {}", path.display()),
                )
            } else {
                ReadError::new("READ_FAILED", err.to_string())
            }
        })?;
        parse_xml(&content)
    }
}

fn node_from(element: &quick_xml::events::BytesStart<'_>) -> Result<XmlNode, ReadError> {
    let mut node = XmlNode::new(element.name().as_ref().to_string());
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|err| ReadError::new("PARSE_FAILED", err.to_string()))?;
        let value = attribute
            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .map(|value| value.to_string())
            .map_err(|err| ReadError::new("PARSE_FAILED", err.to_string()))?;
        node.attr(attribute.key.as_ref().to_string(), value);
    }
    Ok(node)
}

fn attach(node: XmlNode, stack: &mut [XmlNode], roots: &mut Vec<XmlNode>) {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(node);
    } else {
        roots.push(node);
    }
}

/// Appends text to the open element, or tolerates blank text outside the
/// root (expat rejects non-blank junk there).
fn push_text(stack: &mut [XmlNode], text: &str) -> Result<(), ReadError> {
    if let Some(current) = stack.last_mut() {
        current.text.push_str(text);
        Ok(())
    } else if text.trim().is_empty() {
        Ok(())
    } else {
        Err(ReadError::new(
            "PARSE_FAILED",
            "character data outside the root element",
        ))
    }
}

/// expat's line-ending normalization: `\r\n` and lone `\r` become `\n`.
fn normalize_line_endings(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Resolves `Event::GeneralRef` payloads: the event carries the reference
/// body without `&` and `;` (`amp`, `#60`, `x1F`).
///
/// Keep in sync with `xml_canonical.rs`, which needs the same logic for
/// comparison.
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

/// Keep in sync with `xml_canonical.rs`.
fn decode_numeric(body: &str) -> String {
    let code = match body.strip_prefix('x') {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => body.parse::<u32>().ok(),
    };
    code.and_then(char::from_u32)
        .map(String::from)
        .unwrap_or_else(|| format!("&#{body};"))
}
