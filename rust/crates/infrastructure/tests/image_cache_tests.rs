//! Image-verification cache reads (Stage 5 deferred item): the flat
//! `{"path": bool}` JSON the reference generator writes, read through the
//! layer that owns file I/O.

use catalog_infrastructure::read_image_cache;
use std::collections::HashMap;
use std::path::PathBuf;

fn scratch(name: &str, contents: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("image-cache-{name}-{}.json", std::process::id()));
    std::fs::write(&path, contents).unwrap();
    path
}

#[test]
fn a_valid_cache_reads_every_flag() {
    let path = scratch("valid", "{\n\"a/b.jpg\": true,\n\"c/d.jpg\": false\n}");
    let cache = read_image_cache(&path).unwrap();
    let mut expected: HashMap<String, bool> = HashMap::new();
    expected.insert("a/b.jpg".to_string(), true);
    expected.insert("c/d.jpg".to_string(), false);
    assert_eq!(cache, expected);
    let _ = std::fs::remove_file(path);
}

#[test]
fn a_missing_file_is_an_error_not_a_panic() {
    let path = std::env::temp_dir().join("image-cache-absolutely-missing.json");
    assert!(read_image_cache(&path).is_err());
}

#[test]
fn malformed_json_is_an_error_not_a_panic() {
    let path = scratch("broken", "{not json");
    assert!(read_image_cache(&path).is_err());
    let _ = std::fs::remove_file(path);
}
