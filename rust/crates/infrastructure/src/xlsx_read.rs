use calamine::{Data, Reader, Xlsx};
use catalog_domain::{CellValue, Workbook, Worksheet};
use std::path::Path;

/// Reads `.xlsx` workbooks into the domain `Workbook`.
///
/// Cell values are converted to the text a person sees in the spreadsheet;
/// numbers are never re-normalized, because `24` and `24.0` are a meaningful
/// difference for catalog parity.
pub struct CalamineReader;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadError {
    code: &'static str,
    message: String,
}

impl ReadError {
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

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ReadError {}

impl CalamineReader {
    pub fn read(&self, path: &Path) -> Result<Workbook, ReadError> {
        if !path.exists() {
            return Err(ReadError::new(
                "FILE_NOT_FOUND",
                format!("no such file: {}", path.display()),
            ));
        }

        let mut source: Xlsx<_> =
            calamine::open_workbook(path).map_err(|err: calamine::XlsxError| {
                ReadError::new("NOT_A_WORKBOOK", err.to_string())
            })?;

        let names = source.sheet_names().to_vec();
        if names.is_empty() {
            return Err(ReadError::new("NO_SHEETS", "workbook contains no sheets"));
        }

        let mut sheets = Vec::with_capacity(names.len());
        for name in names {
            let range = source
                .worksheet_range(&name)
                .map_err(|err| ReadError::new("FILE_UNREADABLE", err.to_string()))?;
            let rows = range
                .rows()
                .map(|row| row.iter().map(cell_value).collect())
                .collect();
            sheets.push(Worksheet { name, rows });
        }

        Ok(Workbook {
            source_path: path.to_path_buf(),
            sheets,
        })
    }
}

fn cell_value(data: &Data) -> CellValue {
    match data {
        Data::String(value) => CellValue::Text(value.clone()),
        Data::Int(value) => CellValue::Text(value.to_string()),
        Data::Float(value) => CellValue::Text(value.to_string()),
        Data::Bool(value) => CellValue::Text(value.to_string()),
        Data::DateTime(value) => CellValue::Text(value.to_string()),
        Data::DateTimeIso(value) | Data::DurationIso(value) => CellValue::Text(value.clone()),
        Data::Empty | Data::Error(_) => CellValue::Empty,
    }
}
