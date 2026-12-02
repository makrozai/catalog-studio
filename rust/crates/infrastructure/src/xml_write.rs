use std::path::{Component, Path, PathBuf};

pub use catalog_domain::to_xml_string;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteError {
    code: &'static str,
    message: String,
}

impl WriteError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn code(&self) -> &'static str {
        self.code
    }
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for WriteError {}

/// Writes each `(filename, content)` pair into `dir`, refusing any filename
/// that is not a single normal path component.
pub fn write_bundle(dir: &Path, files: &[(String, String)]) -> Result<Vec<PathBuf>, WriteError> {
    std::fs::create_dir_all(dir).map_err(|err| WriteError::new("WRITE_FAILED", err.to_string()))?;

    let mut written = Vec::with_capacity(files.len());
    for (name, content) in files {
        if !is_single_normal_component(name) {
            return Err(WriteError::new(
                "INVALID_FILENAME",
                format!("filename must stay inside the bundle dir: {name:?}"),
            ));
        }
        let path = dir.join(name);
        std::fs::write(&path, content)
            .map_err(|err| WriteError::new("WRITE_FAILED", err.to_string()))?;
        written.push(path);
    }
    Ok(written)
}

fn is_single_normal_component(name: &str) -> bool {
    let mut components = Path::new(name).components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml_canonical::CanonicalNode;
    use crate::{CanonicalDocument, canonicalize, compare};
    use catalog_domain::{XmlDocument, XmlNode};

    fn sample_document() -> XmlDocument {
        let mut root = XmlNode::new("product");
        root.attr("name", "a<b & \"c\"");
        root.child(XmlNode::text_node("description", "5 < 6 & 7"));
        XmlDocument {
            declaration: true,
            root,
        }
    }

    fn document_from_canonical(document: &CanonicalDocument) -> XmlDocument {
        fn node(source: &CanonicalNode) -> XmlNode {
            let mut target = XmlNode::new(source.name.clone());
            for (key, value) in &source.attributes {
                target.attr(key.clone(), value.clone());
            }
            target.text = source.text.clone();
            for child in &source.children {
                target.child(node(child));
            }
            target
        }
        XmlDocument {
            declaration: true,
            root: node(&document.roots[0]),
        }
    }

    #[test]
    fn serializer_escapes_reserved_characters() {
        let xml = to_xml_string(&sample_document());
        assert!(xml.contains("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
        assert!(xml.contains("name=\"a&lt;b &amp; &quot;c&quot;\""));
        assert!(xml.contains("5 &lt; 6 &amp; 7"));
        let canonical = canonicalize(&xml).unwrap();
        assert_eq!(canonical.roots[0].name, "product");
        assert_eq!(canonical.roots[0].attributes["name"], "a<b & \"c\"");
        assert_eq!(canonical.roots[0].children[0].text, "5 < 6 & 7");
    }

    #[test]
    fn serializer_and_canonicalizer_agree_after_a_reparse_round_trip() {
        let first = canonicalize(&to_xml_string(&sample_document())).unwrap();
        let reparsed = canonicalize(&to_xml_string(&document_from_canonical(&first))).unwrap();
        assert!(compare(&first, &reparsed).equal);
    }

    #[test]
    fn write_bundle_rejects_traversal_filenames() {
        let dir = std::env::temp_dir().join(format!("bundle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let err = write_bundle(&dir, &[("../escape.xml".into(), "<r/>".into())]).unwrap_err();
        assert_eq!(err.code(), "INVALID_FILENAME");
        let written = write_bundle(&dir, &[("a.xml".into(), "<r/>".into())]).unwrap();
        assert_eq!(written.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
