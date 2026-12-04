use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DifferenceKind {
    TextValue,
    AttributeValue,
    MissingElement,
    ExtraElement,
}

/// One canonical difference between two documents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllowedDifference {
    pub path: String,
    pub kind: DifferenceKind,
    pub left: String,
    pub right: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComparisonReport {
    pub equal: bool,
    pub differences: Vec<AllowedDifference>,
}

impl ComparisonReport {
    pub fn identical() -> Self {
        Self {
            equal: true,
            differences: vec![],
        }
    }
}
