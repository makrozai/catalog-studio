//! The image-verification cache: the flat `{"path": bool}` JSON the
//! reference generator writes (`legacy/HN/hn_core_cabecera_master_sales.py:21`).
//! File I/O lives in this layer; the application receives the parsed map
//! through `ImageExistence::from_cache`.

use catalog_domain::ReadError;
use std::collections::HashMap;
use std::path::Path;

/// Reads the cache at `path`; a missing or malformed file is an error the
/// caller may fall back from, never a panic.
pub fn read_image_cache(path: &Path) -> Result<HashMap<String, bool>, ReadError> {
    let text = std::fs::read_to_string(path)
        .map_err(|err| ReadError::new("CACHE_READ_FAILED", format!("{}: {err}", path.display())))?;
    serde_json::from_str(&text).map_err(|err| ReadError::new("CACHE_PARSE_FAILED", err.to_string()))
}
