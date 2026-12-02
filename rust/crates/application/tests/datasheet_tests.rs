use catalog_application::ni::datasheet_html;

const NI_MASTER_PY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../NI/ni_core_master_sales.py"
);

/// Re-extracts the `datasheet_html` literal from the Python reference and
/// compares it with the embedded constant, so the 270-line blob cannot drift.
#[test]
fn embedded_datasheet_matches_the_python_reference() {
    let source = std::fs::read_to_string(NI_MASTER_PY).expect("NI reference source");
    let marker = "datasheet_html = '''";
    let start = source.find(marker).expect("datasheet marker");
    let body_start = start + marker.len();
    let body_end = source[body_start..]
        .find("'''")
        .map(|offset| body_start + offset)
        .expect("datasheet closing marker");

    // Python compiles with universal newlines, and Git may check the Rust
    // source out with CRLF: normalize both sides before comparing.
    let python = source[body_start..body_end].replace("\r\n", "\n");
    assert_eq!(datasheet_html(), python);
}
