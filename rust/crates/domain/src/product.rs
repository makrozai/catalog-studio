use std::collections::{HashMap, HashSet};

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
        // pandas renames duplicate headers as it reads a sheet
        // (`mangle_dupe_cols`, the `DataFrame` duplicate-column rule): the
        // first occurrence keeps the name and later copies become `name.1`,
        // `name.2`, ... Emission resolves columns by name, so every duplicate
        // must reach its own cell — the HN sheet carries `attr_conf_modalidad`
        // twice and the baseline emits `attr_conf_modalidad.1` for the second
        // (`fixtures/hn/current-generated/HN-cargaX-master.xml`). Renaming only
        // later copies keeps the first-wins `get(original)` other code relies
        // on: `PLANES POSTPAGO` carries LIST_PRICE twice (column 9 holds the
        // plan prices, column 226 the fixed-plan ones) and the meaningful value
        // for a row is the first, as an Excel reader resolves a duplicate
        // header.
        let mut index: HashMap<String, usize> = HashMap::new();
        let mut used: HashSet<String> = HashSet::new();
        let mut suffixes: HashMap<String, usize> = HashMap::new();
        let mut columns = Vec::with_capacity(headers.len());
        for (position, header) in headers.iter().enumerate() {
            let name = if used.contains(header) {
                let suffix = suffixes.entry(header.clone()).or_insert(1);
                let mut candidate = format!("{header}.{suffix}");
                while used.contains(&candidate) {
                    *suffix += 1;
                    candidate = format!("{header}.{suffix}");
                }
                *suffix += 1;
                candidate
            } else {
                header.clone()
            };
            used.insert(name.clone());
            index.entry(name.clone()).or_insert(position);
            columns.push(name);
        }

        let mut padded = cells.to_vec();
        padded.resize(headers.len(), String::new());

        Self {
            cells: padded,
            columns,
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

    #[test]
    fn duplicate_headers_mangle_like_pandas_and_get_keeps_the_first() {
        let headers = vec![
            "ITEM_CODE".to_string(),
            "attr_conf_modalidad".to_string(),
            "attr_conf_modalidad".to_string(),
        ];
        let row = ProductRow::from_cells(
            &headers,
            &[
                "SKU-1".to_string(),
                "Fibra Optica".to_string(),
                "Plan".to_string(),
            ],
        );
        // pandas keeps the first occurrence and renames later ones with a
        // `.1` suffix, so each column resolves to its own cell.
        assert_eq!(
            row.columns,
            vec![
                "ITEM_CODE".to_string(),
                "attr_conf_modalidad".to_string(),
                "attr_conf_modalidad.1".to_string(),
            ]
        );
        assert_eq!(row.get("attr_conf_modalidad.1"), "Plan");
        // The original name still reads the FIRST occurrence: other code
        // (NI's LIST_PRICE duplicate) relies on that contract.
        assert_eq!(row.get("attr_conf_modalidad"), "Fibra Optica");
        assert!(row.has("attr_conf_modalidad.1"));
        assert_eq!(row.cells.len(), 3);
    }

    #[test]
    fn a_triple_duplicate_mangles_with_increasing_suffixes() {
        let headers = vec!["A".to_string(), "A".to_string(), "A".to_string()];
        let row = ProductRow::from_cells(
            &headers,
            &["1".to_string(), "2".to_string(), "3".to_string()],
        );
        assert_eq!(row.columns, vec!["A", "A.1", "A.2"]);
        assert_eq!(row.get("A"), "1");
        assert_eq!(row.get("A.1"), "2");
        assert_eq!(row.get("A.2"), "3");
    }

    #[test]
    fn a_mangled_name_collision_bumps_the_suffix_like_pandas() {
        // pandas' `mangle_dupe_cols` keeps every column addressable when a
        // later header already reads like an earlier mangled name:
        // [A, A, A.1] -> A, A.1, A.1.1 (Stage 5 Task 4 ledger ruling; the
        // basic `.1/.2` rule alone would emit a duplicate `A.1` here).
        let headers = vec!["A".to_string(), "A".to_string(), "A.1".to_string()];
        let row = ProductRow::from_cells(
            &headers,
            &["1".to_string(), "2".to_string(), "3".to_string()],
        );
        assert_eq!(row.columns, vec!["A", "A.1", "A.1.1"]);
        assert_eq!(row.get("A"), "1");
        assert_eq!(row.get("A.1"), "2");
        assert_eq!(row.get("A.1.1"), "3");
    }

    #[test]
    fn unique_headers_are_not_mangled() {
        let headers = vec!["A".to_string(), "B".to_string()];
        let row = ProductRow::from_cells(&headers, &["1".to_string(), "2".to_string()]);
        assert_eq!(row.columns, headers);
        assert_eq!(row.get("A"), "1");
        assert_eq!(row.get("B"), "2");
    }
}
