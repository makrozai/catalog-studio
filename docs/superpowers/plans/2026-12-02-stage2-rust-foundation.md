# Stage 2 — Rust Foundation, Inspection, and Templates Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Create the production `rust/` workspace with typed domain boundaries, local XLSX inspection with structured findings, the inspection state machine, per-country synthetic templates, and canonical XML comparison — without generating catalog XML yet.

**Architecture:** A Cargo workspace at `rust/` layered as `domain` (side-effect-free types) → `countries` (NI/HN/GT spec tables) → `application` (use cases and ports) → `infrastructure` (calamine reader, rust_xlsxwriter templates, run directories, quick-xml canonicalizer). The root package `catalog-studio` is the composition root; it gains a Slint `main.rs` in a later stage. Python remains untouched and is never a dependency.

**Tech Stack:** Stable Rust 1.100.1, edition 2024, `calamine` (XLSX reading), `rust_xlsxwriter` (template writing), `quick-xml` (canonical XML), `serde`/`serde_json` (manifests and expectations), `thiserror` (typed errors).

**Specs:**
- `docs/superpowers/specs/2026-12-01-rust-catalog-app-design.md` (Architecture, Domain model, Application use cases, Flow state machines, Infrastructure choices, Testing and acceptance)
- `docs/roadmap/2026-12-01-rust-migration-plan.md` Stage 2
- `odd/tasks/project-audit-rust-migration.md`

## Global Constraints

- Stage 2 must not generate catalog XML. `GenerateCleanCatalog` and merge belong to Stage 3+.
- Inspection needs no Google credentials and no network. Normal operation performs zero network I/O.
- Findings must carry, when available: country, flow, sheet, row, column, entity ID, raw value, consequence, remediation. Stable error codes are separate from user-facing text.
- Canonical tabs are exactly `BASE EQUIPOS_ACC_EQUIPOS HOGAR`, `PLANES POSTPAGO`, `price_master_claroni`, `CATEGORY_SALES`. Tab **name** is the identifier; tab position is not (NI vs HN positions differ).
- Cell values are read as displayed strings. `24` and `24.0` are a meaningful difference; blanket numeric normalization is forbidden.
- `fixtures/` is read-only. Tests reach it through `env!("CARGO_MANIFEST_DIR")` plus a relative climb — `/../fixtures/...` from the root package (`rust/`), `/../../fixtures/...` for files under `rust/fixtures/`, and `/../../../fixtures/...` from a nested crate (`rust/crates/<name>/`) — never a working-directory-relative path.
- Test scratch state goes to `std::env::temp_dir()`, outside the worktree. Never commit `rust/target/` or run directories.
- GT has no real source files. GT specs are declared but GT template generation is deferred to Stage 6; never fabricate GT source data.
- Cancel must never create final output. Final artifacts are written to a temporary run directory and moved atomically only after all required outputs exist.
- Windows builds require the MSVC wrapper (`VsDevCmd.bat -arch=x64` then Cargo). Bare `cargo` fails without it.
- Edition 2024. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` must all pass at every task boundary.

## Review Focus

1. **XLSX libraries expose typed values, not displayed strings.** A reader that returns `24.0` where the sheet shows `24` silently breaks parity. Task 2 pins a differential test against `fixtures/ni/source/formatted-values.json` that must report zero mismatches.
2. **`calamine` returns trailing empty rows and phantom columns.** Row counts and header rows are asserted exactly against the fixture, so a phantom row fails the test instead of shifting every later index.
3. **Template files are not byte-deterministic** (XLSX embeds timestamps). Task 6 asserts equality of the parsed sheet matrix against a committed JSON expectation, never byte equality.
4. **Cancel can leak output.** Task 4 pins `Cancel` as a legal transition only from `ValidationReady` back to `WorkbookSelected`, and Task 5 pins that a run directory is committed only by an explicit `commit()` call.
5. **Path traversal in run directories.** Task 5 pins refusal of a run id containing `..` or an absolute path, and refusal to write outside the selected run root.

---

## File structure

### Create

```text
rust/
  Cargo.toml                      # workspace + root package `catalog-studio`
  .gitignore                      # target/, run dirs
  src/
    lib.rs                        # composition root: wires reader, specs, use cases
  fixtures/
    templates/
      ni.json                     # expected sheet matrix for the NI template
      hn.json                     # expected sheet matrix for the HN template
  crates/
    domain/
      Cargo.toml
      src/lib.rs
      src/country.rs              # Country
      src/workbook.rs             # Workbook, Worksheet, CellValue, SourceLocation
      src/findings.rs             # Severity, ValidationFinding, ValidationReport
      src/run.rs                  # ArtifactManifest (RunSpec/ImageSettings arrive with Stage 3)
      src/compare.rs              # ComparisonReport, AllowedDifference, DifferenceKind
    countries/
      Cargo.toml
      src/lib.rs                  # CountrySpec + spec lookup
      src/canonical.rs            # canonical tabs and required-column tables
      src/ni.rs  src/hn.rs  src/gt.rs
    application/
      Cargo.toml
      src/lib.rs
      src/ports.rs                # WorkbookReader, TemplateWriter, ProgressSink
      src/inspect.rs              # InspectWorkbook + structure detection
      src/inspection_state.rs     # InspectionState/Event/transition
      src/template.rs             # GenerateCountryTemplate
      src/progress.rs             # ProgressEvent
      tests/
        structure_tests.rs        # in-memory workbook builders
        state_tests.rs            # state machine transitions
    infrastructure/
      Cargo.toml
      src/lib.rs
      src/xlsx_read.rs            # calamine -> Workbook
      src/xlsx_template.rs        # rust_xlsxwriter -> TemplateWriter
      src/run_dir.rs              # temporary run directory + atomic commit
      src/xml_canonical.rs        # quick-xml canonicalizer + compare
      tests/
        reader_fixture_tests.rs
        run_dir_tests.rs
        template_roundtrip_tests.rs
        canonical_xml_tests.rs
  tests/
    inspection_tests.rs            # composition-root end-to-end inspection (NI fixture)
