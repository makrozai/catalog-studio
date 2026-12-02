use crate::progress::ProgressEvent;
use catalog_domain::{ReadError, Workbook};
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
