use makrozai_catalog_spike_lib::state::{RunEvent, RunState, StateError, View, transition};

#[test]
fn valid_run_transitions_follow_the_approved_flow() {
    let state = transition(RunState::Idle, RunEvent::StartInspection).unwrap();
    assert_eq!(state, RunState::Inspecting);

    let state = transition(state, RunEvent::InspectionReady).unwrap();
    assert_eq!(state, RunState::ValidationReady);

    let cancelled = transition(state, RunEvent::Cancel).unwrap();
    assert_eq!(cancelled, RunState::Idle);

    let state = transition(state, RunEvent::ConfirmGenerate).unwrap();
    assert_eq!(state, RunState::Generating);

    let completed = transition(state, RunEvent::GenerationCompleted).unwrap();
    assert_eq!(completed, RunState::Completed);

    let failed = transition(state, RunEvent::GenerationFailed).unwrap();
    assert_eq!(failed, RunState::Failed);
}

#[test]
fn completed_rejects_confirmation_as_terminal() {
    let error = transition(RunState::Completed, RunEvent::ConfirmGenerate).unwrap_err();

    assert_eq!(error, StateError::AlreadyTerminal);
    assert_eq!(error.code(), "already_terminal");
}

#[test]
fn failed_rejects_cancel_as_terminal() {
    let error = transition(RunState::Failed, RunEvent::Cancel).unwrap_err();

    assert_eq!(error, StateError::AlreadyTerminal);
    assert_eq!(error.code(), "already_terminal");
}

#[test]
fn invalid_combinations_use_stable_error_code() {
    let error = transition(RunState::Idle, RunEvent::Cancel).unwrap_err();

    assert_eq!(error, StateError::InvalidTransition);
    assert_eq!(error.code(), "invalid_transition");
}

#[test]
fn view_strings_match_navigation_contract() {
    for view in [
        View::Generate,
        View::Merge,
        View::Catalog,
        View::Templates,
        View::Deletion,
    ] {
        assert_eq!(View::parse(view.as_str()), Some(view));
    }

    assert_eq!(View::parse("Unknown"), None);
}
