# Stage 3C — Production Slint Shell and Clean-Result Screen Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the production `rust/` workspace its native Slint desktop shell and a clean-result screen that shows a real `GenerateCleanCatalog` run: findings, produced files, and the manifest.

**Architecture:** The accepted Stage 1 spike (`spikes/slint-material-20261202/`) is the visual and behavioural reference: its `ui/` tree, brand tokens, Material palette initialization and callback wiring are ported verbatim into `rust/`, while every synthetic callback is replaced by a call into the real use case. The root `catalog-studio` package gains `build.rs`, `slint-project.json`, `ui/`, `assets/`, and `src/main.rs`; the four domain crates are untouched except for a re-export. Generation runs synchronously inside the UI callback — the run takes well under a second on the fixture, and background execution is Stage 8's "background worker + typed UI events" item.

**Tech Stack:** Slint 1.19 (1.19.1), `slint-build` 1.19, `rfd` 0.18.0, vendored Material Components 1.1.0, Outfit/Work Sans/JetBrains Mono, existing `catalog-application` use cases.

**Specs:**
- `docs/superpowers/specs/2026-12-01-rust-catalog-app-design.md` (workspace layout lines 107-127, UI structure lines 216-249, visual system lines 251-280, infrastructure line 292)
- `docs/roadmap/2026-12-01-rust-migration-plan.md` Stage 3, work item 6
- `spikes/slint-material-20261202/SPIKE-REPORT.md` (accepted Stage 1 evidence)
- `odd/tasks/project-audit-rust-migration.md`

## Global Constraints

- Brand palette is exactly `#fffaca`, `#eb99ff`, `#b342e8`, `#5e1d89`, `#250d3a`; dark mode is mandatory; typography is Outfit (headings), Work Sans (body), JetBrains Mono (IDs/XML); normal text ≥ 4.5:1.
- Slint Royalty-free 2.0 requires the AboutSlint screen and preserved notices — the About panel ships in this stage.
- Versions are pinned to what the spike proved: `slint` `1.19` (resolves 1.19.1), `slint-build` `1.19`, `rfd` `0.18.0`, Material `1.1.0` vendored.
- The spike is **read-only reference**: copy from it, never modify it, never import from it.
- `slint-viewer` and `slint-lsp` are **not installed** (Stage 1 blocker record stands). `.slint` changes are verified through `cargo check`/`clippy` plus a running-binary smoke test, never through the viewer.
- No staging content may appear anywhere in the UI or its outputs.
- Findings displayed in the UI come from `ValidationReport`; user-facing text stays separate from stable codes.
- Test scratch state goes to `std::env::temp_dir()`.
- Windows builds go through `.superpowers/sdd/2026-12-03-stage3c-ui-shell/cargo.cmd`.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `cargo build --release` pass at every task boundary.

## Review Focus

1. **A `.slint` error only appears at build time.** There is no viewer to catch it earlier, so every task that touches `.slint` must run `cargo check` before writing more code, and the failure output must be read rather than retried blindly. Task 1 pins a compiling minimal window first.
2. **The vendored Material path is easy to get wrong.** `slint-project.json`'s `library-paths` must point at `assets/material/material-1.1.0/material.slint` relative to the project file, and `build.rs` must compile the project directory (not a single file) for that mapping to be read. Task 1 asserts `@material` imports resolve.
3. **Assets are referenced by relative path from the `.slint` file.** `../assets/fonts/*.ttf` and `@image-url("../assets/brand/...")` only work if the files were copied to the exact locations; a missing font silently falls back. Task 2 asserts every bundled asset exists and that the family names match the approved three.
4. **The UI must not fabricate results.** The result screen shows what `GenerateCleanCatalog` returned — files, findings, manifest — never a hard-coded summary. Task 5 pins that the displayed file list equals `CleanBundle.files` plus `CleanBundle.artifacts` for the run that was actually executed.
5. **Cancel must stay side-effect free.** The state machine already guarantees `Cancel` never generates; the UI must not call the use case on cancel. Task 3 asserts the use case is referenced exactly once in the whole wiring — the confirm callback — so a cancel path that started generating would fail the test.

---

## File structure

### Create

