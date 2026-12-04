use crate::progress::ProgressEvent;
use crate::template::TemplateError;
use catalog_domain::{ReadError, TemplateSpec, Workbook};
use std::path::Path;

/// Input port: how the application gets a workbook without depending on a
/// concrete XLSX library.
pub trait WorkbookReader {
    fn read(&self, path: &Path) -> Result<Workbook, ReadError>;
}

/// Output port: how inspection reports progress without owning a UI.
pub trait ProgressSink {
    fn emit(&mut self, event: ProgressEvent);
}

impl ProgressSink for Vec<ProgressEvent> {
    fn emit(&mut self, event: ProgressEvent) {
        self.push(event);
    }
}

/// Output port: how templates reach a file without the application owning a
/// spreadsheet writer.
pub trait TemplateWriter {
    fn write(&self, spec: &TemplateSpec, path: &Path) -> Result<(), TemplateError>;
}
