//! Single home of the path-component check every join of a caller-supplied
//! name goes through (tech-debt E2): `output_path`, `xml_write` and
//! `run_dir` share this one `pub(crate)` predicate instead of keeping a
//! private copy each.

use std::path::{Component, Path};

/// `true` when `name` is exactly one normal path component — never `..`,
/// an absolute path, a prefix or a multi-component value — so joining it
/// onto a directory it does not own cannot escape that directory.
pub(crate) fn is_single_normal_component(name: &str) -> bool {
    let mut components = Path::new(name).components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
}

#[cfg(test)]
mod tests {
    /// Exactly one definition in the crate: a second private copy would
    /// drift from the one that guards the joins. The needle is built with
    /// `concat!` so this test's own source never matches it.
    #[test]
    fn the_crate_keeps_exactly_one_component_validator() {
        let needle = concat!("fn ", "is_single_normal_component");
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut definitions = 0;
        for entry in std::fs::read_dir(&src).expect("crate src dir").flatten() {
            let path = entry.path();
            if path.extension() == Some(std::ffi::OsStr::new("rs")) {
                let text = std::fs::read_to_string(&path).expect("readable source");
                definitions += text.matches(needle).count();
            }
        }
        assert_eq!(
            definitions, 1,
            "expected one shared validator, found {definitions}"
        );
    }
}
