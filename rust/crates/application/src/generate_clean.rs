use crate::engine::{
    GenerateError, ImageExistence, build_inventory, build_list_pricebook, build_master,
    build_sale_pricebook, build_sales, inventory_records, price_pair, priced_products,
    rows_normalized,
};
use crate::ports::WorkbookReader;
use catalog_countries::{CountrySpec, bundle_names, effective_rules};
use catalog_domain::{
    ArtifactManifest, Severity, ValidationFinding, ValidationReport, Workbook, XmlDocument,
    to_xml_string,
};
use std::path::Path;

/// The clean bundle: exactly two catalog files, every finding the path
/// produced, and the manifest describing the run.
///
/// `artifacts` is separate from `files` on purpose: price books and inventory
/// are optional extras and must never widen the two-file catalog contract.
#[derive(Debug)]
pub struct CleanBundle {
    pub files: Vec<(String, String)>,
    pub artifacts: Vec<(String, String)>,
    pub findings: ValidationReport,
    pub manifest: ArtifactManifest,
}

/// Whether a clean run also emits the optional NI price books and inventory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Artifacts {
    Disabled,
    Enabled,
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
        Self::run_with(reader, spec, path, run_id, Artifacts::Disabled, None)
    }

    /// `existence` supplies image-verification data (the reference's cache):
    /// `None` is the offline default, where image groups keep the NI
    /// convention and the network check is reported unavailable.
    pub fn run_with(
        reader: &dyn WorkbookReader,
        spec: &CountrySpec,
        path: &Path,
        run_id: &str,
        artifacts: Artifacts,
        existence: Option<&ImageExistence>,
    ) -> Result<CleanBundle, GenerateError> {
        if !spec.source_available {
            return Err(GenerateError::new(
                "UNSUPPORTED_COUNTRY",
                format!("no clean source for {}", spec.country.code()),
            ));
        }

        let rules = effective_rules(spec.country);
        let names = bundle_names(rules);
        let workbook: Workbook = reader
            .read(path)
            .map_err(|err| GenerateError::new("READ_FAILED", err.to_string()))?;

        let (master, master_findings) = build_master(&workbook, spec, existence)?;
        let (sales, sales_findings) = build_sales(&workbook, spec)?;

        let mut findings = master_findings;
        findings.findings.extend(sales_findings.findings);

        // Roadmap 5E: when the country's rules configure image verification
        // (`image_check_url`, HN only) the clean path still performs no
        // network I/O, so the check is explicitly marked unavailable instead
        // of attempted - unless verification data was supplied, where the
        // groups already carry the verified paths. The master falls back to
        // the NI convention paths and emits no per-color group.
        if effective_rules(spec.country).image_check_url.is_some() && existence.is_none() {
            findings
                .findings
                .push(image_verification_unavailable_finding(spec));
        }

        let mut bundle_artifacts: Vec<(String, String)> = Vec::new();
        let mut manifest_artifacts: Vec<String> = Vec::new();
        let mut notes: Vec<String> = Vec::new();

        if artifacts == Artifacts::Enabled {
            // Resolve the data tabs by name: HN's sheet carries three working
            // tabs first, so `sheets[0]` would read an empty sheet.
            let equipment =
                crate::engine::sheet(&workbook, catalog_countries::canonical::CANONICAL_TABS[0])?;
            let planes =
                crate::engine::sheet(&workbook, catalog_countries::canonical::CANONICAL_TABS[1])?;
            let mut product_rows = rows_normalized(equipment);
            product_rows.extend(rows_normalized(planes));

            let priced = priced_products(&product_rows);
            let records = inventory_records(&product_rows, rules);

            let list_xml = to_xml_string(&XmlDocument {
                declaration: true,
                root: build_list_pricebook(&priced, effective_rules(spec.country)),
            });
            let sale_xml = to_xml_string(&XmlDocument {
                declaration: true,
                root: build_sale_pricebook(&priced, effective_rules(spec.country)),
            });
            let inventory_xml = to_xml_string(&XmlDocument {
                declaration: true,
                root: build_inventory(&records, rules),
            });

            for (name, body) in [
                (names.pricebook_list.clone(), list_xml),
                (names.pricebook_sale.clone(), sale_xml),
                (names.inventory.clone(), inventory_xml),
            ] {
                manifest_artifacts.push(name.to_string());
                bundle_artifacts.push((name.to_string(), body));
            }
            // NI derives allocations from the sheet and keeps none when the
            // column is empty; HN always seeds its fixed 1000, so the
            // sheet-driven note and finding are NI-only.
            if rules.inventory_allocation.is_none() {
                notes.push("inventory-allocation=absent-when-sheet-empty".to_string());
            }

            // 5C: HN's PhonePricingMatrix is built from the Sheet while
            // Vlocity has no HN SKUs (`hn_core_phone_pricing.py:1-9`), so it
            // ships with the per-object provisional marker and this manifest
            // note; NI never names the file and stays at three artifacts.
            if let Some(name) = &names.phone_pricing {
                let body = crate::engine::build_phone_pricing(&workbook, rules)?;
                manifest_artifacts.push(name.clone());
                bundle_artifacts.push((name.clone(), body));
                notes.push(
                    "phonepricingmatrix-prices=provisional-sheet-generated-not-official"
                        .to_string(),
                );
            }

            let uncovered = product_rows
                .iter()
                .filter(|row| !row.get("ITEM_CODE").is_empty() && price_pair(row).is_none())
                .count();
            findings.findings.push(coverage_finding(
                spec,
                "PRICE_NOT_COVERED",
                Severity::Warning,
                uncovered,
                "Sheet products without a usable price are omitted from both price books and inventory",
                "fill LIST_PRICE/OFFER_PRICE for those products",
            ));

            if rules.inventory_allocation.is_none() {
                let without_allocation = records
                    .iter()
                    .filter(|record| record.allocation.is_none())
                    .count();
                findings.findings.push(coverage_finding(
                    spec,
                    "INVENTORY_ALLOCATION_ABSENT",
                    Severity::Info,
                    without_allocation,
                    "products keep no invented allocation because ATTR_LIMITE_INVENTARIO is empty",
                    "fill ATTR_LIMITE_INVENTARIO in the workbook to publish stock",
                ));
            }
        }

        let master_file = names.master.clone();
        let sales_file = names.sales.clone();
        let manifest = ArtifactManifest {
            run_id: run_id.to_string(),
            country: spec.country,
            flow: "clean".to_string(),
            inputs: vec![path.to_string_lossy().to_string()],
            outputs: vec![master_file.clone(), sales_file.clone()],
            artifacts: manifest_artifacts,
            reports: Vec::new(),
            notes,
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
            artifacts: bundle_artifacts,
            findings,
            manifest,
        })
    }
}

