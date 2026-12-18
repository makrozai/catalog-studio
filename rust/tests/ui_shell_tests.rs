use std::path::PathBuf;

const SPIKE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../spikes/slint-material-20261202"
);

fn asset(name: &str) -> String {
    format!("{}/assets/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn walk(root: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![PathBuf::from(root)];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                out.push(path);
            }
        }
    }
    out
}

#[test]
fn the_material_library_and_every_bundled_asset_exist() {
    assert!(PathBuf::from(asset("material/material-1.1.0/material.slint")).exists());
    for font in [
        "fonts/Outfit.ttf",
        "fonts/WorkSans.ttf",
        "fonts/JetBrainsMono.ttf",
        "fonts/OFL-Outfit.txt",
        "fonts/OFL-WorkSans.txt",
        "fonts/OFL-JetBrainsMono.txt",
        "brand/Recurso 14.svg",
        "manifest.json",
    ] {
        assert!(PathBuf::from(asset(font)).exists(), "missing {font}");
    }
}

#[test]
fn the_vendored_material_copy_matches_the_spike_byte_for_byte() {
    // The spike is the accepted reference; a drifted copy would silently
    // change the look and feel of the production shell.
    let source_root = format!("{SPIKE}/material-1.1.0");
    let production_root = asset("material/material-1.1.0");

    let mut compared = 0;
    for entry in walk(&source_root) {
        let relative = entry.strip_prefix(&source_root).unwrap();
        let production = PathBuf::from(&production_root).join(relative);
        assert_eq!(
            std::fs::read(&entry).unwrap(),
            std::fs::read(&production).unwrap_or_default(),
            "drift in {relative:?}"
        );
        compared += 1;
    }
    assert!(
        compared > 50,
        "expected the full library, compared {compared}"
    );
}