```

Application tests live at `rust/crates/application/tests/{structure_tests,state_tests}.rs`; infrastructure tests live at `rust/crates/infrastructure/tests/`. `state_tests.rs` is listed under the application crate, not the root.

### Modify

- `.gitignore` — add `rust/target/`, `rust/**/run-*/`.

---

## Task Right-Sizing note

Seven tasks, each ending in an independently testable deliverable with its own commit. Scaffolding, ignore rules, and dependency pinning are folded into Task 1 because every later task needs them.

---

### Task 1: Workspace scaffold and domain types

**Files:**
- Create: `rust/Cargo.toml`, `rust/.gitignore`, `rust/src/lib.rs`, `rust/crates/domain/Cargo.toml`, `rust/crates/domain/src/{lib,country,workbook,findings,run,compare}.rs`
- Modify: `.gitignore`
- Test: `rust/crates/domain/src/findings.rs` (unit tests) and `rust/crates/domain/src/run.rs` (unit tests)

**Interfaces:**
- Consumes: nothing.
- Produces (later tasks depend on these exact names):
  - `Country { Ni, Gt, Hn }` with `fn code(&self) -> &'static str` returning `"NI"`, `"GT"`, `"HN"`.
  - `Severity { Info, Warning, Error }`.
  - `SourceLocation { sheet: String, row: Option<u32>, column: Option<String> }`.
  - `CellValue { Empty, Text(String) }` with `fn as_str(&self) -> &str`.
  - `Worksheet { name: String, rows: Vec<Vec<CellValue>> }` with `fn header(&self) -> Vec<String>` (row 0 as text) and `fn data_rows(&self) -> &[Vec<CellValue>]` (rows 1..).
  - `Workbook { source_path: PathBuf, sheets: Vec<Worksheet> }` with `fn sheet(&self, name: &str) -> Option<&Worksheet>`.
  - `ValidationFinding { code: &'static str, severity: Severity, country: Option<Country>, flow: Option<&'static str>, location: SourceLocation, entity: Option<String>, raw_value: Option<String>, consequence: &'static str, remediation: &'static str }`.
  - `ValidationReport { findings: Vec<ValidationFinding> }` with `fn error_count(&self)`, `fn warning_count(&self)`, `fn has_errors(&self)`, `fn codes(&self) -> Vec<&'static str>`.
  - `ArtifactManifest { run_id: String, country: Country, flow: String, inputs: Vec<String>, outputs: Vec<String>, created_at: String }` deriving `Serialize, Deserialize`.
  - `ComparisonReport { equal: bool, differences: Vec<AllowedDifference> }`, `AllowedDifference { path: String, kind: DifferenceKind, left: String, right: String }`, `DifferenceKind { TextValue, AttributeValue, MissingElement, ExtraElement }`.

- [ ] **Step 1: Write the failing tests**

In `rust/crates/domain/src/findings.rs`:

```rust
#[test]
fn report_partitions_counts_by_severity_and_keeps_codes_stable() {
    let mut report = ValidationReport { findings: vec![] };
    report.findings.push(finding("TAB_MISSING", Severity::Error));
    report.findings.push(finding("ROW_DUPLICATE_ITEM", Severity::Warning));
    report.findings.push(finding("TAB_EXTRA", Severity::Info));
    assert_eq!(report.error_count(), 1);
    assert_eq!(report.warning_count(), 1);
    assert!(report.has_errors());
    assert_eq!(report.codes(), vec!["TAB_MISSING", "ROW_DUPLICATE_ITEM", "TAB_EXTRA"]);
}
```

In `rust/crates/domain/src/run.rs`:

```rust
#[test]
fn manifest_round_trips_through_json() {
    let manifest = ArtifactManifest {
        run_id: "run-1".into(),
        country: Country::Ni,
        flow: "clean".into(),
        inputs: vec!["source.xlsx".into()],
        outputs: vec![],
        created_at: "2026-12-02T00:00:00Z".into(),
    };
    let json = serde_json::to_string(&manifest).unwrap();
    let back: ArtifactManifest = serde_json::from_str(&json).unwrap();
    assert_eq!(back.run_id, "run-1");
    assert_eq!(back.country, Country::Ni);
    assert_eq!(back.flow, "clean");
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-domain`
Expected: FAIL — `rust/` does not exist yet.

