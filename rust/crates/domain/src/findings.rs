use crate::{Country, SourceLocation};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

/// One structured finding. `code` is stable and machine-readable; user-facing
/// text lives in `consequence` and `remediation`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationFinding {
    pub code: &'static str,
    pub severity: Severity,
    pub country: Option<Country>,
    pub flow: Option<&'static str>,
    pub location: SourceLocation,
    pub entity: Option<String>,
    pub raw_value: Option<String>,
    pub consequence: &'static str,
    pub remediation: &'static str,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValidationReport {
    pub findings: Vec<ValidationFinding>,
}

impl ValidationReport {
    pub fn error_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|finding| finding.severity == Severity::Error)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|finding| finding.severity == Severity::Warning)
            .count()
    }

    pub fn has_errors(&self) -> bool {
        self.error_count() > 0
    }

    pub fn codes(&self) -> Vec<&'static str> {
        self.findings.iter().map(|finding| finding.code).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(code: &'static str, severity: Severity) -> ValidationFinding {
        ValidationFinding {
            code,
            severity,
            country: Some(Country::Ni),
            flow: Some("inspect"),
            location: SourceLocation::sheet("CATEGORY_SALES"),
            entity: None,
            raw_value: None,
            consequence: "downstream generation skips this row",
            remediation: "fill the missing value and re-upload",
        }
    }

    #[test]
    fn report_partitions_counts_by_severity_and_keeps_codes_stable() {
        let mut report = ValidationReport { findings: vec![] };
        report
            .findings
            .push(finding("TAB_MISSING", Severity::Error));
        report
            .findings
            .push(finding("ROW_DUPLICATE_ITEM", Severity::Warning));
        report.findings.push(finding("TAB_EXTRA", Severity::Info));
        assert_eq!(report.error_count(), 1);
        assert_eq!(report.warning_count(), 1);
        assert!(report.has_errors());
        assert_eq!(
            report.codes(),
            vec!["TAB_MISSING", "ROW_DUPLICATE_ITEM", "TAB_EXTRA"]
        );
    }
}