```text
rust/build.rs                          # slint_build::compile(".")
rust/slint-project.json                # main + library-paths + edition
rust/src/main.rs                       # desktop entry
rust/ui/main.slint                     # root window, navigation, palette init
rust/ui/brand.slint                    # BrandColors, BrandFonts, Motion
rust/ui/generate.slint                 # country + picker + inspection states
rust/ui/result.slint                   # clean-result screen
rust/ui/about.slint                    # AboutSlint + licences
rust/assets/material/material-1.1.0/   # vendored copy from the spike
rust/assets/fonts/                     # Outfit, Work Sans, JetBrains Mono + OFL
rust/assets/brand/                     # Recurso 14.svg
rust/assets/manifest.json              # provenance hashes (copied)
rust/tests/ui_shell_tests.rs           # asset/palette/result-data assertions
docs/audit/2026-12-03-stage3c-ui-shell-verification.md
```

### Modify

- `rust/Cargo.toml` — add `slint`, `rfd`, `slint-build`, and the `[[bin]]` target.
- `rust/src/lib.rs` — add `ui()`/`run()` and the callback wiring; keep the existing re-exports.

### Not ported (deliberate)

`ui/catalog.slint` and `ui/merge_review.slint` are **not** in this plan: their data sources arrive in Stage 8 (catalog validation) and Stage 4 (merge). The navigation therefore ships three working views — Generate, the new Result view, and About — plus the two placeholder tabs kept for contract stability, and each placeholder states which stage owns it.

---

## Task Right-Sizing note

Seven tasks. Task 1 proves the toolchain, Tasks 2-3 build the shell and its interaction, Tasks 4-5 connect real data, Tasks 6-7 verify and document.

---

### Task 1: Slint toolchain in the production workspace

**Files:**
- Create: `rust/build.rs`, `rust/slint-project.json`, `rust/ui/main.slint`, `rust/assets/material/material-1.1.0/**`, `rust/assets/fonts/**`, `rust/assets/brand/**`, `rust/assets/manifest.json`
- Modify: `rust/Cargo.toml`
- Test: `rust/tests/ui_shell_tests.rs`

**Interfaces:**
- Consumes: the accepted spike as read-only source (`spikes/slint-material-20261202/`).
- Produces:
  - `rust/Cargo.toml` gains `slint = "1.19"`, `rfd = "0.18.0"`, `[build-dependencies] slint-build = "1.19"`, and `[[bin]] name = "catalog-studio" path = "src/main.rs"`.
  - `rust/build.rs`: `fn main() { slint_build::compile(".").expect("slint compile"); }`.
  - `rust/slint-project.json`: `{ "main": "ui/main.slint", "library-paths": { "material": "assets/material/material-1.1.0/material.slint" }, "edition": "1.19" }`.
  - `rust/ui/main.slint`: `export component MainWindow inherits MaterialWindow` with `title: "Catalog Studio"`, importing `@material` and `std-widgets.slint` only — no local views yet.
  - `rust/src/main.rs`: `fn main() { catalog_studio::run().expect("slint run"); }`.

- [ ] **Step 1: Copy the vendored library and assets from the spike**

Copy, without modifying the source:

```text
spikes/slint-material-20261202/material-1.1.0/  -> rust/assets/material/material-1.1.0/
spikes/slint-material-20261202/assets/fonts/     -> rust/assets/fonts/
spikes/slint-material-20261202/assets/brand/     -> rust/assets/brand/
spikes/slint-material-20261202/assets/manifest.json -> rust/assets/manifest.json
```

- [ ] **Step 2: Write the failing test**

`rust/tests/ui_shell_tests.rs`:

