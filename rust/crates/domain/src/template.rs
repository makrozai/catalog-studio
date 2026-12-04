use serde::{Deserialize, Serialize};

/// One worksheet of a synthetic country template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateSheet {
    pub name: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// A complete, deterministic template workbook description.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateSpec {
    pub country: crate::Country,
    pub currency: String,
    pub sheets: Vec<TemplateSheet>,
}
