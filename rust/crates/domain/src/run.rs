use crate::Country;
use serde::{Deserialize, Serialize};

/// What a run produced and what it consumed. Stored next to the artifacts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactManifest {
    pub run_id: String,
    pub country: Country,
    pub flow: String,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    /// Optional artifact filenames (price books, inventory). Empty when the
    /// run produced only the two catalog files.
    #[serde(default)]
    pub artifacts: Vec<String>,
    /// Auxiliary files written next to the run (for example the merge
    /// decision report). Never Business Manager imports: those are `outputs`.
    #[serde(default)]
    pub reports: Vec<String>,
    /// Free-form run notes, e.g. the approved stock policy.
    #[serde(default)]
    pub notes: Vec<String>,
    pub created_at: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_round_trips_through_json() {
        let manifest = ArtifactManifest {
            run_id: "run-1".into(),
            country: Country::Ni,
            flow: "clean".into(),
            inputs: vec!["source.xlsx".into()],
            outputs: vec![],
            artifacts: vec![],
            reports: vec![],
            notes: vec![],
            created_at: "2026-12-02T00:00:00Z".into(),
        };
        let json = serde_json::to_string(&manifest).unwrap();
        let back: ArtifactManifest = serde_json::from_str(&json).unwrap();
        assert_eq!(back.run_id, "run-1");
        assert_eq!(back.country, Country::Ni);
        assert_eq!(back.flow, "clean");
    }
}