- [ ] **Step 3: Scaffold the workspace and implement the domain types**

Create `rust/Cargo.toml` as a workspace (`resolver = "2"`, members `[".", "crates/domain"]`) that also declares the root package `catalog-studio` (edition 2024, `[lib] path = "src/lib.rs"`), with `serde` and `serde_json` as root and domain dependencies. Implement the types exactly as named in the Interfaces block. `src/lib.rs` re-exports the domain types for the root package.

Add `rust/.gitignore` with `target/` and `run-*/`, and append `rust/target/` to the repository `.gitignore`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-domain`
Expected: PASS

- [ ] **Step 5: Run formatting and lint gates**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings`
Expected: PASS with zero warnings.

- [ ] **Step 6: Commit**

```bash
git add rust .gitignore
git commit -m "feat(rust): scaffold workspace and domain types"
```

---

### Task 2: XLSX reading as displayed strings

**Files:**
- Create: `rust/crates/infrastructure/Cargo.toml`, `rust/crates/infrastructure/src/{lib,xlsx_read}.rs`, `rust/crates/infrastructure/tests/reader_fixture_tests.rs`
- Modify: `rust/Cargo.toml` (workspace members, root dependencies)
- Test: `rust/crates/infrastructure/tests/reader_fixture_tests.rs`

**Interfaces:**
- Consumes: `Workbook`, `Worksheet`, `CellValue` from Task 1.
- Produces:
  - `infrastructure::CalamineReader` with an inherent `fn read(&self, path: &Path) -> Result<Workbook, ReadError>`. No trait yet: `application::ports::WorkbookReader` is introduced in Task 3 and implemented for `CalamineReader` there.
  - `ReadError` with stable codes `FILE_NOT_FOUND`, `FILE_UNREADABLE`, `NOT_A_WORKBOOK`, `NO_SHEETS`, exposed through `fn code(&self) -> &'static str`. It lives in `catalog-domain` (`domain::read`) and is re-exported by `infrastructure`, because Task 3's `WorkbookReader` port needs an error type neither crate can own.
  - Cell conversion rule: `Data::String(s) -> Text(s)`, `Data::Int(i) -> Text(i.to_string())`, `Data::Float(f) -> Text(f.to_string())`, `Data::Bool(b) -> Text(b.to_string())`, `Data::Empty | Data::Error(_) -> Empty`, `Data::DateTime(dt) -> Text(dt.to_string())`.

- [ ] **Step 1: Write the failing test**

`rust/crates/infrastructure/tests/reader_fixture_tests.rs`:

```rust
const NI_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../fixtures/ni/source/source.xlsx"
);
const NI_EXPECTED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../fixtures/ni/source/formatted-values.json"
);

#[test]
fn ni_source_has_the_four_canonical_tabs_with_exact_headers() {
    let workbook = CalamineReader.read(Path::new(NI_SOURCE)).unwrap();
    let names: Vec<&str> = workbook.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec![
        "BASE EQUIPOS_ACC_EQUIPOS HOGAR", "PLANES POSTPAGO",
        "price_master_claroni", "CATEGORY_SALES",
    ]);
    assert_eq!(workbook.sheet("price_master_claroni").unwrap().header(),
        vec!["ITEM_CODE","LIST_PRICE","OFFER_PRICE","PAYMENT_TERM","PLAN_CODE","FINANCING","INTERACCION","SEQUENCE","DEFAULT"]);
    assert_eq!(workbook.sheet("CATEGORY_SALES").unwrap().header(),
        vec!["CATEGORY_CODE","PARENT_CODE","NAME","DESCRIPTION"]);
}

#[test]
 fn reader_matches_every_displayed_value_in_the_fixture() {
    // Fails loudly with a mismatch list instead of silently renormalizing.
    let workbook = CalamineReader.read(Path::new(NI_SOURCE)).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(NI_EXPECTED).unwrap()).unwrap();
    let mut mismatches: Vec<String> = vec![];
    for sheet in &workbook.sheets {
        let rows = expected.get(&sheet.name).and_then(|v| v.as_array());
        let Some(rows) = rows else { mismatches.push(format!("missing sheet {}", sheet.name)); continue; };
        if rows.len() != sheet.rows.len() {
            mismatches.push(format!("{}: expected {} rows, got {}", sheet.name, rows.len(), sheet.rows.len()));
        }
        for (r, expected_row) in rows.iter().enumerate() {
            let Some(actual_row) = sheet.rows.get(r) else { continue; };
            let expected_cells: Vec<String> = expected_row.as_array().unwrap()
                .iter().map(|c| c.as_str().unwrap_or("").to_string()).collect();
            for (c, expected_cell) in expected_cells.iter().enumerate() {
                let actual = actual_row.get(c).map(|v| v.as_str().to_string()).unwrap_or_default();
                if &actual != expected_cell {
                    mismatches.push(format!("{}!r{}c{}: expected {:?}, got {:?}", sheet.name, r + 1, c + 1, expected_cell, actual));
                }
            }
        }
    }
    assert!(mismatches.is_empty(), "{} mismatches:\n{}", mismatches.len(), mismatches.join("\n"));
}

#[test]
fn unreadable_paths_return_a_stable_error_code() {
    let err = CalamineReader.read(Path::new("definitely-missing.xlsx")).unwrap_err();
    assert_eq!(err.code(), "FILE_NOT_FOUND");
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-infrastructure`
Expected: FAIL — crate does not exist.

