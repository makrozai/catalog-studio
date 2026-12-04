use std::collections::HashMap;

/// One worksheet row with its cells already aligned to the header order.
///
/// Missing columns read as empty strings, matching how the Python reference
/// uses `fila[column]` on a dataframe that may not carry the column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductRow {
    pub cells: Vec<String>,
    /// Header names in worksheet order; custom-attribute emission follows it.
    pub columns: Vec<String>,
    index: HashMap<String, usize>,
}

impl ProductRow {
    pub fn from_cells(headers: &[String], cells: &[String]) -> Self {
        // First occurrence wins: `PLANES POSTPAGO` carries LIST_PRICE twice
        // (column 9 holds the plan prices, column 226 the fixed-plan ones) and
        // the meaningful value for a row is the first, as an Excel reader
        // resolves a duplicate header.
        let mut index: HashMap<String, usize> = HashMap::new();
        for (position, header) in headers.iter().enumerate() {
            index.entry(header.clone()).or_insert(position);
        }

        let mut padded = cells.to_vec();
        padded.resize(headers.len(), String::new());

        Self {
            cells: padded,
            columns: headers.to_vec(),
            index,
        }
    }

    /// Cell value for `column`, or an empty string when the column is absent.
    pub fn get(&self, column: &str) -> &str {
        self.index
            .get(column)
            .and_then(|position| self.cells.get(*position))
            .map(String::as_str)
            .unwrap_or("")
    }

    pub fn has(&self, column: &str) -> bool {
        self.index.contains_key(column)
    }

    /// Updates an existing column or appends a new one, keeping cells aligned
    /// with `columns`. Used for the derived `CEN_*` columns.
    pub fn set(&mut self, column: &str, value: impl Into<String>) {
        match self.index.get(column).copied() {
            Some(position) => self.cells[position] = value.into(),
            None => {
                while self.cells.len() < self.columns.len() {
                    self.cells.push(String::new());
                }
                self.columns.push(column.to_string());
                self.cells.push(value.into());
                self.index
                    .insert(column.to_string(), self.columns.len() - 1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_columns_read_empty_and_short_rows_are_padded() {
        let headers = vec!["A".to_string(), "B".to_string(), "C".to_string()];
        let row = ProductRow::from_cells(&headers, &["1".to_string()]);
        assert_eq!(row.get("A"), "1");
        assert_eq!(row.get("B"), "");
        assert_eq!(row.get("MISSING"), "");
        assert!(row.has("C"));
        assert!(!row.has("MISSING"));
        assert_eq!(row.cells.len(), 3);
    }

    #[test]
    fn extra_cells_beyond_the_header_are_dropped() {
        let headers = vec!["A".to_string()];
        let row = ProductRow::from_cells(&headers, &["1".to_string(), "2".to_string()]);
        assert_eq!(row.cells, vec!["1".to_string()]);
    }
}
