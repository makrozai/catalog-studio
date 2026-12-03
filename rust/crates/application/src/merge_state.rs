//! The merge flow states, mirroring the approved staging merge machine:
//! selection → inspection → preview → applying → completed | failed.
//!
//! Decisions (global/entity/attribute) do not transition stages — they
//! mutate the `MergeReview` while the stage is `PreviewReady`. Completeness
//! is checked by the caller and by `merge_manual`; this machine only guards
//! stage legality.

use crate::inspection_state::TransitionError;

/// Where the merge tab is in its flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeStage {
    InputsSelected,
    Inspecting,
    PreviewReady,
    Applying,
    Completed,
    Failed,
}

/// Events the flow accepts. The UI decides which are offered; the machine
/// decides which are legal from the current stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeEvent {
    SelectInputs,
    StartInspection,
    InspectionFinished,
    InspectionFailed,
    Apply,
    ApplySucceeded,
    ApplyFailed,
    Cancel,
}

/// Pure transition function. Everything outside the table is
/// `INVALID_TRANSITION`. `Applying` has no cancel: the emitter is atomic and
/// the spec allows cancellation only at explicit safe boundaries.
pub fn transition(stage: MergeStage, event: MergeEvent) -> Result<MergeStage, TransitionError> {
    use MergeEvent::*;
    use MergeStage::*;

    match (stage, event) {
        (InputsSelected, SelectInputs) => Ok(InputsSelected),
        (InputsSelected, StartInspection) => Ok(Inspecting),
        (Inspecting, InspectionFinished) => Ok(PreviewReady),
        (Inspecting, InspectionFailed) => Ok(Failed),
        (PreviewReady, SelectInputs) => Ok(InputsSelected),
        (PreviewReady, Apply) => Ok(Applying),
        (PreviewReady, Cancel) => Ok(InputsSelected),
        (Applying, ApplySucceeded) => Ok(Completed),
        (Applying, ApplyFailed) => Ok(Failed),
        (Completed, SelectInputs) => Ok(InputsSelected),
        (Failed, SelectInputs) => Ok(InputsSelected),
        (Failed, StartInspection) => Ok(Inspecting),
        (Failed, Apply) => Ok(Applying),
        _ => Err(TransitionError::invalid()),
    }
}