- [ ] **Step 3: Add `calamine` and implement `CalamineReader`**

Add `calamine` with `cargo add calamine --manifest-path rust/crates/infrastructure/Cargo.toml` and record the resolved version in the SDD ledger. Implement `read()` per the conversion rule above, mapping sheet order to `Workbook.sheets` and preserving empty cells as `Empty` so column indices stay aligned.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-infrastructure`
Expected: PASS. If `reader_matches_every_displayed_value_in_the_fixture` reports mismatches, stop and record the exact mismatch list in the ledger as a Stage 3 normalization blocker — do **not** add normalization to force a pass.

- [ ] **Step 5: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): read XLSX cells as displayed strings"
```

---

### Task 3: Country specs and canonical structure detection

**Files:**
- Create: `rust/crates/countries/{Cargo.toml,src/lib.rs,src/canonical.rs,src/ni.rs,src/hn.rs,src/gt.rs}`, `rust/crates/application/{Cargo.toml,src/lib.rs,src/ports.rs,src/progress.rs,src/inspect.rs}`, `rust/crates/application/tests/structure_tests.rs`, `rust/tests/inspection_tests.rs`
- Modify: `rust/Cargo.toml`, `rust/crates/infrastructure/src/xlsx_read.rs` (add `impl WorkbookReader for CalamineReader`)
- Test: `rust/crates/application/tests/structure_tests.rs`, `rust/tests/inspection_tests.rs`

**Layering:** `domain` ← `countries` ← `application` ← `infrastructure` ← root package. `application` never depends on `infrastructure`, so its tests build `Workbook` values in memory; fixture-driven end-to-end tests live in the root package, which depends on everything.

**Interfaces:**
- Consumes: `Workbook`, `ValidationReport`, `ValidationFinding`, `Severity`, `Country`, `SourceLocation` (Task 1).
- Produces:
  - `countries::CountrySpec { country: Country, currency: &'static str, required_tabs: &'static [&'static str], required_columns: &'static [(&'static str, &'static [&'static str])], source_available: bool }`.
  - `countries::spec(Country) -> &'static CountrySpec`; `ni::SPEC`, `hn::SPEC`, `gt::SPEC` statics. GT has `source_available: false`, `currency: "GTQ"`, NI `"NIO"`, HN `"HNL"`.
  - Canonical required columns (exact, derived from `fixtures/ni/source/formatted-values.json`):
    - `BASE EQUIPOS_ACC_EQUIPOS HOGAR`: `ITEM_CODE`, `NAME`, `DESCRIPTION`, `LANGUAGE`, `LIST_PRICE`, `OFFER_PRICE`, `CURRENCY`, `CATEGORY_CODE`, `TYPE`, `BUYABLE`, `ENABLED`
    - `PLANES POSTPAGO`: `ITEM_CODE`, `NAME`, `DESCRIPTION`, `LANGUAGE`, `LIST_PRICE`, `CURRENCY`, `CATEGORY_CODE`, `TYPE`
    - `price_master_claroni`: `ITEM_CODE`, `LIST_PRICE`, `OFFER_PRICE`, `PLAN_CODE`, `SEQUENCE`
    - `CATEGORY_SALES`: `CATEGORY_CODE`, `PARENT_CODE`, `NAME`, `DESCRIPTION`
  - `application::inspect_structure(workbook: &Workbook, spec: &CountrySpec) -> ValidationReport` with stable codes: `TAB_MISSING` (Error), `TAB_EXTRA` (Info), `COLUMN_MISSING` (Error), `SHEET_EMPTY` (Warning), `HEADER_ROW_MISSING` (Error).
  - `application::ports::WorkbookReader { fn read(&self, path: &Path) -> Result<Workbook, ReadError>; }` and `application::ports::ProgressSink { fn emit(&mut self, event: ProgressEvent); }`, with `infrastructure` implementing `WorkbookReader` for `CalamineReader`.
  - `application::progress::ProgressEvent { stage: &'static str, current: u32, total: u32, code: &'static str }`.
  - `application::InspectWorkbook::run(reader: &dyn WorkbookReader, spec: &CountrySpec, path: &Path, sink: &mut dyn ProgressSink) -> Result<ValidationReport, InspectError>`.

- [ ] **Step 1: Write the failing tests**

`rust/crates/application/tests/structure_tests.rs`:

