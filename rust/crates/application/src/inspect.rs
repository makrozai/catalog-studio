use crate::ports::{ProgressSink, WorkbookReader};
use crate::progress::ProgressEvent;
use catalog_countries::CountrySpec;
use catalog_domain::{
    ReadError, Severity, SourceLocation, ValidationFinding, ValidationReport, Workbook,
};
use std::path::Path;

/// Runs canonical tab/column detection over a workbook and returns every
/// finding with the location, consequence, and remediation that apply.
pub fn inspect_structure(workbook: &Workbook, spec: &CountrySpec) -> ValidationReport {
    let mut findings = Vec::new();

    for tab in spec.required_tabs {
        let Some(sheet) = workbook.sheet(tab) else {
            findings.push(finding(
                spec,
                "TAB_MISSING",
                Severity::Error,
                SourceLocation::sheet(*tab),
                "products and categories from this sheet are skipped, so the generated catalog would be incomplete",
                "add the sheet with the exact canonical name and re-upload",
            ));
            continue;
        };

        if sheet.rows.is_empty() {
            findings.push(finding(
                spec,
                "HEADER_ROW_MISSING",
                Severity::Error,
                SourceLocation::sheet(*tab),
                "the sheet has no header row, so no column can be resolved",
                "restore the header row and re-upload",
            ));
            continue;
        }

        if sheet.data_rows().is_empty() {
            findings.push(finding(
                spec,
                "SHEET_EMPTY",
                Severity::Warning,
                SourceLocation::sheet(*tab),
                "the sheet has no data rows, so this section contributes nothing to the catalog",
                "fill at least one data row and re-upload",
            ));
        }

        let header = sheet.header();
        if let Some((_, required)) = spec.required_columns.iter().find(|(name, _)| name == tab) {
            for column in *required {
                if !header.iter().any(|cell| cell == column) {
                    findings.push(finding(
                        spec,
                        "COLUMN_MISSING",
                        Severity::Error,
                        column_location(tab, column),
                        "rows cannot be mapped without this column, so affected entities are dropped",
                        "add the column header exactly as specified and re-upload",
                    ));
                }
            }
        }
    }

    for sheet in &workbook.sheets {
        if !spec.required_tabs.contains(&sheet.name.as_str()) {
            findings.push(finding(
                spec,
                "TAB_EXTRA",
                Severity::Info,
                SourceLocation::sheet(sheet.name.clone()),
                "the sheet is ignored during generation",
                "remove or rename the sheet if it was not intended",
            ));
        }
    }

    ValidationReport { findings }
}

fn column_location(sheet: &str, column: &str) -> SourceLocation {
    SourceLocation {
        sheet: sheet.to_string(),
        row: Some(1),
        column: Some(column.to_string()),
    }
}

fn finding(
    spec: &CountrySpec,
    code: &'static str,
    severity: Severity,
    location: SourceLocation,
    consequence: &'static str,
    remediation: &'static str,
) -> ValidationFinding {
    ValidationFinding {
        code,
        severity,
        country: Some(spec.country),
        flow: Some("inspect"),
        location,
        entity: None,
        raw_value: None,
        consequence,
        remediation,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectError {
    code: &'static str,
    message: String,
}

impl InspectError {
    pub fn code(&self) -> &'static str {
        self.code
    }
}

impl std::fmt::Display for InspectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for InspectError {}

impl From<ReadError> for InspectError {
    fn from(err: ReadError) -> Self {
        Self {
            code: err.code(),
            message: err.message().to_string(),
        }
    }
}

/// Use case 1 from the design: read a local workbook and report structured
/// findings. Performs no network I/O and writes nothing.
pub struct InspectWorkbook;

impl InspectWorkbook {
    pub fn run(
        reader: &dyn WorkbookReader,
        spec: &CountrySpec,
        path: &Path,
        sink: &mut dyn ProgressSink,
    ) -> Result<ValidationReport, InspectError> {
        sink.emit(ProgressEvent {
            stage: "select",
            current: 1,
            total: 4,
            code: "INSPECT_SELECT",
        });

        let workbook = reader.read(path)?;
        sink.emit(ProgressEvent {
            stage: "read",
            current: 2,
            total: 4,
            code: "INSPECT_READ",
        });

        let report = inspect_structure(&workbook, spec);
        sink.emit(ProgressEvent {
            stage: "analyze",
            current: 3,
            total: 4,
            code: "INSPECT_ANALYZE",
        });
        sink.emit(ProgressEvent {
            stage: "ready",
            current: 4,
            total: 4,
            code: "INSPECT_READY",
        });

        Ok(report)
    }
}
