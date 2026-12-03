# Stage 4B — Merge review UI and manual decisions: verification

Date: 2026-12-03
Plan: `docs/superpowers/plans/2026-12-03-stage4b-merge-review-ui.md`
Branch: `feat/ni-sheet-staging-merge` → `makrozai/catalog-studio`
Stage 4A predecessor: `docs/audit/2026-12-04-stage4a-merge-engine-verification.md`

## Exit gate (`docs/roadmap/2026-12-01-rust-migration-plan.md:111-119`)

| Gate line | Verdict | Evidence |
| --- | --- | --- |
| 1 — Exactly two merged importable XML files are produced: `NI-<fecha>-master.xml` and `NI-<fecha>-sales.xml`; auxiliary reports are not BM imports. | met (carried forward) | `merge_manual_tests::manual_all_approved_reproduces_approve_all_byte_for_byte` (the manual bundle is the same two-file bundle), `the_decision_record_is_the_only_manual_report_difference` (exactly two files), Stage 4A `the_manifest_separates_outputs_from_reports`. |
| 2 — Approve-all merged master/sales match the approved current NI merge baseline. | met (carried forward) | Stage 4A canonical-parity suite (`merge_parity_tests`), green at every 4B gate; 4B never edited `ni/merge.rs`'s approve-all semantics (the decided variants are the same code with an all-approved journal). |
| 3 — Merged price books/inventory update Sheet-covered values, add new Sheet products, preserve baseline-only records, and preserve baseline stock when the Sheet stock is empty. | met (carried forward + this stage) | Stage 4A suite plus `artifact_merge_tests`' rejected-change counters (`a_rejected_price_update_keeps_the_baseline_amount_and_counts_it_preserved`, `the_artifact_counters_partition_the_output_in_manual_mode`). |
| 4 — Entity and attribute decisions, overrides, and pending behavior match expected fixtures. | **met (this stage)** | `merge_review_tests` (cascade, counters, grouping, filter, record), `merge_manual_tests::a_rejected_change_preserves_the_pre_merge_value_and_the_report_explains_it` (real fixtures), `merge_manual_tests::merge_manual_refuses_unresolved_decisions_with_unresolved`, `merge_state_tests`, and the `ui_shell_tests` view/wiring assertions. Fixture interpretation below. |
| 5 — No pending change is silently applied. | **met (this stage)** | `merge_manual_refuses_unresolved_decisions_with_unresolved` (the `UNRESOLVED` guard runs before any read), `MergeReview::decider()` (anything not explicitly approved resolves to `Rejected`), and `an_unresolved_change_keeps_the_review_incomplete_and_the_counters_honest`. |
| 6 — Decision reports explain every output difference. | met (carried forward + this stage) | Stage 4A report tests; 4B adds report-truth tests (`a_rejected_images_change_keeps_the_clean_images_and_the_report_omits_the_product`, `a_rejected_baseline_only_category_is_not_added_and_its_assignments_are_not_proposed`, `a_rejected_display_name_keeps_the_generated_names`, artifact counter partitions) and the `decisions` record inside `merge-decision.json`. |
| 7 — Clean generation remains independent and unchanged. | met (carried forward) | Full workspace battery, all Stage 3 tests green; `generate_clean.rs` untouched by 4B. |

## Fixture interpretation (roadmap work line 109: "Keep approve-all and manual-variant fixtures separate")

The approve-all fixtures (`fixtures/ni/current-generated/NI-2026-12-01-*`, `merge-baseline/reporte-staging.json`) are untouched and keep byte-for-byte meaning. Manual-variant expectations are pinned as assertions in their own test files (`merge_manual_tests.rs`, `merge_review_tests.rs`, plus the rejection tests appended to the merge/artifact suites) rather than as new multi-megabyte XML fixtures — a manual variant is defined by a decision set, and the decision set lives in the test that asserts it. Cost if tracked fixture files were wanted instead: none of the behavior is less pinned, but there is no standalone `NI-<fecha>-manual-*` file to eyeball.

## What is reviewable and what stays report-only