```rust
// rust/crates/application/tests/structure_tests.rs — in-memory only; this crate
// does not depend on infrastructure, so fixtures are exercised from rust/tests/.
fn cell(raw: &str) -> CellValue {
    if raw.is_empty() { CellValue::Empty } else { CellValue::Text(raw.to_string()) }
}

fn full_ni_workbook() -> Workbook {
    let spec = countries::spec(Country::Ni);
    let sheets = spec.required_columns.iter().map(|(tab, columns)| Worksheet {
        name: (*tab).to_string(),
        rows: vec![
            columns.iter().map(|c| cell(c)).collect(),
            columns.iter().map(|_| cell("x")).collect(),
        ],
    }).collect();
    Workbook { source_path: PathBuf::from("in-memory.xlsx"), sheets }
}

#[test]
fn missing_tab_is_reported_with_sheet_and_consequence() {
    let mut workbook = full_ni_workbook();
    workbook.sheets.retain(|s| s.name != "CATEGORY_SALES");
    let report = inspect_structure(&workbook, countries::spec(Country::Ni));
    let finding = report.findings.iter().find(|f| f.code == "TAB_MISSING").expect("TAB_MISSING");
    assert_eq!(finding.severity, Severity::Error);
    assert_eq!(finding.location.sheet, "CATEGORY_SALES");
    assert_eq!(finding.country, Some(Country::Ni));
    assert!(!finding.consequence.is_empty());
    assert!(!finding.remediation.is_empty());
}

#[test]
fn missing_required_column_names_the_sheet_and_column() {
    let mut workbook = full_ni_workbook();
    let sheet = workbook.sheets.iter_mut().find(|s| s.name == "price_master_claroni").unwrap();
    sheet.rows[0].retain(|cell| cell.as_str() != "LIST_PRICE");
    let report = inspect_structure(&workbook, countries::spec(Country::Ni));
    let finding = report.findings.iter().find(|f| f.code == "COLUMN_MISSING").expect("COLUMN_MISSING");
    assert_eq!(finding.location.sheet, "price_master_claroni");
    assert_eq!(finding.location.column.as_deref(), Some("LIST_PRICE"));
}

#[test]
fn empty_sheet_is_a_warning_not_an_error() {
    let mut workbook = full_ni_workbook();
    let sheet = workbook.sheets.iter_mut().find(|s| s.name == "PLANES POSTPAGO").unwrap();
    sheet.rows.truncate(1);
    let report = inspect_structure(&workbook, countries::spec(Country::Ni));
    assert!(report.findings.iter().any(|f| f.code == "SHEET_EMPTY" && f.severity == Severity::Warning));
    assert!(!report.has_errors());
}

#[test]
fn a_complete_workbook_has_no_error_findings() {
    let report = inspect_structure(&full_ni_workbook(), countries::spec(Country::Ni));
    assert!(!report.has_errors(), "unexpected errors: {:?}", report.codes());
}
```

`rust/tests/inspection_tests.rs` — the fixture-driven end-to-end test:

```rust
const NI_SOURCE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/ni/source/source.xlsx");

#[test]
fn ni_fixture_passes_structure_inspection_end_to_end() {
    let reader = CalamineReader;
    let report = InspectWorkbook::run(
        &reader,
        countries::spec(Country::Ni),
        Path::new(NI_SOURCE),
        &mut Vec::<ProgressEvent>::new(),
    ).unwrap();
    assert!(!report.has_errors(), "unexpected errors: {:?}", report.codes());
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-application`
Expected: FAIL — `inspect_structure` not found.

- [ ] **Step 3: Implement country specs, ports, and `inspect_structure`**

Add `catalog-countries` and `catalog-application` to the workspace, with `application` depending on `domain` and `countries` only. Write `canonical.rs` holding the tab and column tables verbatim from the Interfaces block; `ni.rs`/`hn.rs`/`gt.rs` each expose a `pub static SPEC: CountrySpec`. Implement `ports.rs` (`WorkbookReader`, `ProgressSink`) and `progress.rs` (`ProgressEvent`).

Implement `inspect_structure` to walk `spec.required_tabs` (missing → `TAB_MISSING`), then `spec.required_columns` against `worksheet.header()` (missing → `COLUMN_MISSING`), then flag sheets present in the workbook but absent from `spec.required_tabs` as `TAB_EXTRA`, a header-only sheet as `SHEET_EMPTY`, and a workbook with no rows at all as `HEADER_ROW_MISSING`. Every finding sets `country`, `flow: Some("inspect")`, and non-empty `consequence`/`remediation`.

Implement `InspectWorkbook::run` to read through the port, run `inspect_structure`, and emit one `ProgressEvent` per stage through the sink. Finally add `impl WorkbookReader for CalamineReader` in `rust/crates/infrastructure/src/xlsx_read.rs` and add `catalog-application` to `rust/crates/infrastructure/Cargo.toml`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-application && cargo test --manifest-path rust/Cargo.toml --test inspection_tests`
Expected: PASS for both.

- [ ] **Step 5: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): add country specs and canonical structure findings"
```

---

### Task 4: Inspection state machine and progress events

**Files:**
- Create: `rust/crates/application/src/inspection_state.rs`, `rust/crates/application/tests/state_tests.rs`
- Modify: `rust/crates/application/src/lib.rs`
- Test: `rust/crates/application/tests/state_tests.rs`

**Interfaces:**
- Consumes: `ValidationReport` (Task 1), `ports::{WorkbookReader, ProgressSink}` and `progress::ProgressEvent` (Task 3).
- Produces:
  - `InspectionState { CountrySelected, WorkbookSelected, Inspecting, ValidationReady, Generating, Completed, Failed }`.
  - `InspectionEvent { SelectWorkbook, StartInspection, InspectionFinished, Cancel, ValidGenerate, GenerateAnyway, GenerationSucceeded, GenerationFailed }`.
  - `transition(state: InspectionState, event: InspectionEvent) -> Result<InspectionState, TransitionError>`; `TransitionError { code: &'static str }` with code `INVALID_TRANSITION`.
  - Emission order pinned for `InspectWorkbook::run`: `stage="select"`, `stage="read"`, `stage="analyze"`, `stage="ready"` — exactly four events, one per stage.

