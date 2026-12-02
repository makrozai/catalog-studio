use calamine::Reader;
use catalog_domain::{CellValue, Workbook, Worksheet};
use std::path::Path;

pub use catalog_domain::ReadError;

/// Reads `.xlsx` workbooks into the domain `Workbook`.
///
/// Cell values are converted to the text a person sees in the spreadsheet;
/// numbers are never re-normalized, because `24` and `24.0` are a meaningful
/// difference for catalog parity.
pub struct CalamineReader;

impl catalog_application::WorkbookReader for CalamineReader {
    fn read(&self, path: &Path) -> Result<Workbook, ReadError> {
        if !path.exists() {
            return Err(ReadError::new(
                "FILE_NOT_FOUND",
                format!("no such file: {}", path.display()),
            ));
        }

        let mut source: calamine::Xlsx<_> =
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

fn cell_value(data: &calamine::Data) -> CellValue {
    match data {
        calamine::Data::String(value) => CellValue::Text(value.clone()),
        calamine::Data::Int(value) => CellValue::Text(value.to_string()),
        calamine::Data::Float(value) => CellValue::Text(value.to_string()),
        calamine::Data::Bool(value) => CellValue::Text(value.to_string()),
        calamine::Data::DateTime(value) => CellValue::Text(value.to_string()),
        calamine::Data::DateTimeIso(value) | calamine::Data::DurationIso(value) => {
            CellValue::Text(value.clone())
        }
        calamine::Data::Empty | calamine::Data::Error(_) => CellValue::Empty,
    }
}