```rust
const SPIKE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../spikes/slint-material-20261202");

fn asset(name: &str) -> String {
    format!("{}/assets/{name}", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn the_material_library_and_every_bundled_asset_exist() {
    assert!(std::path::Path::new(&asset("material/material-1.1.0/material.slint")).exists());
    for font in ["fonts/Outfit.ttf", "fonts/WorkSans.ttf", "fonts/JetBrainsMono.ttf",
                 "fonts/OFL-Outfit.txt", "fonts/OFL-WorkSans.txt", "fonts/OFL-JetBrainsMono.txt",
                 "brand/Recurso 14.svg", "manifest.json"] {
        assert!(std::path::Path::new(&asset(font)).exists(), "missing {font}");
    }
}

#[test]
fn the_vendored_material_copy_matches_the_spike_byte_for_byte() {
    // The spike is the accepted reference; a drifted copy would silently change look and feel.
    let mut compared = 0;
    for entry in walk(&format!("{SPIKE}/material-1.1.0")) {
        let relative = entry.strip_prefix(&format!("{SPIKE}/material-1.1.0")).unwrap();
        let production = format!("{}/assets/material/material-1.1.0/{}", env!("CARGO_MANIFEST_DIR"), relative.display());
        assert_eq!(
            std::fs::read(&entry).unwrap(),
            std::fs::read(&production).unwrap_or_default(),
            "drift in {relative:?}"
        );
        compared += 1;
    }
    assert!(compared > 50, "expected the full library, compared {compared}");
}

fn walk(root: &str) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![std::path::PathBuf::from(root)];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() { stack.push(path); } else { out.push(path); }
        }
    }
    out
}
```

- [ ] **Step 3: Run the test to verify it fails**

Run: `cargo test --manifest-path rust/Cargo.toml --test ui_shell_tests`
Expected: FAIL — the assets do not exist yet.

- [ ] **Step 4: Add the toolchain and a minimal window**

Write `build.rs`, `slint-project.json`, `src/main.rs`, and the minimal `ui/main.slint` (root window with title only), then add the dependencies: `cargo add slint rfd --manifest-path rust/Cargo.toml` and `cargo add slint-build --build --manifest-path rust/Cargo.toml` (the `--build` flag places it under `[build-dependencies]`). Record the resolved versions in the ledger.

- [ ] **Step 5: Run `cargo check` and the test**

Run: `cargo check --manifest-path rust/Cargo.toml && cargo test --manifest-path rust/Cargo.toml --test ui_shell_tests`
Expected: both PASS. If `cargo check` reports a `.slint` error, read it and fix the import or path — do not retry unchanged.

