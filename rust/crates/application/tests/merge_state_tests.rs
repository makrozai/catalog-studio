//! Merge flow machine tests (Stage 4B Task 5), mirroring the approved
//! staging merge flow: selection → inspection → preview → apply → outcome.

use catalog_application::merge_state::{MergeEvent, MergeStage, transition};

fn go(from: MergeStage, event: MergeEvent) -> MergeStage {
    transition(from, event).expect("transition must be legal")
}

#[test]
fn happy_path_follows_the_approved_flow() {
    let stage = go(MergeStage::InputsSelected, MergeEvent::StartInspection);
    assert_eq!(stage, MergeStage::Inspecting);
    let stage = go(stage, MergeEvent::InspectionFinished);
    assert_eq!(stage, MergeStage::PreviewReady);
    let stage = go(stage, MergeEvent::Apply);
    assert_eq!(stage, MergeStage::Applying);
    let stage = go(stage, MergeEvent::ApplySucceeded);
    assert_eq!(stage, MergeStage::Completed);
}

#[test]
fn apply_is_accepted_from_preview_ready_and_retryable_after_a_failure() {
    // `Failed` is the retry stage (see `a_failed_preview_can_retry_or_reselect`);
    // everywhere else Apply has no legal path.
    for stage in [
        MergeStage::InputsSelected,
        MergeStage::Inspecting,
        MergeStage::Completed,
        MergeStage::Applying,
    ] {
        let error = transition(stage, MergeEvent::Apply).unwrap_err();
        assert_eq!(error.code, "INVALID_TRANSITION", "Apply from {stage:?}");
    }
    assert_eq!(
        go(MergeStage::Failed, MergeEvent::Apply),
        MergeStage::Applying
    );
}

#[test]
fn a_failed_preview_can_retry_or_reselect() {
    let failed = go(MergeStage::Inspecting, MergeEvent::InspectionFailed);
    assert_eq!(failed, MergeStage::Failed);
    // Retry with the same inputs...
    assert_eq!(
        go(failed, MergeEvent::StartInspection),
        MergeStage::Inspecting
    );
    // ...or re-select them.
    assert_eq!(
        go(failed, MergeEvent::SelectInputs),
        MergeStage::InputsSelected
    );
    // A failed apply offers the same two exits.
    let failed = go(MergeStage::Applying, MergeEvent::ApplyFailed);
    assert_eq!(failed, MergeStage::Failed);
    assert_eq!(go(failed, MergeEvent::Apply), MergeStage::Applying);
    assert_eq!(
        go(failed, MergeEvent::SelectInputs),
        MergeStage::InputsSelected
    );
}

#[test]
fn cancel_returns_to_inputs_without_applying() {
    assert_eq!(
        go(MergeStage::PreviewReady, MergeEvent::Cancel),
        MergeStage::InputsSelected
    );
    for stage in [
        MergeStage::InputsSelected,
        MergeStage::Inspecting,
        MergeStage::Applying,
        MergeStage::Completed,
        MergeStage::Failed,
    ] {
        assert!(
            transition(stage, MergeEvent::Cancel).is_err(),
            "Cancel from {stage:?}"
        );
    }
}

#[test]
fn reselect_is_rejected_while_inspecting_or_applying() {
    assert!(transition(MergeStage::Inspecting, MergeEvent::SelectInputs).is_err());
    assert!(transition(MergeStage::Applying, MergeEvent::SelectInputs).is_err());
    // ...but every settled stage accepts it.
    for stage in [
        MergeStage::InputsSelected,
        MergeStage::PreviewReady,
        MergeStage::Completed,
        MergeStage::Failed,
    ] {
        assert_eq!(
            go(stage, MergeEvent::SelectInputs),
            MergeStage::InputsSelected,
            "SelectInputs from {stage:?}"
        );
    }
}