#[test]
fn the_slint_toolchain_files_are_present() {
    for file in [
        "build.rs",
        "slint-project.json",
        "src/main.rs",
        "ui/main.slint",
    ] {
        assert!(
            PathBuf::from(format!("{}/{}", env!("CARGO_MANIFEST_DIR"), file)).exists(),
            "missing {file}"
        );
    }
    let manifest =
        std::fs::read_to_string(format!("{}/Cargo.toml", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for dependency in ["slint", "slint-build", "rfd"] {
        assert!(manifest.contains(dependency), "missing {dependency}");
    }
}

#[test]
fn the_three_approved_font_families_are_the_bundled_ones() {
    let families = ["Outfit", "WorkSans", "JetBrainsMono"];
    for family in families {
        assert!(
            PathBuf::from(asset(&format!("fonts/{family}.ttf"))).exists(),
            "missing {family}.ttf"
        );
    }
    // The spike's brand file declares the families the UI asks for; production
    // must ship the same set.
    let spike_brand = std::fs::read_to_string(format!("{SPIKE}/ui/brand.slint")).unwrap();
    for family in ["Outfit", "Work Sans", "JetBrains Mono"] {
        assert!(spike_brand.contains(family), "spike lost {family}");
    }
}

fn ui_file(name: &str) -> String {
    std::fs::read_to_string(format!("{}/ui/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// The merge `on_apply` callback body, bounded by stable registration code
/// anchors (`on_apply(move ||` through the next callback registration)
/// instead of a comment marker, so rewording comments cannot break tests.
///
/// Adjacency contract: the slice ends at the `on_cancel(move ||`
/// registration that must immediately follow the apply registration.
/// Registering any other callback between `on_apply` and `on_cancel` (or
/// dropping `move` from either closure) is a contract change: it would fold
/// that registration into the apply slice, so this helper fails loudly
/// instead of silently absorbing it.
fn merge_apply_callback(source: &str) -> &str {
    let start = source
        .find("MergeState>().on_apply(move ||")
        .expect("merge_apply_callback contract: the merge apply must be registered as `MergeState>().on_apply(move ||`");
    let after = &source[start..];
    let end = start
        + after
            .find("MergeState>().on_cancel(move ||")
            .expect("merge_apply_callback contract: the apply slice must end at the next callback registration (`on_cancel(move ||`) — inserting a callback between apply and cancel breaks the anchor");
    let slice = &source[start..end];
    // The anchor is the apply registration itself; any other registration
    // found past it would have been folded into the slice, so a consumer
    // assertion could be satisfied by text outside the apply callback.
    let body = &slice["MergeState>().on_apply(move ||".len()..];
    assert!(
        !body.contains("MergeState>().on_"),
        "merge_apply_callback contract: the apply slice must end at the next callback registration (`on_cancel`) — another registration was folded between apply and cancel"
    );
    slice
}

/// The `ui()` body, bounded by the `pub fn run()` that follows it.
///
/// Adjacency contract: `pub fn run()` must be the next top-level `pub fn`
/// after `ui()`; inserting another function between them would extend the
/// slice, so the panic message names this contract explicitly.
fn ui_body(source: &str) -> &str {
    let start = source
        .find("pub fn ui()")
        .expect("ui_body contract: `pub fn ui()` must build the view in lib.rs");
    let after = &source[start..];
    let end = after.find("\npub fn run()").expect(
        "ui_body contract: the ui() slice ends at the next top-level function `pub fn run()` — inserting another function between ui() and run() breaks the anchor",
    );
    let body = &after[..end];
    assert!(
        !body["pub fn ui()".len()..].contains("\npub fn "),
        "ui_body contract: the slice between ui() and run() must hold no other top-level `pub fn` — insert nothing between ui() and run()"
    );
    body
}

/// The body of a function starting at `signature`, located structurally by
/// brace matching so comment rewording cannot shift it. Braces inside
/// string literals, char literals and `//` / `/* */` comments are skipped,
/// so an unbalanced brace in a literal cannot truncate the slice.
fn function_body<'a>(source: &'a str, signature: &str) -> &'a str {
    let start = source
        .find(signature)
        .unwrap_or_else(|| panic!("{signature} must exist"));
    let open = source[start..]
        .find('{')
        .map(|offset| start + offset)
        .unwrap_or_else(|| panic!("{signature} must open a body"));
    let bytes = source.as_bytes();
    let mut depth = 0_usize;
    let mut i = open;
    while i < bytes.len() {
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                i += 2;
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i += 2;
                let mut nest = 1_usize;
                while i < bytes.len() && nest > 0 {
                    if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
                        nest += 1;
                        i += 2;
                    } else if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
                        nest -= 1;
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
            }
            b'"' => {
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' {
                        i += 2;
                    } else if bytes[i] == b'"' {
                        i += 1;
                        break;
                    } else {
                        i += 1;
                    }
                }
            }
            b'\'' => {
                // Only a char literal skips its content; a lifetime tick
                // (`'a`) is ordinary code.
                let mut j = i + 1;
                if bytes.get(j) == Some(&b'\\') {
                    j += 1;
                    let limit = (j + 16).min(bytes.len());
                    while j < limit && bytes[j] != b'\'' {
                        j += 1;
                    }
                    if bytes.get(j) == Some(&b'\'') {
                        i = j + 1;
                        continue;
                    }
                } else if let Some(ch) = source[j..].chars().next() {
                    let close = j + ch.len_utf8();
                    if bytes.get(close) == Some(&b'\'') {
                        i = close + 1;
                        continue;
                    }
                }
                i += 1;
            }
            b'{' => {
                depth += 1;
                i += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return &source[open..=i];
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    panic!("{signature} body must close");
}

#[test]
fn the_brand_tokens_match_the_approved_palette() {
    // Redesigned on request (odd/tasks/ui-redesign.md, S2): near-black base
    // with the brand purples reserved for details, plus status tokens.
    let source = ui_file("brand.slint");
    for token in [
        "#fffaca", "#eb99ff", "#b342e8", "#121016", "#1a1722", "#242030", "#2e2a38", "#ff7b82",
        "#ffc857", "#7ee2a8",
    ] {
        assert!(source.contains(token), "missing {token}");
    }
    for family in ["Outfit", "Work Sans", "JetBrains Mono"] {
        assert!(source.contains(family), "missing {family}");
    }
    assert!(source.contains("export global Motion"));
}

#[test]
fn the_about_panel_carries_every_licence_obligation() {
    let source = ui_file("about.slint");
    for obligation in [
        "AboutSlint",
        "Slint",
        "GPLv3",
        "MIT",
        "Open Font License",
        "Makrozai",
    ] {
        assert!(source.contains(obligation), "missing {obligation}");
    }
}

#[test]
fn the_window_declares_title_navigation_and_dark_palette() {
    let source = ui_file("main.slint");
    assert!(source.contains("title: \"Catalog Studio\""));
    assert!(source.contains("export global Navigation"));
    assert!(source.contains("Palette.color_scheme = ColorScheme.dark"));
    assert!(source.contains("MaterialPalette.schemes.dark.primary"));
    // The AboutSlint widget itself lives in about.slint, not in the shell.
    assert!(!source.contains("AboutSlint"));
    assert!(source.contains("AboutPanel"));
}

#[test]
fn the_generate_view_declares_its_state_and_callbacks() {
    let source = ui_file("generate.slint");
    for item in [
        "export global GenerateState",
        "select-workbook",
        "start-inspection",
        "cancel",
        "confirm-generate",
        "Seleccionar XLSX",
        "summary_tabs",
        "summary_errors",
        "summary_warnings",
        "progress_stage",
    ] {
        assert!(source.contains(item), "missing {item}");
    }
    // The spike faked this summary; production must read it from the report.
    assert!(!source.contains("productos ·"));
}

#[test]
fn the_main_window_hosts_the_generate_view() {
    let source = ui_file("main.slint");
    assert!(source.contains("if Navigation.current_view == \"Generate\" : GenerateFlow {}"));
    assert!(source.contains("import { GenerateFlow }"));
}

#[test]
fn the_generate_state_exposes_the_fields_the_run_summary_needs() {
    // The Generate summary renders these straight from the state; the
    // Result screen that once shared the name is gone (T8).
    let source = ui_file("generate.slint");
    for field in [
        "include_artifacts",
        "master_bytes",
        "sales_bytes",
        "artifact_count",
        "finding_error_count",
        "finding_warning_count",
        "finding_info_count",
    ] {
        assert!(source.contains(field), "missing {field}");
    }
}

#[test]
fn the_generator_is_invoked_from_exactly_one_callback() {
    // Guard for the cancel path: Cancel must only transition state, so the
    // use case may appear once in the whole wiring — the confirm callback.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let calls = source.matches("GenerateCleanCatalog::run").count();
    assert_eq!(
        calls, 1,
        "expected the use case exactly once, found {calls}"
    );
}

#[test]
fn the_run_modal_renders_the_migrated_result_details() {
    // T8 / S5+S6: the Result view's details — notes, finding codes and
    // the severity counts — moved onto the shared run modal, which paints
    // them next to the folder it wrote.
    let source = ui_file("run_result.slint");
    for item in [
        "in-out property <[string]> notes: [];",
        "in-out property <[string]> finding_codes: [];",
        "in-out property <int> error_count: 0;",
        "in-out property <int> warning_count: 0;",
        "in-out property <int> info_count: 0;",
        "Notas de la corrida",
        "Códigos de hallazgo",
        "errores ·",
    ] {
        assert!(source.contains(item), "missing {item}");
    }
    // The stock-policy note is produced by the use case, never by the UI.
    let use_case = std::fs::read_to_string(format!(
        "{}/crates/application/src/generate_clean.rs",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert!(use_case.contains("inventory-allocation=absent-when-sheet-empty"));

    // Rust fills every detail through the modal's single push, and the
    // Result view's two populators died with it.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let start = source
        .find("fn push_run_result(")
        .expect("the modal must have its push");
    let end = source[start..]
        .find("\n}")
        .map(|offset| start + offset)
        .unwrap_or(source.len());
    let push = &source[start..end];
    for setter in [
        "set_notes(",
        "set_finding_codes(",
        "set_error_count(",
        "set_warning_count(",
        "set_info_count(",
    ] {
        assert!(
            push.contains(setter),
            "push_run_result never fills {setter}"
        );
    }
    assert!(
        !source.contains("fn push_result("),
        "the Result view's populator must be gone"
    );
    assert!(
        !source.contains("fn push_merge_result("),
        "the merge Result populator must be gone"
    );
}

/// Every `format!`/`format_args!` call in `source`, extracted with paren
/// balancing that skips string literals (so a `(` inside a string does not
/// close the expression early).
fn format_expressions(source: &str) -> Vec<String> {
    let mut expressions = Vec::new();
    for needle in ["format!(", "format_args!("] {
        let mut search = 0;
        while let Some(found) = source[search..].find(needle) {
            let start = search + found;
            let open = start + needle.len() - 1;
            let mut depth = 0usize;
            let mut in_string = false;
            let mut escaped = false;
            let mut end = None;
            for (offset, ch) in source[open..].char_indices() {
                if in_string {
                    if escaped {
                        escaped = false;
                    } else if ch == '\\' {
                        escaped = true;
                    } else if ch == '"' {
                        in_string = false;
                    }
                    continue;
                }
                match ch {
                    '"' => in_string = true,
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(open + offset);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let Some(end) = end else {
                panic!("unterminated {needle} expression in src/lib.rs");
            };
            expressions.push(source[start..=end].to_string());
            search = end + 1;
        }
    }
    expressions
}

#[test]
fn the_run_modal_renders_every_count_exactly_once() {
    // F3: the generate summary repeated the three severity counts the
    // migrated counts line renders right below it. The summary keeps the
    // file count and the counts line keeps the severity signal (it is
    // the only one coloured by severity), so every count renders once.
    let modal = ui_file("run_result.slint");
    for word in ["errores", "advertencias", "avisos"] {
        assert_eq!(
            modal.matches(word).count(),
            1,
            "the modal must render {word} exactly once"
        );
    }

    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(
        !source.contains("{} errores"),
        "the summary must not repeat the counts the modal's counts line renders"
    );
    assert!(
        source.contains(r#""{} archivos", names.len()"#),
        "the summary must keep the file count"
    );
    // FIX SOON item 3: the literal "{} errores" pin evades an inline
    // capture such as format!("{errors} errores"), so no severity word
    // may appear anywhere in the wiring's source — however the string is
    // built, the counts belong to the modal's counts line.
    for word in ["errores", "advertencias", "avisos"] {
        assert!(
            !source.contains(word),
            "a severity count leaked into src/lib.rs ({word}): the modal's counts line owns it"
        );
    }
    // The summary's own format! expression must carry the file count and
    // be the construction the modal receives.
    let expressions = format_expressions(&source);
    let summary_expressions: Vec<&String> = expressions
        .iter()
        .filter(|expression| expression.contains(r#""{} archivos""#))
        .collect();
    assert_eq!(
        summary_expressions.len(),
        1,
        "the summary must be built from exactly one file-count format!, got: {summary_expressions:?}"
    );
    let summary_expression = summary_expressions[0];
    assert!(
        summary_expression.contains("names.len()"),
        "the summary's format! must count the files: {summary_expression}"
    );
    let summary_start = source
        .find(summary_expression.as_str())
        .expect("the summary expression must come from src/lib.rs");
    assert!(
        source[..summary_start]
            .trim_end()
            .ends_with("let summary ="),
        "the file-count format! must be the summary's construction"
    );
}

#[test]
fn the_main_window_hosts_the_merge_view() {
    let source = ui_file("main.slint");
    assert!(source.contains("if Navigation.current_view == \"Merge\" : MergeReviewFlow {}"));
    assert!(source.contains("import { MergeReviewFlow }"));
}

#[test]
fn the_merge_state_exposes_its_inputs_review_and_callbacks() {
    let source = ui_file("merge.slint");
    for needle in [
        "export global MergeState",
        "export struct MergeRow",
        "change_kind: string,",
        "callback select-input(string);",
        "callback start-inspection();",
        "callback decide-global(string);",
        "callback decide-entity(string, string);",
        "callback decide-attribute(string, string, string);",
        "callback set-filter(string);",
        "callback apply();",
        "callback cancel();",
        "callback restart();",
        "in-out property <[MergeRow]> rows: [];",
        "in-out property <int> pending_count: 0;",
        "in-out property <int> approved_count: 0;",
        "in-out property <int> rejected_count: 0;",
        "in-out property <bool> can_apply: false;",
        "in-out property <string> filter: \"all\";",
        "in-out property <string> output_prefix: \"\";",
        "in-out property <bool> output_root_ready: false;",
    ] {
        assert!(source.contains(needle), "missing {needle}");
    }
    // F1: the Result view died with its callback, and nothing in Rust
    // handles `show-result` any more — the declaration must stay gone.
    assert!(
        !source.contains("callback show-result();"),
        "the dead show-result callback must not come back"
    );
    // Follow-up to F4: the root string has no reader in the view (the
    // Resumen shows `output_preview`, the Apply gate reads the bool), so
    // the property must stay gone instead of being pushed for nobody.
    assert!(
        !source.contains("in-out property <string> output_root:"),
        "the unread output_root string must not come back"
    );
}

#[test]
fn the_artifacts_toggle_is_inert_while_a_review_exists() {
    // The toggle changes the input set, so it may only be flipped where no
    // review exists; otherwise the preview's inputs could differ from the
    // apply's and unreviewed price/inventory files would be written.
    let source = ui_file("merge.slint");
    assert!(source.contains("enabled: MergeState.run_state == \"InputsSelected\";"));
}

#[test]
fn the_failed_screen_can_retry_the_apply_without_losing_decisions() {
    // The state machine's (Failed, Apply) row must be reachable from the UI:
    // after a write failure the review survives, and this button re-runs
    // merge_manual with the same decisions instead of rebuilding them.
    let source = ui_file("merge.slint");
    assert!(source.contains("Reintentar aplicación"));
}

#[test]
fn the_preview_is_invoked_from_exactly_one_callback() {
    // The preview reads the inputs once per start-inspection; a second call
    // site would mean two sources of the changeset.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert_eq!(source.matches("merge_preview_with_country(").count(), 1);
}

#[test]
fn the_merger_is_invoked_from_exactly_one_callback() {
    // Exactly one write path: the apply handler.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert_eq!(source.matches("merge_manual(").count(), 1);
}

#[test]
fn the_emitter_is_invoked_from_exactly_one_callback() {
    // The bundle reaches disk through emit_merge_bundle and nowhere else.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert_eq!(source.matches("emit_merge_bundle(").count(), 1);
}

#[test]
fn the_image_cache_input_is_optional_and_wired() {
    // Stage 5 deferred item: an optional local cache path in the generate
    // view, wired to the loader; empty keeps the offline default.
    let view = ui_file("generate.slint");
    for item in ["selected_image_cache", "select-image-cache"] {
        assert!(view.contains(item), "missing {item}");
    }
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for item in ["on_select_image_cache", "read_image_cache"] {
        assert!(source.contains(item), "missing {item}");
    }
}

#[test]
fn the_main_window_hosts_the_deletion_and_catalog_views() {
    // S5: both navigation entries existed without a view behind them; the
    // shell must import each flow and dispatch it from its own tab.
    let source = ui_file("main.slint");
    assert!(source.contains("import { DeletionFlow } from \"deletion.slint\""));
    assert!(source.contains("import { CatalogFlow } from \"catalog.slint\""));
    assert!(
        source.contains("if Navigation.current_view == \"Deletion\" : DeletionFlow {}"),
        "missing the Deletion dispatch"
    );
    assert!(
        source.contains("if Navigation.current_view == \"Catalog\" : CatalogFlow {}"),
        "missing the Catalog dispatch"
    );
    assert!(source.contains("export { DeletionState } from \"deletion.slint\""));
    assert!(source.contains("export { CatalogState, CatalogRow } from \"catalog.slint\""));
}

#[test]
fn the_deletion_view_declares_its_state_inputs_and_callbacks() {
    let source = ui_file("deletion.slint");
    for needle in [
        "export global DeletionState",
        "export component DeletionFlow",
        "in-out property <string> selected_country",
        "in-out property <string> old_export",
        "in-out property <string> current_sales",
        "in-out property <string> error_code",
        "in-out property <int> category_count",
        "in-out property <int> assignment_count",
        "in-out property <string> output_file",
        "callback pick-old-export();",
        "callback pick-current-sales();",
        "callback calculate();",
        "callback cancel();",
    ] {
        assert!(source.contains(needle), "missing {needle}");
    }
    // Preview only: the deletion view never writes a file itself.
    assert!(
        !source.contains("write_bundle"),
        "the deletion view must stay a preview"
    );
}

#[test]
fn the_catalog_view_declares_its_state_rows_and_callbacks() {
    let source = ui_file("catalog.slint");
    for needle in [
        "export global CatalogState",
        "export struct CatalogRow",
        "export component CatalogFlow",
        "in-out property <string> selected_file",
        "in-out property <string> search",
        "in-out property <[CatalogRow]> products",
        "in-out property <string> detail_id",
        "in-out property <string> detail_label",
        "in-out property <[string]> detail_assignments",
        "in-out property <[string]> detail_attributes",
        "in-out property <string> detail_raw_xml",
        "in-out property <bool> show_raw",
        "in-out property <string> error_code",
        "callback pick-master();",
        "callback set-search(string);",
        "callback select-product(string);",
    ] {
        assert!(source.contains(needle), "missing {needle}");
    }
}

#[test]
fn the_run_modal_offers_the_open_folder_and_close_actions() {
    // T8: the modal keeps the folder opener and the close action; the
    // Result view's export action died with the view.
    let source = ui_file("run_result.slint");
    for needle in [
        "callback open-folder();",
        "callback close();",
        "Abrir carpeta de salida",
        "Cerrar",
    ] {
        assert!(source.contains(needle), "missing {needle}");
    }
    assert!(
        !source.contains("export-bundle"),
        "the modal must not offer an export"
    );
}

#[test]
fn the_run_modal_scrolls_its_content_while_status_and_actions_stay() {
    // D3: a large run (many files, finding codes and notes) must scroll
    // inside the card instead of clipping — the lists live in one
    // ScrollView while the status header and the action buttons stay
    // outside it, visible at every content size.
    let source = ui_file("run_result.slint");

    let scroll_start = source
        .find("ScrollView {")
        .expect("the lists must live in a ScrollView");
    let status = source
        .find("Corrida completada")
        .expect("the status must render");
    assert!(
        status < scroll_start,
        "the status must stay outside the scroll region"
    );

    // Brace-match the ScrollView block: it owns the three lists and
    // nothing else, so neither the status nor the buttons can scroll away.
    let open = source[scroll_start..]
        .find('{')
        .map(|offset| scroll_start + offset)
        .expect("the ScrollView must open a block");
    let mut depth = 0_usize;
    let mut close = None;
    for (offset, ch) in source[open..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(open + offset);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close.expect("the ScrollView block must close");
    let block = &source[scroll_start..close];
    for needle in ["for file in", "for code in", "for note in"] {
        assert!(
            block.contains(needle),
            "{needle} must scroll with the content"
        );
    }
    for pinned in ["Corrida completada", "Abrir carpeta de salida", "Cerrar"] {
        assert!(!block.contains(pinned), "{pinned} must not scroll away");
    }
    let buttons = source
        .find("Abrir carpeta de salida")
        .expect("the opener must render");
    assert!(
        buttons > close,
        "the actions must render after the scroll region"
    );
}

#[test]
fn the_deletion_engine_is_invoked_from_exactly_one_callback() {
    // One calculate handler reads both XMLs through the port and calls the
    // S1/S2 engine once; the output name comes from the country's prefix.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert_eq!(
        source.matches("build_deletion(").count(),
        1,
        "expected the deletion engine exactly once"
    );
    for needle in [
        "on_calculate",
        "deletion_file_name(",
        "catalog_countries::effective_rules",
    ] {
        assert!(source.contains(needle), "missing {needle}");
    }
}

#[test]
fn the_deletion_pickers_filter_xml_and_their_cancel_is_a_no_op() {
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for needle in [
        "on_pick_old_export",
        "on_pick_current_sales",
        "deletion.on_cancel",
        "add_filter(\"XML\", &[\"xml\"])",
    ] {
        assert!(source.contains(needle), "missing {needle}");
    }
}

#[test]
fn the_catalog_parsing_and_selection_are_wired() {
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for needle in [
        "on_pick_master",
        "on_set_search",
        "on_select_product",
        "XmlFileReader",
        "to_xml_string",
    ] {
        assert!(source.contains(needle), "missing {needle}");
    }
}

#[test]
fn the_open_folder_is_wired_through_the_run_result_state() {
    // T8: the modal reveals the folder it wrote with the OS file manager
    // through RunResultState, and the opener shells out per OS with no
    // new dependency. The Result view's export wiring died with it.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(
        source.contains("ui.global::<RunResultState>().on_open_folder"),
        "the modal's opener must be registered on RunResultState"
    );
    for needle in [
        "Command::new",
        "explorer",
        "xdg-open",
        "target_os = \"macos\"",
    ] {
        assert!(source.contains(needle), "missing {needle}");
    }
}

#[test]
fn the_exported_manifest_is_the_serde_json_contract() {
    // The export writes manifest.json from the very ArtifactManifest the
    // merge emitter serializes. serde_json is a dev-dependency of this
    // package only, so the production writer is hand-rolled in lib.rs —
    // and must therefore produce exactly the value serde would.
    let manifest = catalog_studio::ArtifactManifest {
        run_id: "merge-2026-12-03-1".into(),
        country: catalog_studio::Country::Hn,
        flow: "merge".into(),
        inputs: vec![
            r"C:\data\HN-cargaX-master.xml".to_string(),
            "HN-cargaX-sales.xml".to_string(),
        ],
        outputs: vec!["HN-cargaX-master.xml".to_string()],
        artifacts: vec![],
        reports: vec![],
        notes: vec!["quoted \"note\"\nsecond line".to_string()],
        created_at: "2026-12-03T00:00:00Z".to_string(),
    };

    let written = catalog_studio::manifest_json(&manifest);
    let parsed: serde_json::Value =
        serde_json::from_str(&written).expect("the exported manifest must be valid JSON");
    let expected = serde_json::to_value(&manifest).expect("the manifest serializes");
    assert_eq!(
        parsed, expected,
        "the hand-rolled writer drifted from serde"
    );
    assert!(written.ends_with('\n'), "manifests end with a newline");
}

// ---- ui-redesign regression probes (odd/tasks/ui-redesign.md) ----

#[test]
fn the_shell_is_a_fixed_rail_with_five_icon_nav_items_and_no_templates_tab() {
    // S1 (ui-redesign) + S3 (desktop-ui-config) + S5 (output-path): the
    // four view items plus the Configuraciones entry — the Result entry
    // left with its view in T8.
    let source = ui_file("main.slint");
    assert_eq!(
        source.matches("NavItem {").count(),
        5,
        "expected exactly 5 rail nav items"
    );
    for icon in ["generate", "merge", "catalog", "deletion", "settings"] {
        assert!(
            source.contains(&format!("icons/{icon}.svg")),
            "missing icon {icon}"
        );
    }
    assert!(
        !source.contains("Templates"),
        "Templates tab must stay removed"
    );
    assert!(
        source.contains("width: 1160px"),
        "window width must be 1160px"
    );
    assert!(
        source.contains("height: 720px"),
        "window height must be 720px"
    );
    assert!(source.contains("width: 208px"), "rail width must be ~208px");
    assert!(
        source.contains("if root.show_about"),
        "About must be an overlay dialog"
    );
}

#[test]
fn the_settings_view_exposes_the_country_configuration_form() {
    // S3 of odd/tasks/desktop-ui-config.md
    let source = ui_file("settings.slint");
    for needle in [
        "export global SettingsState",
        "callback select-country(string);",
        "callback reload();",
        "callback save();",
        "image_external_url",
        "inventory_allocation",
        "phone_pricing",
        "output_prefix",
    ] {
        assert!(source.contains(needle), "missing {needle}");
    }
    let main = ui_file("main.slint");
    assert!(
        main.contains("if Navigation.current_view == \"Configuraciones\" : SettingsFlow {}"),
        "missing the Configuraciones dispatch"
    );
    assert!(
        main.contains("export { SettingsState } from \"settings.slint\""),
        "SettingsState must be exported for Rust"
    );
}

#[test]
fn the_brand_palette_is_the_redesigned_dark_neutral_one() {
    // S2
    let source = ui_file("brand.slint");
    for token in [
        "#121016", "#1a1722", "#242030", "#2e2a38", "#ff7b82", "#ffc857", "#7ee2a8",
    ] {
        assert!(source.contains(token), "missing {token}");
    }
    assert!(
        !source.contains("background: #250d3a"),
        "old purple background token is back"
    );
    assert!(
        !source.contains("surface: #5e1d89"),
        "old saturated surface token is back"
    );
    let main_src = ui_file("main.slint");
    assert!(
        main_src.contains("outline = BrandColors.border"),
        "MaterialPalette outline must be neutral"
    );
}

#[test]
fn every_merge_run_state_renders_inside_a_section_card() {
    // S3 (RED until Inspecting/Applying are carded)
    let source = ui_file("merge.slint");
    for state in ["Inspecting", "Applying", "Completed", "Failed"] {
        assert!(
            source.contains(&format!("run_state == \"{state}\" : SectionCard")),
            "{state} state must render in a SectionCard"
        );
    }
    assert!(
        source.contains("component PathRow inherits"),
        "PathRow component missing"
    );
    assert!(
        source.contains("width: 22%"),
        "PathRow label column must be relative (22% of the row), not a pinned 180px"
    );
    assert!(
        source.matches("PathRow {").count() >= 10,
        "expected 10 picker rows"
    );
    assert!(
        source.contains("row.kind == \"entity\""),
        "entity group strip missing"
    );
}

#[test]
fn the_controls_use_segmented_pickers_switches_and_status_tokens() {
    // S4
    for view in ["generate.slint", "deletion.slint"] {
        let source = ui_file(view);
        assert!(
            source.contains("SegmentItem {"),
            "{view} must use segmented country picker"
        );
        assert!(
            !source.contains("height: 3px"),
            "{view} must not draw the 3px indicator bar"
        );
    }
    let generate_src = ui_file("generate.slint");
    assert!(
        generate_src.contains("checked <=> GenerateState.include_artifacts"),
        "generate toggle not wired"
    );
    let merge = ui_file("merge.slint");
    assert!(
        merge.contains("checked <=> MergeState.include_artifacts"),
        "merge toggle not wired"
    );
    for view in [
        "generate.slint",
        "merge.slint",
        "catalog.slint",
        "deletion.slint",
        "run_result.slint",
    ] {
        assert!(
            ui_file(view).contains("BrandColors.error"),
            "{view} must use the error token"
        );
    }
    let flat: String = ui_file("main.slint")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        !flat.contains("Navigation.current_view == \"Generate\" ? BrandColors.action"),
        "subtitle must not change color per view"
    );
}

#[test]
fn the_readme_describes_the_views_without_templates() {
    // S5
    let readme =
        std::fs::read_to_string(format!("{}/../README.md", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(
        !readme.contains("Templates"),
        "README must not list the removed Templates view"
    );
    assert!(
        readme.contains("rail lateral"),
        "README must mention the rail navigation"
    );
}

// ---- desktop-ui-config regression probes (odd/tasks/desktop-ui-config.md) ----

#[test]
fn the_generate_view_does_not_offer_the_discarded_gt_country() {
    // S2: GT is blocked end-to-end (UNSUPPORTED_COUNTRY / COUNTRY_BLOCKED) and
    // was discarded by decision (fixtures/gt/STATUS.md); the picker must not
    // offer it while the domain gates stay untouched.
    let source = ui_file("generate.slint");
    assert!(
        !source.contains("label: \"GT\""),
        "GT must not be offered in the generate picker"
    );
    assert!(source.contains("label: \"NI\""), "NI must stay offered");
    assert!(source.contains("label: \"HN\""), "HN must stay offered");
}

#[test]
fn the_generate_view_offers_the_image_location_override() {
    // S4 of odd/tasks/desktop-ui-config.md: per-run Internal/External with
    // the country default preselected by Rust.
    let source = ui_file("generate.slint");
    for needle in [
        "image_mode",
        "image_external_available",
        "country-changed(string);",
        "label: \"Internal\"",
        "label: \"External\"",
    ] {
        assert!(source.contains(needle), "missing {needle}");
    }
    let lib =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(
        lib.contains("set_image_override"),
        "the run must apply the image override"
    );
    assert!(
        lib.contains("push_image_defaults"),
        "the country default must reach the view"
    );
}

// ---- output-path regression probes (odd/tasks/output-path.md) ----

#[test]
fn the_settings_view_offers_the_output_root_picker() {
    // T2 / S1: the global output root is chosen from Configuraciones and
    // persisted the moment it is picked — never through the per-country
    // "Guardar" button, because Generate/Merge read it directly.
    let source = ui_file("settings.slint");
    for needle in [
        "output_root",
        "pick-output-root",
        "clear-output-root",
        "Carpeta de salida",
        "Elegir carpeta",
        "Quitar",
        "Sin carpeta configurada",
    ] {
        assert!(source.contains(needle), "missing {needle}");
    }

    let lib =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for needle in ["on_pick_output_root", "on_clear_output_root"] {
        assert!(lib.contains(needle), "missing {needle}");
    }
    // The folder dialog is opened by the pick callback itself.
    let pick = lib
        .find("on_pick_output_root")
        .expect("on_pick_output_root must be registered");
    let clear = lib
        .find("on_clear_output_root")
        .expect("on_clear_output_root must be registered");
    assert!(
        lib[pick..clear].contains("rfd::FileDialog::new().pick_folder()"),
        "the pick callback must open the folder dialog"
    );
    // Both callbacks persist immediately through the config module.
    assert_eq!(
        lib.matches("catalog_countries::config::set_output_root(")
            .count(),
        2,
        "pick and clear must each persist the output root immediately"
    );
}

#[test]
fn the_generate_flow_closes_its_state_machine() {
    // D7: the generate callback owns the only firing site of the closing
    // events (pre-flight ruling); Task 6 re-enters these same arms.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert_eq!(
        source
            .matches("InspectionEvent::GenerationSucceeded")
            .count(),
        1,
        "expected GenerationSucceeded exactly once"
    );
    assert_eq!(
        source.matches("InspectionEvent::GenerationFailed").count(),
        1,
        "expected GenerationFailed exactly once"
    );
}

#[test]
fn the_generate_flow_reports_a_missing_output_root() {
    // S3 (T5): without a configured root the Generate flow refuses with
    // the OUTPUT_ROOT_MISSING signal in lib.rs and renders the fixed copy
    // in the Failed block of generate.slint, conditional on that code.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(
        source.contains("OUTPUT_ROOT_MISSING"),
        "missing OUTPUT_ROOT_MISSING"
    );
    let generate = ui_file("generate.slint");
    assert!(
        generate.contains("Configura la carpeta de salida en Configuraciones"),
        "missing the fixed copy"
    );
    assert!(
        generate.contains("GenerateState.error_code == \"OUTPUT_ROOT_MISSING\""),
        "the copy must be conditional on the error code"
    );

    // The refusal must keep the run retryable: no `set_run_state` in the
    // RootMissing arm, and the copy renders in the ValidationReady block
    // next to the confirm button — never in the Failed block, which has
    // no way back to a retry.
    let refusal = source
        .find("if let Err(OutputError::RootMissing)")
        .expect("the refusal must call plan_today");
    let engine = source[refusal..]
        .find("let (path, run_id)")
        .map(|offset| refusal + offset)
        .expect("the refusal must precede the run");
    assert!(
        !source[refusal..engine].contains("set_run_state"),
        "the refusal must leave run_state at ValidationReady"
    );
    let validation_ready = generate
        .find("if GenerateState.run_state == \"ValidationReady\"")
        .expect("ValidationReady block");
    let failed = generate
        .find("if GenerateState.run_state == \"Failed\"")
        .expect("Failed block");
    assert!(
        generate[validation_ready..failed]
            .contains("Configura la carpeta de salida en Configuraciones"),
        "the copy must render in ValidationReady, next to the confirm button"
    );
    assert!(
        !generate[failed..].contains("Configura la carpeta de salida en Configuraciones"),
        "the Failed block must not strand the copy"
    );
}

#[test]
fn the_run_and_conflict_dialogs_are_centered_overlays() {
    // T6 / S4+S6: two overlays on the About pattern — the same-day
    // conflict dialog (replace / keep-new / cancel) and the compact run
    // result modal (status, path, files, summary, error).
    let run_result = ui_file("run_result.slint");
    for needle in [
        "export global RunResultState",
        "export component RunResultDialog",
        "in-out property <bool> ok",
        "in-out property <string> path",
        "in-out property <[string]> files",
        "in-out property <string> summary",
        "in-out property <string> error",
        "callback open-folder();",
        "callback close();",
        "Abrir carpeta de salida",
    ] {
        assert!(
            run_result.contains(needle),
            "run_result.slint missing {needle}"
        );
    }

    let conflict = ui_file("conflict.slint");
    for needle in [
        "export global ConflictState",
        "export component ConflictDialog",
        "in-out property <bool> pending",
        "in-out property <string> path",
        "callback replace();",
        "callback keep-new();",
        "callback cancel();",
        "ConflictState.replace()",
        "ConflictState.keep-new()",
        "ConflictState.cancel()",
    ] {
        assert!(conflict.contains(needle), "conflict.slint missing {needle}");
    }

    let main = ui_file("main.slint");
    for needle in [
        "import { ConflictDialog, ConflictState } from \"conflict.slint\"",
        "import { RunResultDialog, RunResultState } from \"run_result.slint\"",
        "export { ConflictState } from \"conflict.slint\"",
        "export { RunResultState } from \"run_result.slint\"",
    ] {
        assert!(main.contains(needle), "main.slint missing {needle}");
    }

    // Each overlay is a gated rectangle with the dimmed About backdrop, a
    // fixed-width centered card (no free width) and the dialog inside.
    let conflict_start = main
        .find("if ConflictState.pending")
        .expect("the conflict dialog must be gated on pending");
    let result_start = main
        .find("if RunResultState.visible")
        .expect("the run modal must be gated on visible");
    assert!(
        conflict_start < result_start,
        "the conflict overlay must render before the result modal"
    );
    let conflict_overlay = &main[conflict_start..result_start];
    for needle in ["#00000099", "width: 520px", "ConflictDialog {}"] {
        assert!(
            conflict_overlay.contains(needle),
            "conflict overlay missing {needle}"
        );
    }
    let result_overlay = &main[result_start..];
    for needle in ["#00000099", "width: 520px", "RunResultDialog {}"] {
        assert!(
            result_overlay.contains(needle),
            "result overlay missing {needle}"
        );
    }
}

#[test]
fn the_generate_flow_asks_before_overwriting() {
    // T6 / S4: the confirm callback consults `exists_today` before the
    // engine and parks the run in ConflictState; the dialog's answers
    // record a strategy and re-enter this same callback, and the run is
    // written through `write_run` into the result modal.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();

    let start = source
        .find("on_confirm_generate(move")
        .expect("the confirm callback must exist");
    let end = source[start..]
        .find("on_country_changed")
        .map(|offset| start + offset)
        .unwrap_or(source.len());
    let confirm = &source[start..end];

    let exists = confirm
        .find("exists_today(")
        .expect("confirm must consult exists_today");
    let engine = confirm
        .find("GenerateCleanCatalog::run")
        .expect("confirm must reach the engine");
    assert!(
        exists < engine,
        "the conflict check must come before the engine runs"
    );
    let asked = &confirm[exists..engine];
    assert!(
        asked.contains("set_pending(true)"),
        "a same-day folder must park the run in ConflictState"
    );
    assert!(
        asked.contains("return;"),
        "the parked run must not continue to the engine"
    );

    // The dialog's answers resume through the very same callback, and the
    // run is written and surfaced in the centered modal.
    for needle in [
        "invoke_confirm_generate()",
        "Some(OutputStrategy::Replace)",
        "Some(OutputStrategy::New)",
        "write_run(",
        "RunResultState",
        "on_open_folder",
        "on_close",
    ] {
        assert!(source.contains(needle), "missing {needle}");
    }

    // The three conflict answers ignore calls while an operation is in
    // flight (the spec's double-click risk). G4 moved them into their own
    // registration function, so the slice now starts there.
    let register_start = source
        .find("fn register_conflict_callbacks")
        .expect("register_conflict_callbacks must exist");
    let register_end = source
        .find("fn register_run_result_callbacks")
        .expect("register_run_result_callbacks must exist");
    let register = &source[register_start..register_end];
    for needle in ["on_replace", "on_keep_new", "on_cancel"] {
        assert!(
            register.contains(needle),
            "missing conflict answer {needle}"
        );
    }
    assert_eq!(
        register.matches("get_busy()").count(),
        3,
        "the three conflict answers must guard on busy"
    );
}

// ---- T7: merge writes into the configured route (S1/S2/S3/S4/S6) ----

#[test]
fn the_merge_view_drops_the_output_picker() {
    // T7: the merge run writes into the configured route, so the view no
    // longer owns a "Salida" folder picker and Rust no longer pushes one.
    let view = ui_file("merge.slint");
    assert!(
        !view.contains("output_dir"),
        "merge.slint must not declare output_dir"
    );
    assert!(
        !view.contains("input_id: \"output-dir\""),
        "the output folder picker must be gone"
    );
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(
        !source.contains("set_output_dir"),
        "lib.rs must not push output_dir"
    );
}

#[test]
fn the_merge_apply_gate_reads_the_configured_route() {
    // S3: the Apply gate adds the route that Configuraciones pushes, the
    // Resumen line shows the dated destination preview (F4) instead of
    // the removed picker, the S3 copy says where to configure it, and the
    // Completed card no longer offers "Ver resultado" — the centered
    // modal replaces it.
    let view = ui_file("merge.slint");
    let flat: String = view.split_whitespace().collect::<Vec<_>>().join(" ");
    for needle in [
        "in-out property <bool> output_root_ready: false;",
        "enabled: MergeState.can_apply && MergeState.output_root_ready;",
        r"Salida: \{MergeState.output_prefix}-master.xml · \{MergeState.output_prefix}-sales.xml",
        r"→ \{MergeState.output_preview}\\…",
        "Configura la carpeta de salida en Configuraciones",
    ] {
        assert!(flat.contains(needle), "missing {needle}");
    }
    assert!(
        !view.contains("fecha"),
        "the merge view must not expose or render a date input"
    );
    assert!(
        !view.contains("Ver resultado"),
        "the Completed card must not offer Ver resultado"
    );
}

#[test]
fn the_merge_resumen_previews_the_dated_destination_folder() {
    // F4: the country is only known after the engine runs, so the
    // Resumen must not imply the configured root is the destination.
    // Rust pushes today's date folder under the root — built from the
    // same helper `plan_today` plans with — and the line renders it with
    // a trailing `\…` (`<root>\<YYYY-MM-DD>\…`). The three push sites
    // (startup, pick, clear) ride in `push_output_root`, pinned by
    // `the_configured_route_is_pushed_into_the_merge_view`.
    let view = ui_file("merge.slint");
    assert!(
        view.contains("in-out property <string> output_preview: \"\";"),
        "MergeState must expose the destination preview"
    );
    assert!(
        view.contains(
            r"Resumen: \{MergeState.output_prefix}-master.xml · \{MergeState.output_prefix}-sales.xml → \{MergeState.output_preview}\\…"
        ),
        "the Resumen must render the clean-style names with the dated preview"
    );
    assert!(
        !view.contains(r"→ \{MergeState.output_root}"),
        "the Resumen must not imply the configured root is the destination"
    );

    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert_eq!(
        source.matches("set_output_preview(").count(),
        1,
        "exactly one push helper must fill the preview"
    );
    assert_eq!(
        source.matches("push_output_root(&ui)").count(),
        3,
        "the view load, the pick and the clear must each push the preview"
    );
    let start = source
        .find("fn push_output_root(")
        .expect("push_output_root must exist");
    let body = &source[start..];
    let body = &body[..body.find("\n}").expect("push_output_root must end")];
    assert!(
        body.contains("output_root_today()"),
        "the preview must come from the same helper plan_today uses"
    );
    assert!(
        body.contains("\"{}\\\\{}\""),
        "the preview must join the root and today's date with a backslash"
    );
}

#[test]
fn the_merge_output_names_come_from_the_country_rules_prefix() {
    // S1/S2/S3: no manual date input, and the preview lines render the same
    // clean-generation names (`<prefix>-master.xml` / `-sales.xml`) from a
    // Rust-pushed prefix, never a hardcoded NI string or a typed date.
    let view = ui_file("merge.slint");
    assert!(
        !view.contains("fecha"),
        "the merge view must not keep any fecha property or interpolation"
    );
    assert!(
        !view.contains("text: \"Fecha\""),
        "the Fecha field label must be gone"
    );
    assert!(
        view.contains("in-out property <string> output_prefix: \"\";"),
        "MergeState must expose the pushed output prefix"
    );
    assert!(
        view.contains(r"Salida: \{MergeState.output_prefix}-master.xml"),
        "the Salida line must render the pushed prefix"
    );

    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(
        !source.contains("get_fecha"),
        "on_apply must not read a removed fecha input"
    );
    assert!(
        source.contains("set_output_prefix("),
        "Rust must push the clean-style output prefix into the view"
    );
    assert!(
        source.contains("merge_output_prefix(country)"),
        "the pushed prefix must come from the preview country through the shared rules helper"
    );

    let apply = merge_apply_callback(&source);
    assert!(
        !apply.contains("MISSING_INPUT"),
        "on_apply must not refuse a missing date input any more"
    );
    assert!(
        apply.contains("merge-{today}-"),
        "the run id must keep the merge-<YYYY-MM-DD>-<counter> shape from today"
    );
    // R2-date-source-assertion-dropped: the run id's date must come from
    // the same local clock `plan_today` plans the folder with, so the id
    // and the destination folder date can never disagree.
    assert!(
        apply.contains("chrono::Local::now()"),
        "the run id date must be read from the local clock (chrono::Local::now), the same clock plan_today uses"
    );
    assert!(
        apply.contains(".format(\"%Y-%m-%d\")"),
        "the run id must format the local date as YYYY-MM-DD, like plan_today's folder"
    );
}

#[test]
fn the_initial_merge_prefix_is_an_honest_ni_placeholder() {
    // R2-hardcoded-ni-default: the pre-inspection default is NI (matching
    // the view's default country toggle), so the helper must not present
    // itself as a neutral default.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(
        !source.contains("default_merge_output_prefix"),
        "the helper name must not imply a neutral default"
    );
    assert!(
        source.contains("fn initial_merge_output_prefix("),
        "the helper must be named as the initial pre-inspection placeholder"
    );
    // R2-ni-placeholder-unpinned: the value itself is pinned behaviorally
    // by the `the_initial_merge_prefix_pins_the_ni_placeholder_value` unit
    // test in lib.rs (`initial_merge_output_prefix()` == the NI rules
    // prefix == "NI-cargaX"), so the NI contract cannot drift while this
    // test stays green. The view wiring (load and clear) is pinned by
    // `the_output_root_push_never_clobbers_a_derived_prefix`.
}

#[test]
fn the_apply_slice_ends_at_the_cancel_registration() {
    // R3-apply-slice-adjacency: the slice must stop before `on_cancel`, so
    // an assertion about the apply body can never be satisfied by text that
    // lives in the next callback.
    let synthetic = concat!(
        "ui.global::<MergeState>().on_apply(move || {\n",
        "    let _ = 1;\n",
        "});\n",
        "ui.global::<MergeState>().on_cancel(move || {});\n",
    );
    let apply = merge_apply_callback(synthetic);
    assert!(
        !apply.contains("on_cancel"),
        "the apply slice must end before the cancel registration: {apply}"
    );
}

#[test]
#[should_panic(expected = "merge_apply_callback contract")]
fn the_apply_slice_rejects_a_callback_folded_between_apply_and_cancel() {
    // R3-apply-slice-adjacency: another registration between apply and
    // cancel would be silently absorbed into the apply body, so the helper
    // must fail with its contract message instead.
    let synthetic = concat!(
        "ui.global::<MergeState>().on_apply(move || {\n",
        "    let _ = 1;\n",
        "});\n",
        "ui.global::<MergeState>().on_something_else(move || {});\n",
        "ui.global::<MergeState>().on_cancel(move || {});\n",
    );
    let _ = merge_apply_callback(synthetic);
}

#[test]
#[should_panic(expected = "merge_apply_callback contract")]
fn the_apply_slice_names_the_adjacency_contract_when_cancel_is_missing() {
    // R2-callback-order-anchor: a missing terminator must explain the
    // adjacency contract instead of failing with a generic message.
    let synthetic = "ui.global::<MergeState>().on_apply(move || { let _ = 1; });\n";
    let _ = merge_apply_callback(synthetic);
}

#[test]
fn function_body_ignores_braces_inside_literals_and_comments() {
    // R2-brace-matching-ignores-lexicals / R3-brace-matcher-literals: a `}`
    // inside a string, a char literal or a comment must not end the slice
    // early, or the consuming assertions would inspect a truncated body
    // and pass without ever reaching the real end of the function.
    let synthetic = concat!(
        "fn sample() {\n",
        "    let brace = \"}\";\n",
        "    let escaped = \"\\\"}\\\"\";\n",
        "    let close = '}';\n",
        "    let escaped_char = '\\'';\n",
        "    // a } in a line comment\n",
        "    /* a } in a block comment */\n",
        "    set_output_prefix(\"tail-marker\");\n",
        "}\n",
    );
    let body = function_body(synthetic, "fn sample(");
    assert!(
        body.contains("set_output_prefix(\"tail-marker\")"),
        "a brace inside a literal or comment must not truncate the body: {body}"
    );
    assert!(
        body.ends_with('}'),
        "the body must run through its real closing brace: {body}"
    );
}

#[test]
fn function_body_still_closes_on_real_nested_braces() {
    // PRESERVE: without any literal noise the helper still returns the
    // whole function body, nested braces included.
    let synthetic = concat!(
        "fn sample() {\n",
        "    if flag {\n",
        "        set_output_prefix(\"tail-marker\");\n",
        "    }\n",
        "}\n",
    );
    let body = function_body(synthetic, "fn sample(");
    assert!(
        body.ends_with('}'),
        "nested braces must still close the body: {body}"
    );
    assert!(body.contains("set_output_prefix(\"tail-marker\")"));
}

#[test]
#[should_panic(expected = "ui_body contract")]
fn ui_body_names_its_ordering_contract() {
    // R2-callback-order-anchor: moving another function between ui() and
    // run() must fail with the contract message, not a generic anchor miss.
    let synthetic = concat!(
        "pub fn ui() -> i32 {\n",
        "    1\n",
        "}\n",
        "pub fn helper() {}\n",
        "pub fn run() {}\n",
    );
    let _ = ui_body(synthetic);
}

#[test]
fn the_output_root_push_never_clobbers_a_derived_prefix() {
    // R2-stale-prefix-reset / R3-prefix-reset: re-picking or clearing the
    // output root only refreshes the route. The prefix derived from the
    // previewed inputs' country (e.g. HN-cargaX) must survive; only the
    // view load seeds the placeholder and clear_merge_review restores it
    // once the review (and its derived country) is gone.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let push = function_body(&source, "fn push_output_root(");
    assert!(
        !push.contains("set_output_prefix("),
        "push_output_root must not reset the country-derived output prefix"
    );

    let clear = function_body(&source, "fn clear_merge_review(");
    assert!(
        clear.contains("set_output_prefix(initial_merge_output_prefix().into())"),
        "a cleared review must return the prefix to the initial placeholder"
    );

    let ui = ui_body(&source);
    assert!(
        ui.contains("set_output_prefix(initial_merge_output_prefix().into())"),
        "the view load must seed the initial placeholder prefix"
    );
}

#[test]
fn the_merge_apply_writes_the_configured_dated_route() {
    // S2/S4: the apply runs the engine first (the country comes from the
    // bundle, never guessed), then checks today's `<fecha>\<país>\merge`
    // folder and parks in ConflictState on a hit; the write goes through
    // the emitter into the plan's country folder under the fixed "merge"
    // run id — Replace clearing the target first, because `commit` refuses
    // an existing one — and the finished run fills the centered modal.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let start = source
        .find("fn register_merge_callbacks")
        .expect("register_merge_callbacks must exist");
    let end = source
        .find("fn register_deletion_callbacks")
        .expect("register_deletion_callbacks must exist");
    let merge: String = source[start..end]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    let engine = merge
        .find("merge_manual(")
        .expect("the apply must run the engine");
    let conflict = merge
        .find("exists_today(")
        .expect("the apply must consult exists_today");
    assert!(
        engine < conflict,
        "the conflict check must come after the engine (the country is in the bundle)"
    );
    for needle in [
        "set_pending(true)",
        "plan_today(country, \"merge\", strategy)",
        "ReplaceStash::take(&plan.dir)",
        "emit_merge_bundle(&bundle, &plan.date_dir.join(&plan.country), \"merge\")",
        "bundle.manifest.country",
        "push_run_result(",
    ] {
        assert!(merge.contains(needle), "missing {needle}");
    }
    assert!(
        !merge.contains("get_output_dir"),
        "the apply must not read the removed picker"
    );
}

#[test]
fn the_discard_warning_states_what_the_sweep_actually_delivers() {
    // The success modal's aviso about a leftover stash must match the
    // sweep's real contract: it is removed by a later take for the same
    // key once it is past the 10-minute grace — not by "the next run of
    // this mode", which the grace would spare if the leftover is fresh.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(
        !source.contains("se eliminará en la próxima corrida"),
        "the aviso promises a sweep the grace period does not deliver"
    );
    assert!(
        source.contains("cuando tenga más de 10 minutos"),
        "the aviso must say when the leftover is actually swept"
    );
}

#[test]
fn the_composition_root_leaves_folder_removal_to_infrastructure() {
    // D2: `src/lib.rs` composes only — every filesystem removal of an
    // output folder lives behind `infrastructure::output_path`'s stash
    // API (`ReplaceStash`), never as a raw `remove_dir_all` here.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(
        !source.contains("remove_dir_all"),
        "lib.rs must not remove directories directly"
    );
}

#[test]
fn the_startup_cleanup_never_blocks_the_first_paint() {
    // E4: the stale-binary cleanup retries a locked file with up to
    // 3 x 200 ms of sleep, so `run()` must arm it through the startup
    // timer — inside the `single_shot` closure, after the window is
    // built — and never run it synchronously before the first paint.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let start = source.find("pub fn run()").expect("run() must exist");
    let body = &source[start..];

    let calls = body.matches("cleanup_stale_update()").count();
    assert_eq!(
        calls, 1,
        "expected the cleanup scheduled exactly once, found {calls}"
    );

    let timer = body
        .find("slint::Timer::single_shot")
        .expect("run() must arm its deferred work through the startup timer");
    let close = body[timer..]
        .find("});")
        .map(|offset| timer + offset)
        .expect("the startup timer closure must close");
    let cleanup = body
        .find("cleanup_stale_update()")
        .expect("run() must still schedule the cleanup");
    assert!(
        timer < cleanup && cleanup < close,
        "cleanup_stale_update() must run inside the startup timer closure, not synchronously"
    );
}

#[test]
fn the_configured_route_is_pushed_into_the_merge_view() {
    // S3: the merge gate and the Resumen read the live config — pushed
    // when the view loads and from both Configuraciones callbacks (pick
    // and clear), so the route chosen there enables the merge apply.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert_eq!(
        source.matches("push_output_root(&ui)").count(),
        3,
        "the view load, the pick and the clear must each push the route"
    );
    assert_eq!(
        source.matches("fn push_output_root(").count(),
        1,
        "exactly one push helper"
    );
}

#[test]
fn the_shared_conflict_answers_route_back_to_the_pending_flow() {
    // T6+T7: one dialog, two flows. The answers record the strategy and
    // resume whichever run parked it — Generate through its confirm,
    // Merge through its apply — and a parked merge must park the dialog
    // itself from its own apply callback.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    // G4: the answers moved into their own registration function, so the
    // slice starts there instead of at register_generate_callbacks.
    let start = source
        .find("fn register_conflict_callbacks")
        .expect("register_conflict_callbacks must exist");
    let end = source
        .find("fn register_run_result_callbacks")
        .expect("register_run_result_callbacks must exist");
    let register = &source[start..end];
    for needle in [
        "invoke_confirm_generate()",
        "invoke_apply()",
        "get_run_state()",
    ] {
        assert!(register.contains(needle), "missing {needle}");
    }

    let merge_start = source
        .find("fn register_merge_callbacks")
        .expect("register_merge_callbacks must exist");
    let merge_end = source
        .find("fn register_deletion_callbacks")
        .expect("register_deletion_callbacks must exist");
    assert!(
        source[merge_start..merge_end].contains("set_pending(true)"),
        "merge must park the run in ConflictState"
    );
}

// ---- T8: the Result view is gone in favour of the run modal (S5) ----

#[test]
fn the_result_view_is_gone() {
    // S5: no view file, no shell wiring, no export callbacks — and the
    // bundle writer no longer has a call site in lib.rs (the runs write
    // through `output_path`); `write_bundle` itself stays exported for
    // the parity tests.
    assert!(
        !PathBuf::from(format!("{}/ui/result.slint", env!("CARGO_MANIFEST_DIR"))).exists(),
        "result.slint must be deleted"
    );

    let main = ui_file("main.slint");
    assert!(
        !main.contains("ResultFlow"),
        "main.slint must not dispatch ResultFlow"
    );
    let without_modal = main.replace("RunResultState", "");
    assert!(
        !without_modal.contains("ResultState"),
        "main.slint must not export ResultState"
    );

    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(
        !source.contains("on_export_bundle"),
        "the export callback must be gone"
    );
    assert!(
        !source.contains("register_result_callbacks"),
        "the Result wiring must be gone"
    );
    assert_eq!(
        source.matches("write_bundle(").count(),
        0,
        "expected no write_bundle call site in lib.rs"
    );
}

// ---- T9: the window maximizes and the layout reflows (S7) ----

#[test]
fn the_window_can_maximize_and_the_merge_table_reflows() {
    // S7. Slint 1.19's `Window` has no `resizable` property: the winit
    // backend derives resizability from the window's layout constraints
    // and disables the maximize button when min == max. A literal
    // `width`/`height` binding on the root pins min == max, so the
    // initial size must be declared with `preferred-width`/
    // `preferred-height` instead — 1160x720 stays the opening size.
    let main = ui_file("main.slint");
    for needle in ["preferred-width: 1160px", "preferred-height: 720px"] {
        assert!(main.contains(needle), "missing {needle}");
    }
    for literal in ["width: 1160px", "height: 720px"] {
        let mut from = 0;
        while let Some(offset) = main[from..].find(literal) {
            let at = from + offset;
            assert!(
                at >= "preferred-".len() && &main[at - "preferred-".len()..at] == "preferred-",
                "the window must not pin its size with a literal {literal}"
            );
            from = at + literal.len();
        }
    }

    // The merge review table distributes its columns with
    // `horizontal-stretch` instead of pixel widths, so the columns grow
    // with the window (the weights keep the original proportions).
    // Header and data rows share ONE width system: identical stretch
    // sums (header spacer = 2 x the row-button stretch) and a zero
    // preferred size on every cell and button, so the halves solve to
    // the same widths at any window size.
    let merge = ui_file("merge.slint");
    for weight in [86, 116, 60, 46, 104, 66] {
        assert!(
            !merge.contains(&format!("width: {weight}px")),
            "the table must not pin column {weight}px any more"
        );
        assert!(
            merge.contains(&format!("horizontal-stretch: {weight}")),
            "column {weight} must stretch with the window"
        );
    }
    assert!(
        !merge.contains("width: 200px"),
        "the header spacer must not be a pinned width"
    );
    assert!(
        merge.contains("horizontal-stretch: 320"),
        "the header spacer must carry twice the row-button stretch"
    );
    assert_eq!(
        merge.matches("horizontal-stretch: 160").count(),
        2,
        "the two row buttons must join the shared stretch system"
    );
    assert_eq!(
        merge.matches("preferred-width: 0px").count(),
        17,
        "8 header cells + 7 data cells + 2 buttons must zero their preferred size"
    );
}

// ---- Fix round 1: the PathRow action stays at the right edge (S7) ----

// ---- Final review I1: merge write failures open the result modal ----

#[test]
fn the_merge_write_failures_open_the_result_modal() {
    // I1 / G4+S6: Generate pushes the centered modal on a write failure;
    // the merge apply's write-side arms (plan, Replace clear, emit) must
    // do the same through one shared helper. The engine arm runs before
    // any plan exists and keeps the Failed card alone — exactly like
    // Generate's engine failure.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();

    let helper_start = source
        .find("fn fail_merge_write(")
        .expect("the write-failure helper must exist");
    let helper = &source[helper_start..];
    let helper = &helper[..helper.find("\n}").expect("helper body must end")];
    // rustfmt may split the call across lines: normalize like the other
    // source pins in this file.
    let helper: String = helper.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        helper.contains("push_run_result( ui, false,"),
        "fail_merge_write must open the modal with ok=false"
    );
    assert!(
        helper.contains("fail_merge_apply(ui, flow, code);"),
        "a write failure must also land the Failed card"
    );

    let start = source
        .find("fn register_merge_callbacks")
        .expect("register_merge_callbacks must exist");
    let end = source
        .find("fn register_deletion_callbacks")
        .expect("register_deletion_callbacks must exist");
    let merge = &source[start..end];

    // Engine arm: no plan exists yet — Failed card only, no modal.
    let engine_arm_start = merge
        .find("let bundle = match outcome {")
        .expect("the engine outcome must be matched");
    let engine_arm_end = merge
        .find("let country = bundle.manifest.country.code();")
        .expect("the country follows the engine");
    let engine_arm = &merge[engine_arm_start..engine_arm_end];
    assert!(
        engine_arm.contains("fail_merge_apply("),
        "an engine failure must keep the Failed card"
    );
    assert!(
        !engine_arm.contains("fail_merge_write(") && !engine_arm.contains("push_run_result("),
        "an engine failure before any plan must not open the modal"
    );

    // Plan arm: modal with ok=false and no path (no plan was produced).
    let plan_arm_start = merge
        .find("let plan = match plan_today(country, \"merge\", strategy)")
        .expect("the apply must plan the write");
    let clear_arm_start = merge
        .find("if strategy == OutputStrategy::Replace")
        .expect("the Replace clear must follow the plan");
    let plan_arm = &merge[plan_arm_start..clear_arm_start];
    assert!(
        plan_arm.contains("fail_merge_write("),
        "a plan failure must open the modal"
    );
    assert!(
        plan_arm.contains("Path::new(\"\")"),
        "a failed plan has no attempted folder to show"
    );

    // Replace arm: modal with ok=false and the attempted folder.
    let emit_match_start = merge
        .find("match emit_merge_bundle(")
        .expect("the apply must reach the emitter");
    let clear_arm = &merge[clear_arm_start..emit_match_start];
    assert!(
        clear_arm.contains("fail_merge_write(&ui, &flow, &text, &plan.dir"),
        "a Replace clear failure must open the modal with the attempted folder"
    );

    // Emit arm: modal with ok=false and the attempted folder. Same
    // adjacency contract as `merge_apply_callback`: the apply slice ends at
    // the `on_cancel` registration that immediately follows it.
    let apply_end = merge
        .find("MergeState>().on_cancel(move ||")
        .expect("merge_apply_callback contract: the apply slice must end at the next callback registration (`on_cancel`)");
    let emit_arm = &merge[emit_match_start..apply_end];
    let emit_err = emit_arm
        .find("Err(error)")
        .expect("the emitter must have a failure arm");
    let emit_err_arm = &emit_arm[emit_err..];
    assert!(
        emit_err_arm.contains("fail_merge_write("),
        "an emit failure must open the modal"
    );
    assert!(
        emit_err_arm.contains("&plan.dir"),
        "the emit failure must show the attempted folder"
    );
}

// ---- Final review I2: the shared copy never claims "generación" ----

#[test]
fn the_shared_run_copy_is_flow_neutral() {
    // I2: the result modal and the same-day conflict dialog render for
    // Merge as well as Generate — the deleted Result view used to carry
    // "Resultado de la fusión" — so their copy must not say "generación".
    // generate.slint keeps its own wording: that card is Generate-only.
    let run_result = ui_file("run_result.slint");
    assert!(
        run_result.contains("Corrida completada"),
        "the modal status must be flow-neutral"
    );
    assert!(
        !run_result.contains("Generación completada"),
        "the modal must not say Generación for merge runs"
    );

    let conflict = ui_file("conflict.slint");
    assert!(
        conflict.contains("Ya existe una corrida de hoy"),
        "the conflict title must be flow-neutral"
    );
    assert!(
        !conflict.contains("generación"),
        "the conflict dialog must not say generación"
    );
    assert!(
        conflict.contains("generar una nueva corrida"),
        "the conflict hint must be flow-neutral"
    );
    assert!(
        !conflict.contains("generar uno nuevo"),
        "the conflict hint must not say generar uno nuevo"
    );

    let generate = ui_file("generate.slint");
    assert!(
        generate.contains("Generación completada"),
        "the Generate-only Completed card keeps its wording"
    );
}

// ---- Final review I3: on_apply re-validates the root (S3 / README) ----

#[test]
fn the_merge_apply_revalidates_the_output_root_before_the_engine() {
    // I3 / S3: the pushed `output_root_ready` only refreshes at
    // startup/pick/clear, so a configured folder deleted afterwards still
    // looks ready. on_apply must re-read the live root before the engine
    // runs (the check needs no country), refuse with OUTPUT_ROOT_MISSING
    // without moving the machine, and merge.slint must render the fixed
    // S3 copy for that code — the README promises it for both flows.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let apply = merge_apply_callback(&source);

    let root_check = apply
        .find("catalog_countries::config::output_root()")
        .expect("on_apply must re-read the live output root");
    let refusal = apply
        .find("OUTPUT_ROOT_MISSING")
        .expect("the refusal must surface OUTPUT_ROOT_MISSING");
    let applying = apply
        .find("set_run_state(\"Applying\"")
        .expect("the apply enters Applying once it starts");
    let engine = apply
        .find("merge_manual(")
        .expect("the apply must run the engine");
    assert!(
        root_check < refusal && refusal < applying && applying < engine,
        "the root must be re-validated, refused and returned from before Applying and the engine \
         (root={root_check}, refusal={refusal}, applying={applying}, engine={engine})"
    );
    assert!(
        apply[refusal..applying].contains("return;"),
        "the refusal must return without writing"
    );

    let merge_view = ui_file("merge.slint");
    assert!(
        merge_view.contains("MergeState.error_code == \"OUTPUT_ROOT_MISSING\""),
        "the S3 copy must render for the OUTPUT_ROOT_MISSING code"
    );
    assert!(
        merge_view.contains("Configura la carpeta de salida en Configuraciones"),
        "missing the fixed S3 copy"
    );
    assert!(
        merge_view.contains("Error: \\{MergeState.error_code}"),
        "other error codes must keep the generic banner"
    );
}

#[test]
fn the_path_row_action_stays_at_the_right_edge() {
    // Review finding: `alignment: start` in PathRow stranded the
    // "Seleccionar" button right after the path text (~1100 px of dead
    // zone at the maximized size), contradicting the row's own
    // "action on the right" promise. The FieldRow pattern
    // (settings.slint) keeps the label column at stretch 0 and lets the
    // path cell soak up the free space, so the action's box reaches the
    // row's right edge at every window size.
    let merge = ui_file("merge.slint");
    let start = merge
        .find("component PathRow inherits")
        .expect("PathRow component missing");
    let end = merge[start..]
        .find("\ncomponent ")
        .map(|offset| start + offset)
        .unwrap_or(merge.len());
    let path_row = &merge[start..end];

    assert!(
        !path_row.contains("alignment: start"),
        "PathRow must not use alignment:start — it strands the action after the path"
    );
    assert!(
        path_row.contains("horizontal-stretch: 0"),
        "the PathRow label must hold its 22% column with stretch 0"
    );
    assert!(
        path_row.contains("horizontal-stretch: 1"),
        "the path cell must soak up the free space so the action sits at the right edge"
    );
}

// ---- H1: the entity strip must not clip its action labels ----

#[test]
fn the_entity_strip_gives_its_buttons_the_full_strip_height() {
    // H1 (pre-existing): the strip's HorizontalBox inherits the std-widgets
    // default padding (8px in the fluent style), so the 40px strip's
    // content area is only 24px tall — the material TextButton then keeps
    // 4px for its label after its own 10+10px vertical padding and renders
    // "Aprobar"/"Rechazar" sliced (offline geometry probe: button h=24
    // y=8; with the vertical padding zeroed h=40 y=0 and every x stays
    // byte-identical). The horizontal inset and the 40px strip height stay
    // exactly as they were.
    let merge = ui_file("merge.slint");
    let start = merge
        .find("if row.kind == \"entity\"")
        .expect("entity group strip missing");
    let end = merge[start..]
        .find("if row.kind == \"attribute\"")
        .map(|offset| start + offset)
        .unwrap_or(merge.len());
    let strip = &merge[start..end];

    assert!(
        strip.contains("height: 40px"),
        "the strip keeps its 40px height"
    );
    assert!(
        strip.contains("padding-top: 0px"),
        "the strip box must zero its inherited top padding"
    );
    assert!(
        strip.contains("padding-bottom: 0px"),
        "the strip box must zero its inherited bottom padding"
    );
}

// ---- Probe tests (lot 4 verification): pin the extracted wiring ----

#[test]
fn ui_registers_the_extracted_conflict_and_run_result_callbacks() {
    // G4: the conflict and run-result callbacks moved out of
    // register_generate_callbacks into their own functions — ui() must
    // actually register both, otherwise the dialogs go dead silently.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();

    let ui_body = ui_body(&source);

    assert!(
        ui_body.contains("register_conflict_callbacks(&ui"),
        "ui() must register the extracted conflict answers"
    );
    assert!(
        ui_body.contains("register_run_result_callbacks(&ui"),
        "ui() must register the extracted run-result actions"
    );
}

#[test]
fn the_silent_check_never_writes_the_status_line() {
    // G2: the startup failure surfaced by surface_recorded_update_failures
    // must survive the automatic check that runs ~400 ms later, so the
    // spawn path may write the status line in exactly one place — the
    // manual check's "Buscando actualizaciones…" line. Any second write
    // here would wipe the surfaced message for announce=false users.
    let source =
        std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();

    let start = source
        .find("fn spawn_update_check")
        .expect("spawn_update_check must exist");
    let after_start = &source[start..];
    let end_offset = after_start
        .find("fn apply_check_outcome")
        .expect("apply_check_outcome must follow spawn_update_check");
    let spawn = &after_start[..end_offset];

    assert_eq!(
        spawn.matches("set_status(").count(),
        1,
        "the check path must write the status line exactly once"
    );
    assert!(
        spawn.contains("Buscando actualizaciones"),
        "the single set_status call must be the manual-check line"
    );
}
