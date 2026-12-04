use catalog_application::{TemplateError, TemplateWriter};
use catalog_domain::TemplateSpec;
use rust_xlsxwriter::{Workbook, XlsxError};
use std::path::Path;

/// Writes template workbooks with `rust_xlsxwriter`. Write-only by design:
/// reading always goes through [`crate::CalamineReader`].
pub struct XlsxTemplateWriter;

impl TemplateWriter for XlsxTemplateWriter {
    fn write(&self, spec: &TemplateSpec, path: &Path) -> Result<(), TemplateError> {
        let mut workbook = Workbook::new();

        for sheet_spec in &spec.sheets {
            let sheet = workbook.add_worksheet();
            sheet.set_name(&sheet_spec.name).map_err(write_error)?;

            for (column, header) in sheet_spec.headers.iter().enumerate() {
                sheet
                    .write_string(0, column as u16, header)
                    .map_err(write_error)?;
            }

            for (row_index, row) in sheet_spec.rows.iter().enumerate() {
                for (column, value) in row.iter().enumerate() {
                    sheet
                        .write_string((row_index + 1) as u32, column as u16, value)
                        .map_err(write_error)?;
                }
            }
        }

        workbook.save(path).map_err(write_error)?;
        Ok(())
    }
}

fn write_error(err: XlsxError) -> TemplateError {
    TemplateError::new("TEMPLATE_WRITE_FAILED", err.to_string())
}
