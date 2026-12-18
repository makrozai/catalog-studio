pub mod engine;
pub mod generate_clean;
pub mod inspect;
pub mod inspection_state;
pub mod merge_bundle;
pub mod merge_review;
pub mod merge_state;
pub mod ports;
pub mod progress;
pub mod template;

pub use engine::merge::merge_master;
pub use generate_clean::{Artifacts, CleanBundle, GenerateCleanCatalog};
pub use merge_bundle::{
    ArtifactInputs, DECISION_REPORT_FILE, MergeBundle, MergeError, MergeInputs, merge_approve_all,
    merge_manual, merge_output_prefix, merge_preview, merge_preview_with_country,
};
pub use merge_review::{
    Decision, DecisionJournal, EffectiveState, EntityId, LoggedChange, MergeReview, MergeSource,
    ProposedChange, ReviewCounts, ReviewFilter, ReviewRow,
};
pub use merge_state::{MergeEvent, MergeStage};

pub use inspect::{InspectError, InspectWorkbook, inspect_structure};
pub use inspection_state::{InspectionEvent, InspectionState, TransitionError, transition};
pub use ports::{ProgressSink, TemplateWriter, WorkbookReader, XmlReader};
pub use progress::ProgressEvent;
pub use template::{GenerateCountryTemplate, TemplateError};
