/// Inspection flow states, mirroring the approved clean-generation machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectionState {
    CountrySelected,
    WorkbookSelected,
    Inspecting,
    ValidationReady,
    Generating,
    Completed,
    Failed,
}

/// Events the flow accepts. The UI decides which are offered; the machine
/// decides which are legal from the current state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectionEvent {
    SelectWorkbook,
    StartInspection,
    InspectionFinished,
    Cancel,
    ValidGenerate,
    GenerateAnyway,
    GenerationSucceeded,
    GenerationFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransitionError {
    pub code: &'static str,
}

impl TransitionError {
    /// The one error every pure transition function returns for an illegal
    /// (state, event) pair.
    pub const fn invalid() -> Self {
        Self {
            code: "INVALID_TRANSITION",
        }
    }
}

impl std::fmt::Display for TransitionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code)
    }
}

impl std::error::Error for TransitionError {}

/// Pure transition function. Inspection never writes output, so `Cancel`
/// returns to `WorkbookSelected` and there is no path from a cancelled
/// inspection to `Generating`.
pub fn transition(
    state: InspectionState,
    event: InspectionEvent,
) -> Result<InspectionState, TransitionError> {
    use InspectionEvent::*;
    use InspectionState::*;

    match (state, event) {
        (CountrySelected, SelectWorkbook) => Ok(WorkbookSelected),
        (WorkbookSelected, StartInspection) => Ok(Inspecting),
        (Inspecting, InspectionFinished) => Ok(ValidationReady),
        (ValidationReady, Cancel) => Ok(WorkbookSelected),
        (ValidationReady, ValidGenerate | GenerateAnyway) => Ok(Generating),
        (Generating, GenerationSucceeded) => Ok(Completed),
        (Generating, GenerationFailed) => Ok(Failed),
        (Completed, SelectWorkbook) => Ok(WorkbookSelected),
        (Failed, SelectWorkbook) => Ok(WorkbookSelected),
        _ => Err(TransitionError::invalid()),
    }
}