- [ ] **Step 6: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): add the Slint toolchain and vendored Material library"
```

---

### Task 2: Brand shell, navigation, and About

**Files:**
- Create: `rust/ui/brand.slint`, `rust/ui/about.slint`
- Modify: `rust/ui/main.slint`
- Test: `rust/tests/ui_shell_tests.rs`

**Interfaces:**
- Consumes: `spikes/slint-material-20261202/ui/{brand,about,main}.slint` as the copy source; Task 1 assets.
- Produces:
  - `ui/brand.slint` exporting `BrandColors` (`background #250d3a`, `text #fffaca`, `action #eb99ff`, `action_text #250d3a`, `accent #b342e8`, `surface #5e1d89`), `BrandFonts` (`heading Outfit`, `body Work Sans`, `mono JetBrains Mono`), and `Motion { in-out property <bool> enabled: true; }`.
  - `ui/about.slint` exporting `AboutPanel` with the AboutSlint widget and the licence block (Slint GPLv3/commercial, Material MIT, OFL fonts, brand mark).
  - `ui/main.slint` gaining `export global Navigation { in-out property <string> current_view: "Generate"; }`, the `MainWindow.init` block that sets `Palette.color_scheme = ColorScheme.dark` and all 23 `MaterialPalette.schemes.dark.*` roles from `BrandColors`, the logo/title/subtitle header, the tab row, and `if Navigation.current_view == …` view switches.
  - `catalog_studio::ui()` returning the constructed `MainWindow` and `catalog_studio::run()` running the event loop, with `Motion.enabled` set from `platform::animations_enabled()`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_brand_tokens_match_the_approved_palette() {
    let source = std::fs::read_to_string(format!("{}/ui/brand.slint", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for token in ["#fffaca", "#eb99ff", "#b342e8", "#5e1d89", "#250d3a"] {
        assert!(source.contains(token), "missing {token}");
    }
    for family in ["Outfit", "Work Sans", "JetBrains Mono"] {
        assert!(source.contains(family), "missing {family}");
    }
}

#[test]
fn the_about_panel_carries_every_licence_obligation() {
    let source = std::fs::read_to_string(format!("{}/ui/about.slint", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for obligation in ["Slint", "GPLv3", "MIT", "Open Font License", "Makrozai"] {
        assert!(source.contains(obligation), "missing {obligation}");
    }
}

#[test]
fn the_window_declares_title_navigation_and_dark_palette() {
    let source = std::fs::read_to_string(format!("{}/ui/main.slint", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(source.contains("title: \"Catalog Studio\""));
    assert!(source.contains("export global Navigation"));
    assert!(source.contains("Palette.color_scheme = ColorScheme.dark"));
    assert!(source.contains("MaterialPalette.schemes.dark.primary"));
    // The AboutSlint widget itself lives in about.slint, not in the shell.
    assert!(!source.contains("AboutSlint"));
    assert!(source.contains("AboutPanel"));
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml --test ui_shell_tests`
Expected: FAIL — the files do not exist.

- [ ] **Step 3: Port the three `.slint` files from the spike**

Copy `brand.slint` and `about.slint` unchanged. Build `main.slint` from the spike's `main.slint` **without** the `GenerateFlow`, `CatalogFlow`, `MergeReviewFlow` imports or conditionals: keep the header, the navigation tabs, the About toggle and `AboutPanel`. The `Result` view is added by Task 5 — do not reference `ResultFlow` here, or the build breaks before it exists.

Port `ui()`/`run()` and `include_modules!()` from `spikes/.../src/lib.rs:20,210-253`, dropping the generate/merge/catalog callback registrations (Tasks 3-5 add what they need).

- [ ] **Step 4: Run `cargo check`**

Run: `cargo check --manifest-path rust/Cargo.toml`
Expected: PASS.

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml --test ui_shell_tests`
Expected: PASS

- [ ] **Step 6: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): add the branded Slint shell with navigation and About"
```

---

### Task 3: Generate flow wired to the real inspection state machine

**Files:**
- Create: `rust/ui/generate.slint`
- Modify: `rust/ui/main.slint`, `rust/src/lib.rs`
- Test: `rust/tests/ui_shell_tests.rs`

**Interfaces:**
- Consumes: `catalog_application::{GenerateState-free names}` — specifically `InspectionState`, `InspectionEvent`, `transition`, `InspectWorkbook`, `ProgressEvent`, `WorkbookReader`; `catalog_infrastructure::CalamineReader`; `rfd` for the picker.
- Produces:
  - `ui/generate.slint` exporting `GenerateState` with `country`, `selected_workbook`, `run_state`, `progress_stage`, `summary_*`, plus callbacks `select-workbook()`, `cancel()`, `start-inspection()`, `confirm-generate()`.
  - `ui/main.slint` rendering `if Navigation.current_view == "Generate" : GenerateFlow {}`.
  - `catalog_studio::ui()` registering:
    - `on_select_workbook` → `rfd::FileDialog::add_filter("Workbook", &["xlsx"]).pick_file()`; `None` leaves state unchanged (cancel does not advance), `Some(path)` moves `CountrySelected → WorkbookSelected` and stores the path.
    - `on_start_inspection` → runs `InspectWorkbook::run` synchronously with `CalamineReader`, collects `ProgressEvent`s into `progress_stage`, then transitions to `ValidationReady`.
    - `on_cancel` → `transition(state, InspectionEvent::Cancel)` only; **never** calls the use case.
    - `on_confirm_generate` → transitions with `ValidGenerate`/`GenerateAnyway`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_generate_view_declares_its_state_and_callbacks() {
    let source = std::fs::read_to_string(format!("{}/ui/generate.slint", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for item in ["export global GenerateState", "select-workbook", "start-inspection",
                 "cancel", "confirm-generate", "Seleccionar XLSX"] {
        assert!(source.contains(item), "missing {item}");
    }
}

#[test]
fn the_main_window_hosts_the_generate_view() {
    let source = std::fs::read_to_string(format!("{}/ui/main.slint", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(source.contains("if Navigation.current_view == \"Generate\" : GenerateFlow {}"));
    assert!(source.contains("import { GenerateFlow }"));
}

#[test]
fn the_generator_is_invoked_from_exactly_one_callback() {
    // Guard for the cancel path: `Cancel` must only transition state, so the
    // use case may appear once in the whole wiring — the confirm callback.
    // (Whether Cancel can generate is separately pinned by the state tests.)
    let source = std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let calls = source.matches("GenerateCleanCatalog::run").count();
    assert_eq!(calls, 1, "expected the use case exactly once, found {calls}");
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml --test ui_shell_tests`
Expected: FAIL.

- [ ] **Step 3: Port and wire the generate view**

Copy `spikes/.../ui/generate.slint` and replace its synthetic `GenerateState` callbacks with the four named above. In `src/lib.rs` register them against `ui.global::<GenerateState>()`, holding the current `InspectionState` and the selected path in an `Rc<RefCell<…>>` captured by each closure, mirroring the spike's `register_generate_callbacks` shape (`spikes/.../src/lib.rs:45-96`).

- [ ] **Step 4: Run `cargo check` and the tests**

Run: `cargo check --manifest-path rust/Cargo.toml && cargo test --manifest-path rust/Cargo.toml --test ui_shell_tests`
Expected: PASS.

- [ ] **Step 5: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): wire the generate flow to the inspection state machine"
```

---

### Task 4: Run real clean generation from the UI

**Files:**
- Modify: `rust/src/lib.rs`, `rust/ui/generate.slint`
- Test: `rust/tests/ui_shell_tests.rs`

**Interfaces:**
- Consumes: `GenerateCleanCatalog::run_with`, `Artifacts::{Disabled,Enabled}`, `CleanBundle` (Stage 3B); Task 3 callbacks.
- Produces:
  - `GenerateState` gains `include_artifacts: bool`, `master_bytes`, `sales_bytes`, `artifact_count`, `finding_error_count`, `finding_warning_count`, `finding_info_count`.
  - `on_confirm_generate` now calls `GenerateCleanCatalog::run_with(&CalamineReader, spec, path, run_id, artifacts)` and pushes the resulting bundle into a shared `Rc<RefCell<Option<CleanBundle>>>` that Task 5 renders; on `GenerateError` it sets `run_state = "Failed"` and stores the stable code.
  - `run_id` is derived from the selected file name stem plus a counter — no timestamps inside content.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn the_generate_state_exposes_the_fields_the_result_screen_needs() {
    let source = std::fs::read_to_string(format!("{}/ui/generate.slint", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for field in ["include_artifacts", "master_bytes", "sales_bytes", "artifact_count",
                  "finding_error_count", "finding_warning_count", "finding_info_count"] {
        assert!(source.contains(field), "missing {field}");
    }
}
```

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test --manifest-path rust/Cargo.toml --test ui_shell_tests`
Expected: FAIL.

- [ ] **Step 3: Implement the callback**

`on_confirm_generate` performs: transition → `GenerateCleanCatalog::run_with` → copy counts and byte lengths into the Slint properties → transition to `Completed` or store the error code and set `Failed`. The bundle itself stays in Rust for Task 5; only derived scalars cross into `.slint` here.

- [ ] **Step 4: Run `cargo check` and the tests**

Run: `cargo check --manifest-path rust/Cargo.toml && cargo test --manifest-path rust/Cargo.toml --test ui_shell_tests`
Expected: PASS.

- [ ] **Step 5: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): run clean generation from the UI"
```

---

### Task 5: Clean-result screen

**Files:**
- Create: `rust/ui/result.slint`
- Modify: `rust/ui/main.slint`, `rust/src/lib.rs`
- Test: `rust/tests/ui_shell_tests.rs`

**Interfaces:**
- Consumes: `CleanBundle` fields — `files`, `artifacts`, `findings`, `manifest` (Stage 3A/3B).
- Produces:
  - `ui/result.slint` exporting `ResultState` with `run_id`, `country`, `flow`, `created_at`, `catalog_files: [string]`, `artifact_files: [string]`, `notes: [string]`, counters `error_count`/`warning_count`/`info_count`, and `finding_codes: [string]`.
  - A `ResultFlow` component rendering: the two catalog files, the optional artifact list (empty when disabled), the four counters, the stable finding codes with their counts, the manifest identity, and the `inventory-allocation=absent-when-sheet-empty` note when present.
  - `ui/main.slint` hosting `if Navigation.current_view == "Result" : ResultFlow {}`, and the tab row gaining a `Result` entry.
  - `catalog_studio::push_result(&CleanBundle)` — a function that copies the bundle's display data into `ResultState` — called right after a successful run.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_result_view_renders_every_bundle_section() {
    let source = std::fs::read_to_string(format!("{}/ui/result.slint", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for item in ["export global ResultState", "catalog_files", "artifact_files", "notes",
                 "error_count", "warning_count", "info_count", "finding_codes",
                 "inventory-allocation=absent-when-sheet-empty"] {
        assert!(source.contains(item), "missing {item}");
    }
}

#[test]
fn the_main_window_hosts_the_result_view_and_the_tab() {
    let source = std::fs::read_to_string(format!("{}/ui/main.slint", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(source.contains("if Navigation.current_view == \"Result\" : ResultFlow {}"));
    assert!(source.contains("ResultFlow"));
    assert!(source.contains("\"Result\""));
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml --test ui_shell_tests`
Expected: FAIL.

- [ ] **Step 3: Implement the view and the copy function**

`push_result` copies `bundle.files` names, `bundle.artifacts` names, `bundle.manifest.{run_id,country,flow,created_at,notes}`, and the counts from `ValidationReport::error_count`/`warning_count` (with the info count as `findings.len() - errors - warnings`) into `ResultState`. Nothing is derived or invented in the UI.

- [ ] **Step 4: Run `cargo check` and the tests**

Run: `cargo check --manifest-path rust/Cargo.toml && cargo test --manifest-path rust/Cargo.toml --test ui_shell_tests`
Expected: PASS.

- [ ] **Step 5: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): add the clean-result screen"
```

---

### Task 6: Windows smoke test

**Files:**
- Create: `.superpowers/sdd/2026-12-03-stage3c-ui-shell/ui-smoke.ps1`
- Test: manual/UIA evidence, recorded in the ledger

**Interfaces:**
- Consumes: the release binary from Task 5.
- Produces: evidence that the shell starts, navigates, opens About, and reaches the result view with real data.

- [ ] **Step 1: Build the release binary**

Run: `cargo build --manifest-path rust/Cargo.toml --release`
Expected: PASS.

- [ ] **Step 2: Write and run the UIA smoke script**

Model it on `.superpowers/sdd/2026-12-02-stage1-slint-material-spike/task-7-ui-smoke.ps1`: start the binary, assert the window name is `Catalog Studio`, invoke the `Generate`, `Result`, and `Acerca de` controls, assert each view is reached, and capture `SPIKE`-style screenshots into the SDD directory. The file picker is **not** opened in the automated pass (it is modal); its cancel behaviour is already covered by the Stage 1 smoke test and the state-machine tests.

- [ ] **Step 3: Record the result**

Paste the observed control names, view transitions, and screenshot paths into the ledger. Any control that cannot be invoked is a blocker for this task, not a note.

- [ ] **Step 4: Commit the script**

```bash
git add .superpowers/sdd/2026-12-03-stage3c-ui-shell/ui-smoke.ps1
git commit -m "test(rust): add the Windows UI smoke script"
```

*(The SDD directory is git-ignored; if the add is a no-op, record that in the ledger instead of forcing the file into the repository.)*

---

### Task 7: Stage 3C verification report

**Files:**
- Create: `docs/audit/2026-12-03-stage3c-ui-shell-verification.md`
- Test: none (documentation task)

**Interfaces:**
- Consumes: Tasks 1-6.
- Produces: the Stage 3 closure document.

- [ ] **Step 1: Write the report**

Record:

- **Toolchain**: resolved `slint`, `slint-build`, `rfd` versions; that Material 1.1.0 is vendored byte-identical to the accepted spike; that `slint-viewer`/`slint-lsp` remain unavailable and how `.slint` was verified instead.
- **Work item 6 (clean result UI)**: which screen shows what, and that every value on it comes from `CleanBundle`.
- **Brand and accessibility**: palette tokens, the three families, AboutSlint + licences, dark scheme, `Motion.enabled` wired to `platform::animations_enabled()`.
- **Smoke evidence**: window name, controls invoked, views reached, screenshot paths.
- **Deliberate scope limits**: catalog and merge views deferred to Stages 8 and 4; generation runs synchronously with background execution deferred to Stage 8; placeholder tabs retained for navigation contract.
- **Open items**: Stage 4, Stage 3B already closed, GT blocked.

- [ ] **Step 2: Run the full gate battery**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace && cargo build --manifest-path rust/Cargo.toml --release`
Expected: PASS. Record the test count in the ledger.

- [ ] **Step 3: Commit**

```bash
git add docs/audit/2026-12-03-stage3c-ui-shell-verification.md
git commit -m "docs: record Stage 3C UI shell verification"
```
