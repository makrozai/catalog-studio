# Native Slint/Material Spike Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prove the riskiest native Slint/Material assumptions with a throwaway branded Windows spike before creating the production Rust workspace.

**Architecture:** Copy the official Slint Material Rust template into an isolated spike directory, add native XLSX file selection with `rfd`, model the approved UI state transitions in Rust, render a 2,000-row virtual catalog and merge-decision controls, and verify brand assets, motion, licensing, tests, and a release binary. No production business logic or Python parity is implemented here.

**Tech Stack:** Stable Rust supporting edition 2024, Slint 1.19, bundled Material Components 1.1.0, `rfd 0.18.0`, Slint native WebView-free renderer, Outfit/Work Sans/JetBrains Mono variable TTFs.

**Specs:**
- `docs/superpowers/specs/2026-12-01-rust-catalog-app-design.md`
- `docs/roadmap/2026-12-01-rust-migration-plan.md` Stage 1
- `odd/tasks/project-audit-rust-migration.md`

## Global Constraints

- This is a throwaway spike. Do not create the production `rust/` workspace or port business logic.
- UI and application state are Rust/Slint; no React, WebView, Python, Google credentials, or BM operations.
- Dark mode is mandatory. Brand colors are exactly `#fffaca`, `#eb99ff`, `#b342e8`, `#5e1d89`, `#250d3a`.
- Typography is Outfit for headings, Work Sans for UI/body, JetBrains Mono for IDs/XML.
- Normal text requires at least 4.5:1 contrast. `#b342e8` is not normal-size text on `#250d3a`.
- Initial platform validation is Windows. macOS packaging is a later Stage 8 task.
- Slint Royalty-free 2.0 requires an accessible AboutSlint screen and preserved notices.
- Reduced motion must be honored through Slint's Windows accessibility behavior.
- Versions are pinned: Slint `1.19`, Material `1.1.0`, `rfd` `0.18.0`.

## Review Focus

1. **Rust toolchain is absent.** Install stable Rust with edition-2024 support and verify `rustc`, `cargo`, and `rustup` before scaffolding.
2. **Material/Slint version mismatch.** Use the official template's pinned versions and compile before adding features.
3. **Variable fonts may not render requested weights.** Bundle exact TTFs, verify family/weight rendering, and record any unsupported weight as a spike blocker.
4. **Native file dialog may block or return no path.** Keep the dialog modal, filter only `.xlsx`, and handle cancellation without changing state.
5. **Large catalog or nested merge controls may freeze the UI.** Use Slint `ListView` virtualization, Rust-owned models, and counters that cannot silently become negative or leave pending changes unresolved.

---

## File structure

### Create

```text
spikes/slint-material-20261202/
  Cargo.toml
  build.rs
  src/
    main.rs
    lib.rs
    state.rs
    catalog.rs
    merge.rs
  ui/
    main.slint
    brand.slint
    generate.slint
    catalog.slint
    merge_review.slint
    about.slint
  assets/
    brand/Recurso 14.svg
    fonts/Outfit.ttf
    fonts/WorkSans.ttf
    fonts/JetBrainsMono.ttf
    fonts/OFL-Outfit.txt
    fonts/OFL-WorkSans.txt
    fonts/OFL-JetBrainsMono.txt
    manifest.json
  tests/
    state_tests.rs
    catalog_tests.rs
    merge_tests.rs
  SPIKE-REPORT.md
```

### Derived from official template

Copy `https://github.com/slint-ui/material-rust-template/archive/refs/heads/master.zip` into a temporary directory, then copy its `material-1.1.0/`, `build.rs`, `src/`, `ui/`, and Cargo configuration into the spike. Remove temporary files after copying. Rename package/library/binary to `makrozai_catalog_spike`, `makrozai_catalog_spike_lib`, and `makrozai_catalog_spike`.

---

## Task 1: Install toolchain and scaffold the official template

**Files:**
- Create: `spikes/slint-material-20261202/` from the official template
- Modify: `spikes/slint-material-20261202/Cargo.toml`
- Test: `cargo check`

**Interfaces:**
- Produces: a compiling Slint 1.19 + Material 1.1.0 desktop template with `MainWindow`.

- [ ] **Step 1: Install stable Rust**

Run:

```powershell
Invoke-WebRequest -Uri https://win.rustup.rs/x86_64 -OutFile "$env:TEMP\rustup-init.exe"
& "$env:TEMP\rustup-init.exe" -y
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
rustc --version
cargo --version
```

Expected: both commands print versions and `rustc` supports edition 2024.

- [ ] **Step 2: Download and copy the official Material template**

Download the master ZIP to `$env:TEMP`, expand it there, and copy only template source/configuration into `spikes/slint-material-20261202/`. Do not copy `.git`. Delete the temporary ZIP/directory afterward.

- [ ] **Step 3: Rename the package and remove non-desktop Android settings**

Set package name/version/edition exactly:

```toml
[package]
name = "makrozai_catalog_spike"
version = "0.1.0"
edition = "2024"
```

Keep `slint = { version = "1.19" }` and `slint-build = { version = "1.19" }`. Remove the Android backend feature and Android package metadata because this spike validates Windows only.

- [ ] **Step 4: Compile the untouched template**

Run: `cargo check`

Expected: PASS with no errors.

- [ ] **Step 5: Commit the scaffold**

```bash
git add spikes/slint-material-20261202
git commit -m "test: scaffold native Slint Material spike"
```

---

## Task 2: Brand assets, fonts, theme, and AboutSlint

**Files:**
- Create: `assets/brand/Recurso 14.svg`, three TTFs, three OFL files, `assets/manifest.json`
- Create: `ui/brand.slint`, `ui/about.slint`
- Modify: `ui/main.slint`, `src/lib.rs`

**Interfaces:**
- Consumes: Task 1 `MainWindow`.
- Produces: `BrandFonts` globals (`heading`, `body`, `mono`) and `BrandColors` globals with the exact approved tokens.
- Produces: accessible `About` action opening the official `AboutSlint` widget.

- [ ] **Step 1: Copy the logo**

Copy `C:\Users\marco\OneDrive\Pictures\makrozai - marca\Recurso 14.svg` to `assets/brand/Recurso 14.svg` without modifying the source.

- [ ] **Step 2: Download fonts and licenses**

Use these exact upstream files:

```text
https://raw.githubusercontent.com/google/fonts/main/ofl/outfit/Outfit%5Bwght%5D.ttf
https://raw.githubusercontent.com/google/fonts/main/ofl/worksans/WorkSans%5Bwght%5D.ttf
https://raw.githubusercontent.com/google/fonts/main/ofl/jetbrainsmono/JetBrainsMono%5Bwght%5D.ttf
https://raw.githubusercontent.com/google/fonts/main/ofl/outfit/OFL.txt
https://raw.githubusercontent.com/google/fonts/main/ofl/worksans/OFL.txt
https://raw.githubusercontent.com/google/fonts/main/ofl/jetbrainsmono/OFL.txt
```

Rename the TTFs to `Outfit.ttf`, `WorkSans.ttf`, and `JetBrainsMono.ttf`. Write SHA-256 values into `assets/manifest.json`.

- [ ] **Step 3: Import fonts and define brand globals**

Import the three TTFs in `ui/brand.slint`. Export `BrandFonts` and `BrandColors`. Use `MaterialWindow` as the root window with `background: BrandColors.background`.

- [ ] **Step 4: Add the AboutSlint screen**

Create `ui/about.slint` containing the official `AboutSlint` widget, accessible from a top-level menu/button. Preserve Slint notices in the distribution.

- [ ] **Step 5: Verify compilation and asset presence**

Run:

```bash
cargo test
cargo check
```

Expected: PASS. A Rust test must assert all three fonts, the logo, and all three OFL files exist and are non-empty.

- [ ] **Step 6: Commit branded shell**

```bash
git add spikes/slint-material-20261202
git commit -m "test: add brand theme fonts and AboutSlint"
```

---

## Task 3: Application state model and navigation

**Files:**
- Create: `src/state.rs`, `tests/state_tests.rs`
- Modify: `src/lib.rs`, `ui/main.slint`

**Interfaces:**
- Produces: `View = Generate | Merge | Catalog | Templates | Deletion`
- Produces: `RunState = Idle | Inspecting | ValidationReady | Generating | Completed | Failed`
- Produces: `RunEvent = StartInspection | InspectionReady | Cancel | ConfirmGenerate | GenerationCompleted | GenerationFailed`
- Produces: `pub fn transition(state: RunState, event: RunEvent) -> Result<RunState, StateError>`
- Produces: `StateError` with stable codes `invalid_transition` and `already_terminal`