Reviewable (the merge's applied changes, each keyed by `(entity key, attribute)`):

| Source | Entities | Attributes |
| --- | --- | --- |
| master | product | `images`, `page-attributes`, `classification-category`, `custom-attribute:<id>` |
| sales | category | `display-names`, `page-attributes`, `custom-attribute:<id>`, `category` (baseline-only category) |
| sales | product | `category-assignment:<cid>` |
| list price / sale price | product | `list-price` / `sale-price` (book-specific so one product never shares a key across books) |
| inventory | product | `stock` |

Report-only, never decisionable (unchanged from Stage 4A): `solo_staging`, `solo_generado`, `diferencias_atributos`, `online_flag_distinto`, `refinements_distintos`. A change whose values are identical is auto-approved and unlogged (the replacement still happens, so approve-all ordering stays reference-identical); an added element is always reviewable even when its value is blank.

## Contracts

- **Rejection direction:** a rejected catalog change keeps the **clean** value (the merge edits the clean output); a rejected artifact change keeps the **baseline** value (the merge edits the baseline). "Rejection without a replacement preserves existing values."
- **`UNRESOLVED`:** `merge_manual` refuses before reading anything while any change resolves to pending. The review's decider maps pending/unknown keys to `Rejected`, so nothing undecided can reach the emitter even if a guard were bypassed.
- **Report shape:** `MergeReport.decisions` is `Option<DecisionRecord>` with `skip_serializing_if`, so an approve-all report serializes byte-identically to `reporte-staging.json`; a manual report carries `mode`/`global`/`entities`/`overrides`/`resolved` in the same `merge-decision.json` (one atomic emission, no second file).
- **Inputs:** explicit file paths only — four catalog files always, six artifact files behind the "Incluir precios e inventario" toggle, plus output folder and `<fecha>`. No folder discovery, no date inference.
- **State machine:** `merge_state::transition` (13 legal rows) with retry paths from `Failed`; `Applying` has no cancel because the emitter is atomic.

## Rulings recorded during execution (`.superpowers/sdd/2026-12-03-stage4b-merge-review-ui/progress.md`)

1. **T1** id-less baseline custom attributes are applied unconditionally and never logged (no identity to key a decision on; the XSD requires an id).
2. **T1** the sales custom-attributes container is created lazily on the first approved push, so an all-rejected category keeps the clean shape.
3. **T1** the fallback fixture flags *both* FALLBACK assignments as primary; with the first rejected the second keeps its own flag (the reference's "first flagged primary among applied" rule) — test expectation corrected.
4. **T2** `merge_pricebook_decided` takes the book's `source` label; equal prices/unchanged stock never reach the journal.
5. **T3** overrides live in nested `BTreeMap`s; the two `MergeReport` literal sites were updated inside T3; two parse tests added beyond the plan's six.
6. **T4** the plan's site table gave both price books the attribute `prices`, which collides for one product and breaks the uniqueness contract — the attribute is now book-specific (`list-price`/`sale-price`).
7. **T5** the plan's test prose ("Apply from every other stage → Err") contradicted its own table (`Failed → Apply` is the retry path); the table won and the test was renamed accordingly; `TransitionError::invalid()` became `pub` to share one constructor.
8. **T6** `width: 1fr` is not a Slint unit — fixed widths instead; `show-result` added as a callback because `merge.slint` cannot import `main.slint`'s `Navigation` without a circular import.
9. **T7** Slint only exposes to Rust what `main.slint` re-exports (`export { MergeState, MergeRow } from "merge.slint";`); a stale build-script output required `cargo clean -p catalog-studio`; `show-result` is wired in Rust.

## Deferred items and their owners

| Item | Owner |
| --- | --- |
| Undo/reset of an already-taken decision (re-running the preview resets the review instead) | non-goal of 4B; needs a spec decision if wanted |
| Reviewing report-only differences (`diferencias_atributos`, `online_flag_distinto`, `refinements_distintos`) as overrides | unowned — needs a spec decision (Stage 7 generalizes merge decisions) |
| Folder-based input selection (bundle pickers instead of explicit files) | non-goal of 4B (explicit paths are the contract) |
| Auto-navigation to the Result tab (a "Ver resultado" button switches instead) | non-goal of 4B |
| Truncating long `old`/`proposed` values (serialized image subtrees render in full) | UI polish, unowned |
| Background worker for preview/apply (both run synchronously on the UI thread, like generate) | Stage 8 |
| GT/HN merge review | Stage 6/7 (blocked on real GT inputs) |

## Commands and counts

```
cargo fmt --manifest-path rust/Cargo.toml --check      → exit 0
cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings → exit 0
cargo test --manifest-path rust/Cargo.toml --workspace → 216 passed / 0 failed / 2 ignored
cargo build --manifest-path rust/Cargo.toml --release  → exit 0
```

The 2 ignored tests are the pre-existing manual template-export helpers in `rust/crates/infrastructure/tests/template_roundtrip_tests.rs`. 38 new tests were added in this stage (10 catalog plumbing, 4 artifact plumbing, 8 review model, 6 manual use cases, 5 state machine, 2 view, 3 wiring). Smoke run: `target/release/catalog-studio.exe` starts and stays alive (the merge wiring does not panic in `ui()`).

Stage commits: `8eb493e` (catalog plumbing), `6b76967` (artifact plumbing), `cce90a4` (review model + record), `477f587` (preview/manual use cases), `11d4d2b` (state machine), `e671305` (merge view), `3c8dfdd` (tab wiring).