- [ ] **Step 1: Write the failing tests**

`rust/crates/application/tests/state_tests.rs`:

```rust
fn go(from: InspectionState, event: InspectionEvent) -> InspectionState {
    transition(from, event).unwrap_or_else(|e| panic!("{:?} + {:?} -> {}", from, event, e.code))
}

#[test]
fn happy_path_follows_the_approved_flow() {
    let mut s = InspectionState::CountrySelected;
    s = go(s, InspectionEvent::SelectWorkbook);
    assert_eq!(s, InspectionState::WorkbookSelected);
    s = go(s, InspectionEvent::StartInspection);
    s = go(s, InspectionEvent::InspectionFinished);
    assert_eq!(s, InspectionState::ValidationReady);
    s = go(s, InspectionEvent::ValidGenerate);
    assert_eq!(s, InspectionState::Generating);
    s = go(s, InspectionEvent::GenerationSucceeded);
    assert_eq!(s, InspectionState::Completed);
}

#[test]
fn cancel_returns_to_workbook_selection_without_generating() {
    let s = go(InspectionState::ValidationReady, InspectionEvent::Cancel);
    assert_eq!(s, InspectionState::WorkbookSelected);
}

#[test]
fn cancel_is_rejected_outside_validation_ready() {
    for state in [InspectionState::CountrySelected, InspectionState::Inspecting, InspectionState::Generating, InspectionState::Completed] {
        let err = transition(state, InspectionEvent::Cancel).unwrap_err();
        assert_eq!(err.code, "INVALID_TRANSITION", "state {:?}", state);
    }
}

#[test]
fn both_generate_events_are_accepted_only_from_validation_ready() {
    for event in [InspectionEvent::ValidGenerate, InspectionEvent::GenerateAnyway] {
        assert_eq!(go(InspectionState::ValidationReady, event), InspectionState::Generating);
        assert!(transition(InspectionState::WorkbookSelected, event).is_err());
    }
}

#[test]
fn generation_can_only_end_in_completed_or_failed() {
    assert_eq!(go(InspectionState::Generating, InspectionEvent::GenerationSucceeded), InspectionState::Completed);
    assert_eq!(go(InspectionState::Generating, InspectionEvent::GenerationFailed), InspectionState::Failed);
    assert!(transition(InspectionState::ValidationReady, InspectionEvent::GenerationSucceeded).is_err());
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-application --test state_tests`
Expected: FAIL — `transition` not found.

- [ ] **Step 3: Implement the state machine and progress events**

Implement `transition` as a pure `match (state, event)` returning `Err(TransitionError { code: "INVALID_TRANSITION" })` for every pair not listed in the Interfaces block. Implement `ProgressSink` for `Vec<ProgressEvent>` in `ports.rs`, and make `InspectWorkbook::run` emit the four stages in order while reading and analyzing.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-application`
Expected: PASS, including an added test asserting `InspectWorkbook::run` on the NI fixture emits exactly `["select","read","analyze","ready"]`.

- [ ] **Step 5: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): add inspection state machine and progress events"
```

---

### Task 5: Run directory and artifact manifest

**Files:**
- Create: `rust/crates/infrastructure/src/run_dir.rs`, `rust/crates/infrastructure/tests/run_dir_tests.rs`
- Modify: `rust/crates/infrastructure/src/lib.rs`
- Test: `rust/crates/infrastructure/tests/run_dir_tests.rs`

**Interfaces:**
- Consumes: `ArtifactManifest` (Task 1).
- Produces:
  - `RunDirectory { root: PathBuf, temp: PathBuf }` with `fn create(root: &Path, run_id: &str) -> Result<RunDirectory, RunDirError>`, `fn path(&self) -> &Path`, `fn commit(self, final_name: &str) -> Result<PathBuf, RunDirError>`.
  - `RunDirError` codes: `INVALID_RUN_ID`, `ROOT_ESCAPE`, `COMMIT_FAILED`.
  - `run_id` must match `^[A-Za-z0-9_-]{1,64}$`; anything else → `INVALID_RUN_ID`.
  - `commit()` renames `temp` to `root/final_name` and fails if `final_name` would resolve outside `root` (`ROOT_ESCAPE`). `RunDirectory` has no `Drop` commit: dropping without `commit()` leaves the temp directory in place and produces nothing at the final path.

- [ ] **Step 1: Write the failing tests**

`rust/crates/infrastructure/tests/run_dir_tests.rs`:

```rust
fn temp_root() -> PathBuf {
    let root = std::env::temp_dir().join(format!("catalog-studio-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn drop_without_commit_creates_no_final_output() {
    let root = temp_root();
    {
        let run = RunDirectory::create(&root, "run-1").unwrap();
        std::fs::write(run.path().join("partial.xml"), "<x/>").unwrap();
    }
    assert!(!root.join("run-1").exists(), "cancel must never create final output");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn commit_moves_the_temp_directory_into_place() {
    let root = temp_root();
    let run = RunDirectory::create(&root, "run-2").unwrap();
    std::fs::write(run.path().join("a.xml"), "<a/>").unwrap();
    let final_path = run.commit("run-2").unwrap();
    assert!(final_path.join("a.xml").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn traversal_run_ids_and_final_names_are_refused() {
    let root = temp_root();
    assert_eq!(RunDirectory::create(&root, "../escape").unwrap_err().code(), "INVALID_RUN_ID");
    assert_eq!(RunDirectory::create(&root, "run/3").unwrap_err().code(), "INVALID_RUN_ID");
    let run = RunDirectory::create(&root, "run-4").unwrap();
    assert_eq!(run.commit("../escape").unwrap_err().code(), "ROOT_ESCAPE");
    let _ = std::fs::remove_dir_all(&root);
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-infrastructure --test run_dir_tests`
Expected: FAIL — `RunDirectory` not found.

- [ ] **Step 3: Implement `RunDirectory`**

Create the temp directory as `root/.{run_id}.tmp`, validate `run_id` with the pinned regex-free check (`chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')` plus length), and make `commit` resolve both paths with `std::path::canonicalize`-free prefix checking (`root` must be a prefix of the joined final path) before `std::fs::rename`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-infrastructure`
Expected: PASS

- [ ] **Step 5: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): add atomic run directory and manifest support"
```

---

### Task 6: Per-country synthetic templates

**Files:**
- Create: `rust/crates/infrastructure/src/xlsx_template.rs`, `rust/crates/infrastructure/tests/template_roundtrip_tests.rs`, `rust/fixtures/templates/{ni,hn}.json`, `rust/crates/application/src/template.rs`
- Modify: `rust/crates/application/src/ports.rs`, `rust/crates/infrastructure/src/lib.rs`, `rust/Cargo.toml`
- Test: `rust/crates/infrastructure/tests/template_roundtrip_tests.rs`

**Interfaces:**
- Consumes: `CountrySpec` and required columns (Task 3), `CalamineReader` (Task 2), `inspect_structure` (Task 3).
- Produces:
  - `application::ports::TemplateWriter { fn write(&self, spec: &TemplateSpec, path: &Path) -> Result<(), TemplateError>; }`.
  - `application::TemplateSpec { country: Country, sheets: Vec<TemplateSheet> }`, `TemplateSheet { name: String, headers: Vec<String>, rows: Vec<Vec<String>> }`.
  - `countries::template_spec(country: Country) -> Option<TemplateSpec>` returning `Some` for NI and HN, `None` for GT (`source_available: false`).
  - `infrastructure::XlsxTemplateWriter` implementing `TemplateWriter` via `rust_xlsxwriter`.
  - Synthetic content rules: one equipment row, one plan row, one `price_master_claroni` row referencing the plan, and a two-level `CATEGORY_SALES` tree; every required column present with a non-empty value; `CURRENCY` equals the spec currency; `LIST_PRICE` and `OFFER_PRICE` are plain integers as strings (for example `"1000"`), never `1000.0`.

- [ ] **Step 1: Write the failing tests**

`rust/crates/infrastructure/tests/template_roundtrip_tests.rs`:

```rust
#[test]
fn generated_ni_template_passes_structure_inspection() {
    let path = std::env::temp_dir().join(format!("ni-template-{}.xlsx", std::process::id()));
    XlsxTemplateWriter.write(&countries::template_spec(Country::Ni).unwrap(), &path).unwrap();
    let workbook = CalamineReader.read(&path).unwrap();
    let report = inspect_structure(&workbook, countries::spec(Country::Ni));
    assert!(!report.has_errors(), "template findings: {:?}", report.codes());
    assert_eq!(workbook.sheet("CATEGORY_SALES").unwrap().data_rows().len(), 2);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn generated_template_matrix_matches_the_committed_expectation() {
    let path = std::env::temp_dir().join(format!("hn-template-{}.xlsx", std::process::id()));
    XlsxTemplateWriter.write(&countries::template_spec(Country::Hn).unwrap(), &path).unwrap();
    let workbook = CalamineReader.read(&path).unwrap();
    let expected: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/templates/hn.json")).unwrap(),
    ).unwrap();
    assert_eq!(matrix_json(&workbook), expected, "template matrix drifted from hn.json");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn gt_template_is_deferred_not_fabricated() {
    assert!(countries::template_spec(Country::Gt).is_none());
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-infrastructure --test template_roundtrip_tests`
Expected: FAIL — `XlsxTemplateWriter` not found.

- [ ] **Step 3: Add `rust_xlsxwriter` and implement template generation**

