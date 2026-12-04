# Spike Report — Slint + Material desktop UI

**Status:** throwaway spike, complete, **awaiting user acceptance**.
**Date:** 2026-12-02 · **Branch:** `feat/ni-sheet-staging-merge`
**Location:** `spikes/slint-material-20261202/` — this workspace is disposable. Do not promote it into the production `rust/` workspace until this report is accepted.

---

## 1. Toolchain and dependency versions

| Component | Version | Source |
| --- | --- | --- |
| rustc | 1.100.1 (20ddd0171 2026-11-25) | `rustc --version` |
| cargo | 1.100.1 (3acc79c0c 2026-11-05) | `cargo --version` |
| slint | 1.19.1 | `Cargo.lock` |
| slint-build | 1.19.1 | `Cargo.lock` |
| Material Design for Slint | 1.1.0 (vendored, `material-1.1.0/`) | vendored copy |
| rfd | 0.18.0 | `Cargo.lock` |
| MSVC linker | VS 2022 Build Tools (`VsDevCmd.bat -arch=x64`) | installed for this spike |
| Rust edition | 2024 | `Cargo.toml` |

Bundled assets: Outfit, Work Sans, JetBrains Mono (OFL 1.1), brand SVG `Recurso 14.svg`.

## 2. Commands executed

All commands run through the wrappers in `.superpowers/sdd/2026-12-02-stage1-slint-material-spike/` (they source `VsDevCmd.bat` before Cargo):

```text
task-1-check.cmd      cargo check
task-7-fmt.cmd        cargo fmt
task-7-quality.cmd    cargo fmt --check
                       cargo clippy --all-targets -- -D warnings
                       cargo test
                       cargo build --release
task-7-ui-smoke.ps1   UI Automation smoke run + screenshots
task-7-catalog-probe.ps1  search / detail probe + screenshot
task-7-focus-probe.ps1    Tab focus traversal probe
```

## 3. Observed results

### 3.1 Quality gates — ALL PASS

| Gate | Result |
| --- | --- |
| `cargo fmt --check` | PASS (0 diffs) |
| `cargo clippy --all-targets -- -D warnings` | PASS (0 warnings) |
| `cargo test` | **PASS — 21/21 tests** |
| `cargo build --release` | PASS |

Test breakdown: 3 unit (`platform`, shell assets), 4 `catalog_tests`, 4 `generate_tests`, 5 `merge_tests`, 5 `state_tests`.

### 3.2 Windows process smoke test — PASS

| Item | Value |
| --- | --- |
| Executable | `spikes/slint-material-20261202/target/release/makrozai_catalog_spike.exe` |
| Size | 16,708,608 bytes |
| Alive after 3 s | yes (pid observed), terminated cleanly afterwards |
| Startup panic | none |

### 3.3 UI Automation smoke test — PASS

| Check | Observed |
| --- | --- |
| Window accessible name | `Catalog Studio` |
| Navigate → Catalog | true |
| Navigate → Merge | true |
| Navigate → Generate | true |
| About opens (`Acerca de`) | true |
| About closes (`Cerrar acerca de`) | true |
| Native `.xlsx` picker opens | true (dialog class `#32770`, name `Abrir`) |
| Cancel picker | true — ESC posted to the dialog handle |
| State after cancel | `idle` (`Ningún archivo seleccionado`) — cancel does **not** advance state |
| Tab focus traversal | `Generate → Merge → Catalog → Templates → Deletion → NI`, focused control shows a Material state layer |

### 3.4 Catalog behaviour probe — PASS

| Check | Observed |
| --- | --- |
| Detail panel visible before search | true |
| Typed query `zzzznotfound` → `Sin resultados` | true (keyboard input reaches Slint) |
| Detail hidden when result set is empty | true |
| Detail restored after clearing the query | true |
| Detail follows selected row | `Básico: NI-000001 · Galaxy Phone 1` |
| Deterministic dataset | 2,000 rows (unit-tested) |

### 3.5 Visual checklist (plan Step 4)

