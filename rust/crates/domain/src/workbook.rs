use std::path::PathBuf;

/// A cell value exactly as the spreadsheet displays it.
///
/// Blanket numeric normalization is forbidden: `24` and `24.0` are a
/// meaningful difference for catalog parity, so numbers arrive as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CellValue {
    Empty,
    Text(String),
}

impl CellValue {
    pub fn as_str(&self) -> &str {
        match self {
            CellValue::Empty => "",
            CellValue::Text(value) => value,
        }
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, CellValue::Empty)
    }
}

/// Where a value came from, when that is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceLocation {
    pub sheet: String,
    pub row: Option<u32>,
    pub column: Option<String>,
}

impl SourceLocation {
    pub fn sheet(name: impl Into<String>) -> Self {
        Self {
            sheet: name.into(),
            row: None,
            column: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worksheet {
    pub name: String,
    pub rows: Vec<Vec<CellValue>>,
}

impl Worksheet {
    /// Row 0 as text, or an empty vector when the sheet has no rows.
    pub fn header(&self) -> Vec<String> {
        self.rows
            .first()
            .map(|row| row.iter().map(|cell| cell.as_str().to_string()).collect())
            .unwrap_or_default()
    }

    /// Every row after the header.
    pub fn data_rows(&self) -> &[Vec<CellValue>] {
        if self.rows.len() > 1 {
            &self.rows[1..]
        } else {
            &[]
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workbook {
    pub source_path: PathBuf,
    pub sheets: Vec<Worksheet>,
}

impl Workbook {
    pub fn sheet(&self, name: &str) -> Option<&Worksheet> {
        self.sheets.iter().find(|sheet| sheet.name == name)
    }

    pub fn sheet_names(&self) -> Vec<&str> {
        self.sheets
            .iter()
            .map(|sheet| sheet.name.as_str())
            .collect()
    }
}
