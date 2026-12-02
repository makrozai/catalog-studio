# Stage 2 verification — Rust foundation, inspection, and templates

**Date:** 2026-12-02 · **Branch:** `feat/ni-sheet-staging-merge`
**Plan:** `docs/superpowers/plans/2026-12-02-stage2-rust-foundation.md` (7 tasks, all complete)
**Scope:** production `rust/` workspace only. No catalog XML is generated in this stage, by design.

## Toolchain and pinned dependencies

| Component | Version |
| --- | --- |
| rustc / cargo | 1.100.1 |
| edition | 2024 |
| calamine | 0.39.0 |
| rust_xlsxwriter | 0.105.0 |
| quick-xml | 0.42.0 |
| serde / serde_json | 1.0.229 / 1.0.154 |
| MSVC linker | VS 2022 Build Tools (`VsDevCmd.bat -arch=x64`) |

Crate layering: `catalog-domain` ← `catalog-countries` ← `catalog-application` ← `catalog-infrastructure` ← `catalog-studio` (root composition package).

## Exit gate verdicts

### 1. No Google credential or network is required for workbook inspection — PASS

- `rust/Cargo.lock` contains **no** network client crate (`reqwest`, `ureq`, `hyper`, `tokio`, `google-apis`, `gspread` all absent) and no Google SDK.
- `InspectWorkbook::run(reader, spec, path, sink)` performs file I/O only; it takes an explicit path and never reads ambient configuration.
- `git ls-files` reports **0** tracked credential files (`credentials`, `service_account`, `.pem`, `.p12`).

### 2. Findings identify sheet/row/column/entity/raw value/consequence where available — PASS for structure-level, partially for value-level

- `ValidationFinding` carries `country`, `flow`, `location { sheet, row, column }`, `entity`, `raw_value`, `consequence`, `remediation`, plus a stable `code` separate from user-facing text.
- Structure findings populate sheet/column/consequence/remediation and set `row: Some(1)` for header-level column findings. `entity` and `raw_value` remain `None` because Stage 2 only inspects structure; value-level findings (duplicate `ITEM_CODE`, malformed price, missing image) are Stage 3 work and will populate them.
- Codes in use: `TAB_MISSING` (Error), `COLUMN_MISSING` (Error), `HEADER_ROW_MISSING` (Error), `SHEET_EMPTY` (Warning), `TAB_EXTRA` (Info).
- Evidence: `rust/crates/application/tests/structure_tests.rs` (4 tests) and `rust/tests/inspection_tests.rs`.

### 3. Cancel never creates final output; GenerateAnyway follows the intended state machine — PASS

- `transition` is a pure function. `Cancel` is legal **only** from `ValidationReady` → `WorkbookSelected` and returns `INVALID_TRANSITION` from `CountrySelected`, `Inspecting`, `Generating`, and `Completed`.
- `ValidGenerate` and `GenerateAnyway` are accepted only from `ValidationReady`; generation ends only in `Completed` or `Failed`.
- `RunDirectory` has no `Drop` commit: dropping without `commit()` leaves no final path, so a cancelled run produces nothing. `commit()` refuses any final name that is not a single normal path component (`ROOT_ESCAPE`).
- Evidence: `state_tests.rs` (7 tests), `run_dir_tests.rs` (3 tests).

### 4. Each template opens in Excel/LibreOffice, passes inspection, and has a deterministic expected-output fixture — PASS for NI and HN; GT deferred

- **Opens:** the NI template was opened in Microsoft Excel (Office16) through COM with `DisplayAlerts = false`. It opened **without a repair prompt**, reported all four canonical sheet names, and read `ITEM_CODE` / `NI-EQ-0001` / `1000` / `NIO`. `LIST_PRICE` renders left-aligned, confirming the value is written as text, not a number. Evidence screenshot: `.superpowers/sdd/2026-12-02-stage2-rust-foundation/excel-open-check-2.png`.
- **Passes inspection:** `generated_ni_template_passes_structure_inspection` reads the generated file back through `CalamineReader` and asserts `inspect_structure` returns zero error findings, with 2 `CATEGORY_SALES` data rows and 5 `price_master_claroni` columns.
- **Deterministic fixture:** `rust/fixtures/templates/ni.json` and `hn.json` hold the full sheet matrix (headers + cells). `generated_template_matrix_matches_the_committed_expectation` fails if the generated HN matrix drifts. The matrix — not file bytes — is the deterministic contract, because XLSX embeds timestamps.
- **GT:** `template_spec(Gt)` returns `None` and `GenerateCountryTemplate::run(Gt, ...)` returns `COUNTRY_BLOCKED` without creating a file. GT has no real source data; its template belongs to Stage 6. Nothing is fabricated.

### 5. Domain and adapter tests pass — PASS

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, and `cargo build --release` all pass.

| Target | Tests |
| --- | ---: |
| `catalog-domain` unit | 2 |
| `catalog-application` `state_tests` | 7 |
| `catalog-application` `structure_tests` | 4 |
| `catalog-infrastructure` `reader_fixture_tests` | 3 |
| `catalog-infrastructure` `run_dir_tests` | 3 |
| `catalog-infrastructure` `template_roundtrip_tests` | 3 (+2 ignored maintenance) |
| `catalog-infrastructure` `canonical_xml_tests` | 4 |
| `catalog-studio` `inspection_tests` | 1 |
| **Total** | **27 passing, 2 ignored** |

## Parity milestone

`reader_matches_every_displayed_value_in_the_fixture` compares **every cell of all four NI sheets** (93 / 9 / 1,277 / 21 rows) against `fixtures/ni/source/formatted-values.json`, the captured gspread formatted output, and reports **zero mismatches**. `calamine` therefore reproduces Google Sheets' displayed values exactly for the accepted NI fixture, which retires the largest migration risk named in the design (`24` vs `24.0`).

## Canonical XML comparison

`canonicalize` + `compare` produce a `ComparisonReport` with slash-joined paths and typed differences (`TextValue`, `AttributeValue`, `MissingElement`, `ExtraElement`). Attributes are sorted, comments/declarations dropped, whitespace-only text between tags ignored, self-closing and empty elements equivalent. Verified against the real NI baseline (`fixtures/ni/current-generated/NI-cargaX-master.xml`) plus synthetic attribute-order, text-change, and missing/extra cases.

## Open items carried to Stage 3

1. **No XML generation yet** — `GenerateCleanCatalog`, `ExportArtifactBundle`, and the parity CLI (`crates/parity`) belong to Stage 3; comparison currently lives in `catalog-infrastructure`.
2. **Value-level findings** (`entity`, `raw_value`) are structurally supported but not yet produced; Stage 3 adds duplicate-`ITEM_CODE`, price, and image findings.
3. **`RunSpec` and `ImageSettings`** are deferred to Stage 3 with generation; `ArtifactManifest` exists and round-trips.
4. **GT remains blocked** on real source files (`fixtures/gt/STATUS.md`).
5. **No UI** — `rust/src/main.rs` is intentionally absent; the Slint shell is wired in a later stage using the accepted Stage 1 spike.

## Commands run

```text
cargo fmt --manifest-path rust/Cargo.toml --check
cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings
cargo test   --manifest-path rust/Cargo.toml --workspace
cargo build  --manifest-path rust/Cargo.toml --release
```

All executed through `.superpowers/sdd/2026-12-02-stage2-rust-foundation/cargo.cmd`, which sources `VsDevCmd.bat -arch=x64` before Cargo.
