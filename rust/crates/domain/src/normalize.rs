use crate::CellValue;
use unicode_normalization::UnicodeNormalization;

/// The eleven columns pandas fills with the literal `vacio` when the cell is
/// missing. Copied from `legacy/NI/ni_core_cabecera_master_sales.py:184-194`.
pub const FILL_COLUMNS: [&str; 11] = [
    "DEF_COLOR",
    "DEF_CAPACIDAD",
    "DEF_PANTALLA",
    "FILT_MARCA",
    "ATTR_CHARS_MAIN_PILA",
    "ATTR_TECHSPECH_RESUMEN_TAMANO",
    "FILT_SISTEMA_OPERATIVO",
    "ATTR_CONF_TIPOPLAN",
    "ATTR_CHARS_EXT_A_DESC",
    "ATTR_CHARS_EXT_B_DESC",
    "ATTR_CHARS_EXT_C_DESC",
];

/// The five columns that get `\n -> -` and NFKD/ASCII stripping, from
/// `legacy/NI/ni_core_cabecera_master_sales.py:196-206`.
const TEXT_COLUMNS: [&str; 5] = [
    "NAME",
    "DESCRIPTION",
    "ATTR_CHARS_EXT_A_DESC",
    "ATTR_CHARS_EXT_B_DESC",
    "ATTR_CHARS_EXT_C_DESC",
];

/// pandas' default `na_values`, matched exactly and case-sensitively by
/// `pd.read_csv(dtype=str)`. A cell holding one of these arrives as NaN before
/// any cleaning runs, so it must never reach the output as text.
const PANDAS_NA: [&str; 19] = [
    "", "#N/A", "#N/A N/A", "#NA", "-1.#IND", "-1.#QNAN", "-NaN", "-nan", "1.#IND", "1.#QNAN",
    "<NA>", "N/A", "NA", "NULL", "NaN", "None", "n/a", "nan", "null",
];

/// Mirrors `es_vacio` in `legacy/NI/ni_core_master_sales.py:21-25`: strip, lowercase,
/// then compare against `{"", "vacio", "nan"}`.
pub fn is_empty(value: &str) -> bool {
    let normalized = value.trim().to_lowercase();
    matches!(normalized.as_str(), "" | "vacio" | "nan")
}

/// pandas NA conversion only, for sheets the reference reads but never cleans
/// (`price_master_claroni` and `CATEGORY_SALES`).
pub fn na_only(raw: &str) -> String {
    if is_pandas_na(raw) {
        String::new()
    } else {
        raw.to_string()
    }
}

/// Applies the NI cleaning pipeline to one cell, in Python's order:
/// pandas NA conversion, then `fillna('vacio')` for fill columns, then
/// `\n -> -` and NFKD/ASCII stripping for the five text columns.
pub fn normalize_cell(column: &str, raw: &str) -> String {
    if is_pandas_na(raw) {
        return if FILL_COLUMNS.contains(&column) {
            "vacio".to_string()
        } else {
            String::new()
        };
    }

    if !TEXT_COLUMNS.contains(&column) {
        return raw.to_string();
    }

    let without_newlines = raw.replace('\n', "-");
    strip_to_ascii(&without_newlines)
}

/// Normalizes every cell of a row against its header, padding or truncating to
/// the header width so column positions never drift.
pub fn normalize_row(headers: &[String], row: &[CellValue]) -> Vec<String> {
    headers
        .iter()
        .enumerate()
        .map(|(index, header)| {
            let raw = row.get(index).map(|cell| cell.as_str()).unwrap_or("");
            normalize_cell(header, raw)
        })
        .collect()
}

fn is_pandas_na(raw: &str) -> bool {
    PANDAS_NA.contains(&raw)
}

/// `normalize('NFKD')` followed by `encode('ascii', errors='ignore')`.
///
/// Public for reuse across crates; `normalizar_marca` below is its
/// engine-facing caller.
pub fn strip_to_ascii(value: &str) -> String {
    value
        .nfkd()
        .filter(|character| character.is_ascii())
        .collect()
}

/// `normalizar_marca` (`legacy/NI/ni_staging_merge.py:104-106`): NFKD-fold to
/// ASCII, trim, lowercase, whitespace runs become `-`.
pub fn normalizar_marca(texto: &str) -> String {
    let folded = strip_to_ascii(texto);
    let trimmed = folded.trim().to_lowercase();
    trimmed.split_whitespace().collect::<Vec<_>>().join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pandas_na_set_is_matched_exactly() {
        assert!(is_pandas_na("N/A"));
        assert!(is_pandas_na(""));
        assert!(!is_pandas_na("n/a personalizada"));
        assert!(!is_pandas_na("NAVI"));
    }

    #[test]
    fn ascii_stripping_matches_the_python_pipeline() {
        assert_eq!(strip_to_ascii("Café"), "Cafe");
        assert_eq!(strip_to_ascii("línea"), "linea");
        assert_eq!(strip_to_ascii("niño"), "nino");
        // NFKD decomposes ligatures before the ASCII filter drops the rest.
        assert_eq!(strip_to_ascii("ﬁnal"), "final");
    }
}