- [ ] **Step 1: Write failing state-transition tests**

Assert:

- `Idle + StartInspection -> Inspecting`
- `Inspecting + InspectionReady -> ValidationReady`
- `ValidationReady + Cancel -> Idle`
- `ValidationReady + ConfirmGenerate -> Generating`
- `Generating + GenerationCompleted -> Completed`
- `Generating + GenerationFailed -> Failed`
- `Completed + ConfirmGenerate` returns `StateError::invalid_transition`
- `Failed + Cancel` returns `StateError::already_terminal`

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test state_tests`

Expected: FAIL because `state.rs` or `transition` does not exist.

- [ ] **Step 3: Implement the state model and five-view navigation**

Implement the exact enum/event signatures above. Wire top-level navigation to `View` without adding business logic.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test state_tests`

Expected: PASS, all eight assertions.

- [ ] **Step 5: Commit state model**

```bash
git add spikes/slint-material-20261202/src spikes/slint-material-20261202/tests spikes/slint-material-20261202/ui/main.slint
git commit -m "test: model spike navigation and run states"
```

---

## Task 4: Country selection, native XLSX picker, inspection, and progress

**Files:**
- Create: `ui/generate.slint`, `tests/generate_tests.rs`
- Modify: `Cargo.toml`, `src/lib.rs`, `ui/main.slint`

**Interfaces:**
- Consumes: `transition` from Task 3.
- Produces: `pub fn xlsx_filter() -> (&'static str, &'static [&'static str])` returning `("Excel workbook", &["xlsx"])`.
- Produces: `WorkbookSummary { tabs: usize, products: usize, warnings: usize }`.
- Produces: `pub fn clamp_selected(selected: isize, count: usize) -> usize` returning `0` for empty input and `count - 1` when `selected >= count`.
- Produces: Slint properties `selected_country`, `selected_workbook`, `run_state`, `summary_tabs`, `summary_products`, `summary_warnings`.
- Produces: callbacks `select-workbook`, `cancel-run`, `confirm-run`.

- [ ] **Step 1: Add `rfd = "0.18.0"` and write failing filter/summary tests**

Tests assert the filter name/extensions, `WorkbookSummary` default is zeroed, and a provided summary round-trips its three counts.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test generate_tests`

Expected: FAIL for missing `xlsx_filter` or `WorkbookSummary`.

- [ ] **Step 3: Implement country selection and native file picker**

Use `rfd::FileDialog::new().add_filter(...).pick_file()` on `select-workbook`. Cancellation leaves `selected_workbook` empty and does not advance state. Countries are exactly `NI`, `GT`, `HN`.

- [ ] **Step 4: Implement inspection confirmation and processing states**

Show detected tabs/product/warning summary before confirmation. `cancel-run` returns to idle without creating output. `confirm-run` enters `Generating`; show Material progress indicators with actual stage labels (`Inspecting workbook`, `Validating rows`, `Writing XML`), never fake percentages.

- [ ] **Step 5: Run tests and compile**

Run:

```bash
cargo test generate_tests
cargo test state_tests
cargo check
```

Expected: PASS.

- [ ] **Step 6: Commit generate flow**

```bash
git add spikes/slint-material-20261202
git commit -m "test: add native XLSX selection and inspection flow"
```

---

## Task 5: Virtualized catalog and product detail

**Files:**
- Create: `src/catalog.rs`, `ui/catalog.slint`, `tests/catalog_tests.rs`
- Modify: `src/lib.rs`, `ui/main.slint`

**Interfaces:**
- Produces: Slint struct `CatalogRow { sku: string, name: string, brand: string, category: string, status: string }`
- Produces: `pub fn synthetic_catalog(count: usize) -> VecModel<CatalogRow>`
- Produces: `pub fn filter_catalog(rows: &[CatalogRow], query: &str) -> Vec<CatalogRow>`
- Produces: `MainWindow.catalog: [CatalogRow]` and `MainWindow.selected_row: int`

- [ ] **Step 1: Write failing catalog tests**

Assert:

- `synthetic_catalog(2000).row_count() == 2000`
- SKUs are deterministic: first is `NI-000001`, last is `NI-002000`
- empty query returns all rows
- case-insensitive query `galaxy` filters only matching names
- selected row outside range is clamped to `0..count-1`

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test catalog_tests`