Add the dependency with `cargo add rust_xlsxwriter --manifest-path rust/crates/infrastructure/Cargo.toml` and record the resolved version in the ledger. Implement `TemplateSpec` → worksheets with a frozen header row. Add the test helper `fn matrix_json(workbook: &Workbook) -> serde_json::Value` in `template_roundtrip_tests.rs` that renders `sheet name -> array of rows -> array of cell strings`, then generate `rust/fixtures/templates/ni.json` and `hn.json` from the produced workbooks by running that dump once, reviewing the values, and committing them as the expected fixtures.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-infrastructure --test template_roundtrip_tests`
Expected: PASS

- [ ] **Step 5: Record the manual open-in-Excel check**

Open `rust/fixtures/templates/ni.json`'s generated workbook in Excel or LibreOffice once, confirm all four tabs render and the file opens without repair prompts, and record the result in the SDD ledger. The automated round-trip is the gate; this is the human confirmation of the exit-gate wording.

- [ ] **Step 6: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): generate per-country synthetic XLSX templates"
```

---

### Task 7: Canonical XML comparison and Stage 2 exit evidence

**Files:**
- Create: `rust/crates/infrastructure/src/xml_canonical.rs`, `rust/crates/infrastructure/tests/canonical_xml_tests.rs`, `docs/audit/2026-12-02-stage2-verification.md`
- Modify: `rust/crates/infrastructure/src/lib.rs`, `rust/src/lib.rs`
- Test: `rust/crates/infrastructure/tests/canonical_xml_tests.rs`

**Interfaces:**
- Consumes: `ComparisonReport`, `AllowedDifference`, `DifferenceKind` (Task 1).
- Produces:
  - `infrastructure::canonicalize(xml: &str) -> Result<CanonicalDocument, CanonicalError>`.
  - `infrastructure::compare(left: &CanonicalDocument, right: &CanonicalDocument) -> ComparisonReport`.
  - Canonical rules: attributes sorted by name; comments and processing instructions dropped; inter-element whitespace between tags ignored; text nodes compared exactly; self-closing and empty elements are equal.
  - `rust/src/lib.rs` gains `pub use` re-exports so later stages depend on one entry point.

- [ ] **Step 1: Write the failing tests**

`rust/crates/infrastructure/tests/canonical_xml_tests.rs`:

```rust
#[test]
fn identical_ni_baseline_compares_equal_to_itself() {
    let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"),
        "/../../../fixtures/ni/current-generated/NI-cargaX-master.xml")).unwrap();
    let left = canonicalize(&xml).unwrap();
    let right = canonicalize(&xml).unwrap();
    let report = compare(&left, &right);
    assert!(report.equal);
    assert!(report.differences.is_empty());
}

#[test]
fn attribute_order_and_comments_do_not_create_differences() {
    let a = canonicalize("<r><e b=\"2\" a=\"1\"/><!-- note --></r>").unwrap();
    let b = canonicalize("<r>\n  <e a=\"1\" b=\"2\"/>\n</r>").unwrap();
    assert!(compare(&a, &b).equal);
}

#[test]
fn a_changed_value_reports_one_difference_with_a_path() {
    let a = canonicalize("<r><p><price>100</price></p></r>").unwrap();
    let b = canonicalize("<r><p><price>101</price></p></r>").unwrap();
    let report = compare(&a, &b);
    assert!(!report.equal);
    assert_eq!(report.differences.len(), 1);
    assert_eq!(report.differences[0].kind, DifferenceKind::TextValue);
    assert_eq!(report.differences[0].left, "100");
    assert_eq!(report.differences[0].right, "101");
    assert_eq!(report.differences[0].path, "/r/p/price");
}

#[test]
fn missing_and_extra_elements_are_reported_separately() {
    let a = canonicalize("<r><a/></r>").unwrap();
    let b = canonicalize("<r><a/><b/></r>").unwrap();
    let report = compare(&a, &b);
    assert_eq!(report.differences.len(), 1);
    assert_eq!(report.differences[0].kind, DifferenceKind::ExtraElement);
    assert_eq!(report.differences[0].path, "/r/b");
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-infrastructure --test canonical_xml_tests`
Expected: FAIL — `canonicalize` not found.

- [ ] **Step 3: Implement the canonicalizer and comparison**

Add `quick-xml` with `cargo add quick-xml --manifest-path rust/crates/infrastructure/Cargo.toml` and record the resolved version. Walk the event stream into a tree of `CanonicalNode { name, attributes: BTreeMap<String,String>, children, text }`, then diff the trees depth-first producing `AllowedDifference { path, kind, left, right }` where `path` is the slash-joined element path.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-infrastructure --test canonical_xml_tests`
Expected: PASS

- [ ] **Step 5: Run the full Stage 2 gate battery**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace && cargo build --manifest-path rust/Cargo.toml --release`
Expected: PASS. Record the exact test count in the SDD ledger.

- [ ] **Step 6: Write `docs/audit/2026-12-02-stage2-verification.md`**

Record, against each Stage 2 exit-gate line from the roadmap: no Google credential/network (test evidence), findings carry sheet/row/column/entity/raw value/consequence (test evidence), cancel never creates output (Task 5 test), GenerateAnyway follows the state machine (Task 4 tests), templates open in Excel and pass inspection with a deterministic expected fixture (Task 6 tests plus the manual open), domain and adapter tests pass (counts). List every open blocker, including any Task 2 normalization mismatch.

- [ ] **Step 7: Commit**

```bash
git add rust docs/audit/2026-12-02-stage2-verification.md
git commit -m "feat(rust): add canonical XML comparison and Stage 2 verification"
```
