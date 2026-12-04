use catalog_domain::Country;
use std::path::Path;

use crate::ports::TemplateWriter;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateError {
    code: &'static str,
    message: String,
}

impl TemplateError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn code(&self) -> &'static str {
        self.code
    }
}

impl std::fmt::Display for TemplateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for TemplateError {}

/// Use case 2 from the design: produce a downloadable synthetic workbook that
/// passes inspection for the selected country.
pub struct GenerateCountryTemplate;

impl GenerateCountryTemplate {
    pub fn run(
        country: Country,
        path: &Path,
        writer: &dyn TemplateWriter,
    ) -> Result<(), TemplateError> {
        let spec = catalog_countries::template_spec(country).ok_or_else(|| {
            TemplateError::new(
                "COUNTRY_BLOCKED",
                format!("no template source for {} yet", country.code()),
            )
        })?;
        writer.write(&spec, path)
    }
}