fn coverage_finding(
    spec: &CountrySpec,
    code: &'static str,
    severity: Severity,
    count: usize,
    consequence: &'static str,
    remediation: &'static str,
) -> ValidationFinding {
    ValidationFinding {
        code,
        severity,
        country: Some(spec.country),
        flow: Some("clean"),
        location: catalog_domain::SourceLocation::sheet(
            catalog_countries::canonical::CANONICAL_TABS[0],
        ),
        entity: Some(format!("{count} products")),
        raw_value: None,
        consequence,
        remediation,
    }
}

/// Roadmap 5E: a country whose rules carry an image-check url (HN only) has a
/// network-bound verification step the clean flow never performs, so it is
/// reported as unavailable rather than attempted. The master keeps building
/// with the offline convention, which is what the consequence states.
fn image_verification_unavailable_finding(spec: &CountrySpec) -> ValidationFinding {
    ValidationFinding {
        code: "IMAGE_VERIFICATION_UNAVAILABLE",
        severity: Severity::Warning,
        country: Some(spec.country),
        flow: Some("generate"),
        location: catalog_domain::SourceLocation::sheet(
            catalog_countries::canonical::CANONICAL_TABS[0],
        ),
        entity: None,
        raw_value: effective_rules(spec.country)
            .image_check_url
            .map(str::to_string),
        consequence: "image verification is unavailable offline, so image groups keep the fixed NI convention paths and no per-color group is emitted",
        remediation: "run the image verification (IMAGE_CHECK_BASE_URL) against the CDN and regenerate to link the verified images",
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
