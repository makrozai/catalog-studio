use crate::ni::{GenerateError, build_master, build_sales};
use crate::ports::WorkbookReader;
use catalog_countries::CountrySpec;
use catalog_domain::{ArtifactManifest, ValidationReport, Workbook, XmlDocument, to_xml_string};
use std::path::Path;

/// Output prefix from `NI/ni_core_cabecera_master_sales.py:33`
/// (`NI_PREFIJO_SALIDA`, default `NI-cargaX`).
const OUTPUT_PREFIX: &str = "NI-cargaX";

/// The clean bundle: exactly two catalog files, every finding the path
/// produced, and the manifest describing the run.
#[derive(Debug)]
pub struct CleanBundle {
    pub files: Vec<(String, String)>,
    pub findings: ValidationReport,
    pub manifest: ArtifactManifest,
}

/// Use case 1 from the design, specialised to clean generation: read the local
/// workbook and produce the master and sales documents without touching the
/// filesystem. No network, no staging content, no third artifact.
pub struct GenerateCleanCatalog;

impl GenerateCleanCatalog {
    pub fn run(
        reader: &dyn WorkbookReader,
        spec: &CountrySpec,
        path: &Path,
        run_id: &str,
    ) -> Result<CleanBundle, GenerateError> {
        if !spec.source_available {
            return Err(GenerateError::new(
                "UNSUPPORTED_COUNTRY",
                format!("no clean source for {}", spec.country.code()),
            ));
        }

        let workbook: Workbook = reader
            .read(path)
            .map_err(|err| GenerateError::new("READ_FAILED", err.to_string()))?;

        let (master, master_findings) = build_master(&workbook, spec)?;
        let (sales, sales_findings) = build_sales(&workbook, spec)?;

        let mut findings = master_findings;
        findings.findings.extend(sales_findings.findings);

        let master_file = format!("{OUTPUT_PREFIX}-master.xml");
        let sales_file = format!("{OUTPUT_PREFIX}-sales.xml");
        let manifest = ArtifactManifest {
            run_id: run_id.to_string(),
            country: spec.country,
            flow: "clean".to_string(),
            inputs: vec![path.to_string_lossy().to_string()],
            outputs: vec![master_file.clone(), sales_file.clone()],
            created_at: iso_utc_now(),
        };

        Ok(CleanBundle {
            files: vec![
                (
                    master_file,
                    to_xml_string(&XmlDocument {
                        declaration: true,
                        root: master,
                    }),
                ),
                (
                    sales_file,
                    to_xml_string(&XmlDocument {
                        declaration: true,
                        root: sales,
                    }),
                ),
            ],
            findings,
            manifest,
        })
    }
}

/// RFC 3339 UTC timestamp without pulling in a date crate.
pub fn iso_utc_now() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0);
    format_utc(seconds)
}

fn format_utc(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64;
    let seconds_of_day = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        seconds_of_day / 3600,
        (seconds_of_day % 3600) / 60,
        seconds_of_day % 60
    )
}

/// Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = (shifted - era * 146_097) as u64;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era as i64 + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_prime + 2) / 5 + 1) as u32;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

#[cfg(test)]
mod tests {
    use super::civil_from_days;

    #[test]
    fn epoch_is_1970_01_01() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
    }

    #[test]
    fn known_dates_convert_correctly() {
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(civil_from_days(20_789), (2026, 12, 2));
    }
}
