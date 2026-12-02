/// One step of inspection progress. `stage` groups events for the UI; `code`
/// is the stable machine-readable identifier used in logs and reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressEvent {
    pub stage: &'static str,
    pub current: u32,
    pub total: u32,
    pub code: &'static str,
}
