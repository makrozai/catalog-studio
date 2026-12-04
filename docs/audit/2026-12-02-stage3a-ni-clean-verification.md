# Stage 3A verification — NI clean catalog generation

**Date:** 2026-12-02 · **Branch:** `feat/ni-sheet-staging-merge`
**Plan:** `docs/superpowers/plans/2026-12-02-stage3a-ni-clean-catalog.md` (9 tasks, all complete)
**Scope:** NI clean master and sales generation from the canonical workbook. NI price books/inventory, the clean-result UI, staging merge, and GT are **out of scope** (Stage 3B, Stage 4, and GT respectively).

## Toolchain and dependencies added in this stage

| Component | Version |
| --- | --- |
| rustc / cargo | 1.100.1, edition 2024 |
| unicode-normalization | 0.1.26 |
| quick-xml | 0.42.0 (already present) |
| calamine / rust_xlsxwriter | 0.39.0 / 0.105.0 (already present) |

## Exit-gate verdicts (roadmap Stage 3, in-scope lines)

### 1. Exactly two clean catalog XML files — PASS

`clean_bundle_contains_exactly_the_two_required_files` asserts the bundle holds only `NI-cargaX-master.xml` and `NI-cargaX-sales.xml`. No third artifact, no pricebook, no inventory, no report inside the clean bundle.

### 3. Raw master and sales match the approved NI baseline using the XML equivalence contract — PASS

| Artifact | Baseline | Result |
| --- | --- | --- |
| Master | `fixtures/ni/current-generated/NI-cargaX-master.xml` | canonically identical — 174 products on both sides, 14,056 `custom-attribute` elements each |
| Sales | `fixtures/ni/current-generated/NI-cargaX-sales.xml` | canonically identical |

Comparison uses the Stage 2 `canonicalize`/`compare` pair, which ignores indentation, attribute order, comments, and whitespace-only text between tags while comparing element names, attributes, and text exactly.

**Line endings:** the repository stores both baselines with LF; `core.autocrlf` checks them out with CRLF, and `rustc` normalises CRLF inside source literals to LF. Parity therefore compares *repository text*: `as_repository_text()` maps CRLF → LF on both documents before canonicalisation. `git show` confirms the committed master blob contains zero CR bytes.

### 4. Validation findings and output consequences match — PASS

`findings_are_drawn_only_from_the_allowed_clean_set` pins `ALLOWED_CLEAN_CODES`:

`ROW_DUPLICATE_ITEM`, `CATEGORY_ROW_INVALID`, `CATEGORY_PATH_UNMATCHED`, `OPTION_PRICE_MISSING`, `IMAGE_UNVERIFIED`

Any new code fails the test, so an unexpected warning cannot ship unnoticed. Every finding carries country, flow, sheet location, an entity, a consequence, and a remediation; user-facing text is separate from the stable code.

### 5. No staging attribute through the clean path — PASS

`no_staging_attribute_reaches_the_clean_output` lowercases both documents and asserts `staging` never appears. Staging merge is Stage 4.

### 6. Repeated runs produce identical canonical output — PASS

`two_runs_produce_identical_canonical_output` hashes the canonical form of each file from two independent runs and asserts equality. The hash is taken over the canonical document, not the bytes, so indentation or line-ending noise cannot masquerade as drift.

## Additional guarantees

| Check | Result |
| --- | --- |
| GT is reported, never fabricated | `unsupported_country_is_reported_not_fabricated` → `UNSUPPORTED_COUNTRY`, no file created |
| Manifest records run, country, flow, input, both outputs | `manifest_records_both_outputs_and_the_input_path` |
| Manifest serializes for the artifact record | `the_manifest_serializes_for_the_artifact_record` |
| Image conventions (NI has no external URL and no check URL) | `<internal-location base-path="/"/>`, no `<external-location>`, fixed `large`/`medium`/`small` groups |
| Deterministic civil-date timestamps | `civil_from_days` unit tests (epoch = 1970-01-01) |

## Commands run

```text
cargo fmt --manifest-path rust/Cargo.toml --check
cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings
cargo test   --manifest-path rust/Cargo.toml --workspace
cargo build  --manifest-path rust/Cargo.toml --release
```

All through `.superpowers/sdd/2026-12-02-stage3a-ni-clean-catalog/cargo.cmd`, which sources `VsDevCmd.bat -arch=x64`.

## Reference behaviours reproduced (with evidence)

| Behaviour | Reference | Evidence |
| --- | --- | --- |
| Cell cleaning order (pandas NA → `fillna('vacio')` → `\n`→`-` → NFKD/ASCII) | `legacy/NI/ni_core_cabecera_master_sales.py:184-206` | 10 normalization tests |
| pandas default `na_values` (three `N/A` cells in the NI fixture) | `pd.read_csv(dtype=str)` at `:120` | `pandas_na_literals_are_treated_as_missing_before_anything_else` |
| Duplicate `ITEM_CODE` keeps first, sorted warning list | `:123-129` | `rows_tests` |
| Category path derivation | `:132-152` | `rows_tests` |
| Custom attributes: five prefix groups, **prefix-outer/column-inner** | `legacy/NI/ni_core_master_sales.py:633-761` | 8 attribute tests + baseline parity |
| List splitting requires a bullet; bare newlines do not split | `:302` | `a_bare_newline_does_not_split_a_list_item` |
| Always-present `cenDataSheet` HTML | `:351-631` | `embedded_datasheet_matches_the_python_reference` |
| Prices: `formatear_precio`, `666.00` override, `PAYMENT_TERM == '18'` | `:34-46`, `:763-832` | 9 option tests |
| Shared options (5 groups, PRLN 60.00) | `:1058-1084` | `shared_options_match_the_approved_groups_codes_and_prices` |
| Parents then children, images only on parents | `:963-1052` | master parity |
| Sales: two-phase category validation, deduced-branch pruning, five assignment passes | `legacy/NI/ni_core_category_sales.py:196-412` | 7 category tests + sales parity |

## Open items carried to the next stage

1. **Stage 3B** — NI price books and inventory (roadmap work items 4-5, exit-gate line 2) and the clean-result UI (work item 6). Neither is started here.
2. **Stage 4** — staging merge and the two-level merge review.
3. **GT** — still blocked on real source files (`fixtures/gt/STATUS.md`).
4. **`crates/parity` CLI** — not created; canonical comparison lives in `catalog-infrastructure` until a caller needs a binary.
5. **Value-level findings** (`entity`, `raw_value`) exist in the type but only structure/option/category findings are produced so far; price and image value findings arrive with Stage 3B.
6. **No UI shell** — `rust/src/main.rs` is still intentionally absent.

## Test totals

**85 passing, 2 ignored** (the two ignored tests regenerate the NI/HN template expectation files and export a template workbook for a manual Excel check; they are maintenance tools, not part of the suite).