Expected: FAIL for missing catalog module/types.

- [ ] **Step 3: Implement Rust-owned model and Slint ListView**

Generate 2,000 deterministic synthetic rows. Use Material `ListView` so only visible rows render. Provide search input, selected-row property, and a detail panel grouped into basic data, attributes, options, images, prices, and categories using placeholder structured fields.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test catalog_tests`

Expected: PASS.

- [ ] **Step 5: Commit catalog viewer**

```bash
git add spikes/slint-material-20261202
git commit -m "test: add virtualized catalog and detail spike"
```

---

## Task 6: Two-level merge review

**Files:**
- Create: `src/merge.rs`, `ui/merge_review.slint`, `tests/merge_tests.rs`
- Modify: `src/lib.rs`, `ui/main.slint`

**Interfaces:**
- Produces: `MergeDecision = Pending | Approved | Rejected`
- Produces: `MergeChange { entity: String, attribute: String, old_value: String, new_value: String, decision: MergeDecision, overridden: bool }`
- Produces: `pub fn apply_entity_action(changes: &mut [MergeChange], entity: &str, approve: bool)`
- Produces: `pub fn apply_attribute_action(change: &mut MergeChange, approve: bool)`
- Produces: `pub fn counters(changes: &[MergeChange]) -> (usize, usize, usize, usize)` returning pending, approved, rejected, overridden counts.

- [ ] **Step 1: Write failing merge-decision tests**

Assert:

- entity approval changes all child attributes to approved
- a later entity rejection does not overwrite an explicit attribute override
- attribute rejection after entity approval is preserved
- counters sum to total changes
- `pending == 0` is required before final confirmation
- global approval sets every change approved with no overrides

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test merge_tests`

Expected: FAIL for missing merge module.

- [ ] **Step 3: Implement flat hierarchical review UI**

Show entity/attribute rows with old/new values, decision badges, global/entity/attribute approve/reject buttons, override indicators, and pending/approved/rejected counters. Final confirmation is disabled while pending changes exist.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test merge_tests`

Expected: PASS.

- [ ] **Step 5: Commit merge review**

```bash
git add spikes/slint-material-20261202
git commit -m "test: add two-level merge decision spike"
```

---

## Task 7: Motion, Windows smoke test, and spike acceptance report

**Files:**
- Modify: `ui/*.slint`, `SPIKE-REPORT.md`
- No production files.

**Interfaces:**
- Consumes: Tasks 1–6.
- Produces: `SPIKE-REPORT.md` with observed results and blockers.

- [ ] **Step 1: Add short Material-consistent transitions**

Use 200–250ms `animate` transitions for navigation, expansion, confirmation, and progress. Do not animate decorative content continuously.

- [ ] **Step 2: Run quality gates**

Run:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

Expected: all PASS.

- [ ] **Step 3: Smoke-test the Windows binary**

Run the release executable, confirm the process stays alive for at least three seconds, then terminate it. Record the executable path and size.

Expected: process starts and remains alive; no panic on startup.

- [ ] **Step 4: Perform the manual visual checklist**

Confirm and record:

- dark `#250d3a` background and approved text/action colors
- logo, Outfit headings, Work Sans body, JetBrains Mono IDs render from bundled assets
- AboutSlint opens from the top-level menu
- legacy/NI/GT/HN selection and `.xlsx` picker work; cancel does not advance state
- validation summary shows cancel/generate-anyway actions
- 2,000-row catalog scrolls responsively and detail/search work
- merge counters and overrides behave as tested
- Windows reduced-motion setting makes animations immediate
- keyboard focus remains visible and no normal text is below 4.5:1

- [ ] **Step 5: Write the spike report**

Record exact versions (`rustc`, `cargo`, Slint, Material, `rfd`), commands run, observed counts, screenshots if available, license obligations, and every blocker. Mark the spike throwaway.

- [ ] **Step 6: Present the spike for user acceptance**

Do not create the production `rust/` workspace until the user accepts the report and any blockers are resolved.

---

## Completion gate

The spike passes only when all quality gates pass, the Windows process smoke test passes, the manual checklist is documented, and the user accepts `SPIKE-REPORT.md`. Any unsupported font weight, Material incompatibility, frozen catalog, inaccessible navigation, or license obligation not covered by the About screen is a blocker.
