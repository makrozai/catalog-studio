use catalog_application::{
    InspectWorkbook, InspectionEvent, InspectionState, ProgressEvent, ProgressSink,
    TransitionError, WorkbookReader, inspect_structure,
};
use catalog_domain::{CellValue, Country, ReadError, Workbook, Worksheet};
use std::path::Path;

fn transition(
    state: InspectionState,
    event: InspectionEvent,
) -> Result<InspectionState, TransitionError> {
    catalog_application::transition(state, event)
}

fn go(from: InspectionState, event: InspectionEvent) -> InspectionState {
    transition(from, event).unwrap_or_else(|err| panic!("{:?} + {:?} -> {}", from, event, err.code))
}

#[test]
fn happy_path_follows_the_approved_flow() {
    let mut state = InspectionState::CountrySelected;
    state = go(state, InspectionEvent::SelectWorkbook);
    assert_eq!(state, InspectionState::WorkbookSelected);
    state = go(state, InspectionEvent::StartInspection);
    state = go(state, InspectionEvent::InspectionFinished);
    assert_eq!(state, InspectionState::ValidationReady);
    state = go(state, InspectionEvent::ValidGenerate);
    assert_eq!(state, InspectionState::Generating);
    state = go(state, InspectionEvent::GenerationSucceeded);
    assert_eq!(state, InspectionState::Completed);
}

#[test]
fn cancel_returns_to_workbook_selection_without_generating() {
    let state = go(InspectionState::ValidationReady, InspectionEvent::Cancel);
    assert_eq!(state, InspectionState::WorkbookSelected);
}

#[test]
fn cancel_is_rejected_outside_validation_ready() {
    for state in [
        InspectionState::CountrySelected,
        InspectionState::Inspecting,
        InspectionState::Generating,
        InspectionState::Completed,
    ] {
        let err = catalog_application::transition(state, InspectionEvent::Cancel).unwrap_err();
        assert_eq!(err.code, "INVALID_TRANSITION", "state {:?}", state);
    }
}

#[test]
fn both_generate_events_are_accepted_only_from_validation_ready() {
    for event in [
        InspectionEvent::ValidGenerate,
        InspectionEvent::GenerateAnyway,
    ] {
        assert_eq!(
            go(InspectionState::ValidationReady, event),
            InspectionState::Generating
        );
        assert!(catalog_application::transition(InspectionState::WorkbookSelected, event).is_err());
    }
}

#[test]
fn generation_can_only_end_in_completed_or_failed() {
    assert_eq!(
        go(
            InspectionState::Generating,
            InspectionEvent::GenerationSucceeded
        ),
        InspectionState::Completed
    );
    assert_eq!(
        go(
            InspectionState::Generating,
            InspectionEvent::GenerationFailed
        ),
        InspectionState::Failed
    );
    assert!(
        catalog_application::transition(
            InspectionState::ValidationReady,
            InspectionEvent::GenerationSucceeded
        )
        .is_err()
    );
}

#[test]
fn completed_and_failed_can_restart_the_flow() {
    assert_eq!(
        transition(InspectionState::Completed, InspectionEvent::SelectWorkbook),
        Ok(InspectionState::WorkbookSelected)
    );
    assert_eq!(
        transition(InspectionState::Failed, InspectionEvent::SelectWorkbook),
        Ok(InspectionState::WorkbookSelected)
    );
}

#[test]
fn the_machine_handles_two_runs_in_one_session() {
    // ValidationReady --ValidGenerate--> Generating --GenerationSucceeded--> Completed
    let mut state = go(
        InspectionState::ValidationReady,
        InspectionEvent::ValidGenerate,
    );
    assert_eq!(state, InspectionState::Generating);
    state = go(state, InspectionEvent::GenerationSucceeded);
    assert_eq!(state, InspectionState::Completed);
    // --SelectWorkbook--> WorkbookSelected --StartInspection--> Inspecting
    state = go(state, InspectionEvent::SelectWorkbook);
    assert_eq!(state, InspectionState::WorkbookSelected);
    state = go(state, InspectionEvent::StartInspection);
    assert_eq!(state, InspectionState::Inspecting);
    // --InspectionFinished--> ValidationReady --ValidGenerate--> Generating
    // --GenerationFailed--> Failed
    state = go(state, InspectionEvent::InspectionFinished);
    assert_eq!(state, InspectionState::ValidationReady);
    state = go(state, InspectionEvent::ValidGenerate);
    assert_eq!(state, InspectionState::Generating);
    state = go(state, InspectionEvent::GenerationFailed);
    assert_eq!(state, InspectionState::Failed);
}

/// Records every event so the order can be asserted.
struct RecordingSink(Vec<ProgressEvent>);

impl ProgressSink for RecordingSink {
    fn emit(&mut self, event: ProgressEvent) {
        self.0.push(event);
    }
}

#[test]
fn progress_stages_are_select_read_analyze_ready() {
    let mut sink = RecordingSink(vec![]);
    InspectWorkbook::run(
        &FakeReader,
        catalog_countries::spec(Country::Ni),
        Path::new("in-memory.xlsx"),
        &mut sink,
    )
    .unwrap();

    let stages: Vec<&str> = sink.0.iter().map(|event| event.stage).collect();
    assert_eq!(stages, vec!["select", "read", "analyze", "ready"]);
    assert_eq!(
        sink.0.iter().map(|event| event.code).collect::<Vec<_>>(),
        vec![
            "INSPECT_SELECT",
            "INSPECT_READ",
            "INSPECT_ANALYZE",
            "INSPECT_READY"
        ]
    );
    assert!(sink.0.iter().all(|event| event.total == 4));
}

struct FakeReader;

impl WorkbookReader for FakeReader {
    fn read(&self, _path: &Path) -> Result<Workbook, ReadError> {
        let spec = catalog_countries::spec(Country::Ni);
        let sheets = spec
            .required_columns
            .iter()
            .map(|(tab, columns)| Worksheet {
                name: (*tab).to_string(),
                rows: vec![
                    columns
                        .iter()
                        .map(|column| CellValue::Text((*column).to_string()))
                        .collect(),
                    columns
                        .iter()
                        .map(|_| CellValue::Text("x".into()))
                        .collect(),
                ],
            })
            .collect();
        Ok(Workbook {
            source_path: Path::new("in-memory.xlsx").to_path_buf(),
            sheets,
        })
    }
}

#[test]
fn structure_detection_is_reachable_through_the_port() {
    let workbook = FakeReader.read(Path::new("in-memory.xlsx")).unwrap();
    let report = inspect_structure(&workbook, catalog_countries::spec(Country::Ni));
    assert!(!report.has_errors());
}
