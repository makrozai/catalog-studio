use catalog_application::engine::datasheet_html;

const NI_MASTER_PY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../legacy/NI/ni_core_master_sales.py"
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

    // `rustc` normalises CRLF in source literals to LF, while the Python
    // slice keeps whatever newline style the checkout uses; both sides are
    // compared as repository text (LF), the same way the master parity test
    // reads the baseline.
    let python = source[body_start..body_end].replace("\r\n", "\n");
    let embedded = datasheet_html().replace("\r\n", "\n");
    assert_eq!(embedded, python);
}
