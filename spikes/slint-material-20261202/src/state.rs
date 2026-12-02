#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Generate,
    Merge,
    Catalog,
    Templates,
    Deletion,
}

impl View {
    pub fn as_str(self) -> &'static str {
        match self {
            View::Generate => "Generate",
            View::Merge => "Merge",
            View::Catalog => "Catalog",
            View::Templates => "Templates",
            View::Deletion => "Deletion",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "Generate" => Some(View::Generate),
            "Merge" => Some(View::Merge),
            "Catalog" => Some(View::Catalog),
            "Templates" => Some(View::Templates),
            "Deletion" => Some(View::Deletion),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    Idle,
    Inspecting,
    ValidationReady,
    Generating,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunEvent {
    StartInspection,
    InspectionReady,
    Cancel,
    ConfirmGenerate,
    GenerationCompleted,
    GenerationFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateError {
    InvalidTransition,
    AlreadyTerminal,
}

impl StateError {
    pub fn code(self) -> &'static str {
        match self {
            StateError::InvalidTransition => "invalid_transition",
            StateError::AlreadyTerminal => "already_terminal",
        }
    }
}

pub fn transition(
    state: RunState,
    event: RunEvent,
) -> Result<RunState, StateError> {
    use RunEvent::*;
    use RunState::*;

    match (state, event) {
        (Idle, StartInspection) => Ok(Inspecting),
        (Inspecting, InspectionReady) => Ok(ValidationReady),
        (ValidationReady, Cancel) => Ok(Idle),
        (ValidationReady, ConfirmGenerate) => Ok(Generating),
        (Generating, GenerationCompleted) => Ok(Completed),
        (Generating, GenerationFailed) => Ok(Failed),
        (Completed, _) | (Failed, _) => Err(StateError::AlreadyTerminal),
        _ => Err(StateError::InvalidTransition),
    }
}