| Item | Result | Evidence |
| --- | --- | --- |
| Dark `#250d3a` background, approved text/action colors | PASS | all screenshots |
| Logo, Outfit headings, Work Sans body, JetBrains Mono IDs from bundled assets | PASS | all screenshots |
| AboutSlint opens from the top-level control | PASS | `SPIKE-ABOUT.png` |
| legacy/NI/GT/HN selection and `.xlsx` picker work; cancel does not advance state | PASS | `SPIKE-GENERATE-CANCELLED.png` + §3.3 |
| Validation summary shows cancel / generate-anyway actions | **PARTIAL** — UI states exist, but counts are synthetic; real parsing is Stage 2 | `src/generate.rs`, `ui/generate.slint` |
| 2,000-row catalog scrolls responsively; detail/search work | PASS | `SPIKE-CATALOG.png`, `SPIKE-CATALOG-SEARCH.png` |
| Merge counters and overrides behave as tested | PASS | `merge_tests.rs` (5 tests) + `SPIKE-MERGE.png` |
| Windows reduced-motion makes animations immediate | PASS | `src/platform.rs` reads `SPI_GETCLIENTAREAANIMATION`; every `animate` block sets `enabled: Motion.enabled` (2 unit tests) |
| Keyboard focus remains visible | PASS | §3.3, `SPIKE-FOCUS.png` |
| No normal text below 4.5:1 | PASS (computed) | see §5 |

Screenshots: `SPIKE-ABOUT.png`, `SPIKE-CATALOG.png`, `SPIKE-CATALOG-SEARCH.png`, `SPIKE-FOCUS.png`, `SPIKE-GENERATE-CANCELLED.png`, `SPIKE-MERGE.png`.
`SPIKE-SCREENSHOT.png` is the initial capture taken **before** the palette fix and is kept as evidence of that defect.

## 4. Defects found and fixed during the spike

1. **Material palette was default blue.** `MaterialPalette.schemes.dark.*` now mirrors the brand palette from `MainWindow.init` (Slint globals cannot declare `init`). Fields are camelCase (`onPrimary`, `surfaceContainerHigh`).
2. **Window title** was the template default; now `Catalog Studio`.
3. **Content clipping at 720 px** — the catalog detail panel and About panel were cut off. Fixed with a `ScrollView` wrapping the main content; licenses were moved above the AboutSlint badge so they are visible without scrolling.
4. **About screen carried no license text** — a blocker under the plan's completion gate. Fixed (§5).

## 5. License obligations

Shown on the About screen and shipped with the spike:

| Component | License | Obligation |
| --- | --- | --- |
| Slint 1.19.1 | GPLv3 **or** commercial (SixtyFPS GmbH) | **Blocking decision for production**: GPL forces the app itself to be GPL, or a commercial license must be bought |
| Material Design for Slint 1.1.0 | MIT, © 2026 SixtyFPS GmbH | retain copyright + permission notice (`material-1.1.0/LICENSE.md`) |
| Outfit, Work Sans, JetBrains Mono | SIL OFL 1.1 | license text bundled (`assets/fonts/OFL-*.txt`); no Reserved Font Names modified |
| Brand logo and palette | proprietary (Makrozai) | internal use |

Contrast ratios computed against `#250d3a`: `#fffaca` **16.5:1**, `#eb99ff` **8.8:1**, `#ff8a80` **7.7:1** — all above WCAG AA 4.5:1 for normal text.

## 6. Open blockers and follow-ups

1. **Slint licensing (production decision).** GPLv3 vs commercial must be resolved before the production workspace is created. Not a spike blocker, but a release blocker.
2. **GT is blocked** until real GT source files or an approved canonical XLSX are supplied. NI and HN fixtures are accepted.
3. **Validation summary is synthetic** — `xlsx_filter`, `WorkbookSummary` and the summary counts are placeholder logic. Real workbook inspection belongs to Stage 2.
4. **Virtualized rows are not exposed as UIA list items** (`visible_rows=0`): row selection is mouse-only today. Production needs explicit accessibility roles for catalog rows.
5. **`slint-viewer` / `slint-lsp` are unavailable** in this environment, so `.slint` files were verified through `cargo check`/`clippy` plus real-binary screenshots rather than the live-preview tooling.
6. **Templates and Deletion views are placeholders** (nav targets only) — out of spike scope.

## 7. Verdict

The spike validates its questions: Slint + Material can render the brand identity, dark theme, and bundled fonts natively on Windows; the run-state machine, two-level merge review, virtualized catalog, native file picker, reduced-motion handling, and keyboard focus all behave as specified; quality gates are green.

**Acceptance of this report is the gate that opens Stage 2 production work.**
