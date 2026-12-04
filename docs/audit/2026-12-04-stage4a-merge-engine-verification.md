# Stage 4A verification — NI merge engine and approve-all bundle

**Date:** 2026-12-04 · **Branch:** `feat/ni-sheet-staging-merge`
**Plan:** `docs/superpowers/plans/2026-12-04-stage4a-merge-engine.md` (7 tasks, all complete)
**Scope:** the NI master/sales merge engine, the approve-all bundle with canonical parity against the approved baseline, the merged price books and inventory, and the atomic emitter with the engine decision report. This closes roadmap Stage 4's engine half; the review UI, manual decisions, and pending-state machinery are Stage 4B.

## Exit gate — roadmap `docs/roadmap/2026-12-01-rust-migration-plan.md` Stage 4

| Gate line | Verdict | Evidence |
| --- | --- | --- |
| 1 — exactly two merged importable files; reports are not BM imports | **Met** | Task 4 `the_bundle_contains_only_the_two_importable_files` (`bundle.files == 2`, `bundle.artifacts == 0`, `manifest.outputs == ["NI-<fecha>-master.xml", "NI-<fecha>-sales.xml"]`); Task 6 `the_manifest_separates_outputs_from_reports` — `outputs` holds the two catalog files while `reports` holds `["merge-decision.json"]`, and the emitter writes each list under its own name. |
| 2 — approve-all matches the approved NI merge baseline | **Met (canonical)** | Task 4 `approve_all_master_matches_the_approved_baseline_canonically` and `approve_all_sales_matches_the_approved_baseline_canonically` compare through `canonicalize`/`compare` with `as_repository_text` on both sides. Pre-planning identity (below) proves the input set reproduces the approved files. Parity is canonical, never byte: our serializer differs from ElementTree by design (2-space indent, `UTF-8` declaration, self-closing spacing); byte comparison is reserved for our own determinism (`repeated_merges_are_byte_stable`). |
| 3 — merged price books/inventory update, add, preserve, and keep baseline stock when Sheet stock is empty | **Met** | Task 5's nine synthetic tests (update / equal-preserve / append / baseline-only byte-preserved / headers-untouched / allocation update with timestamp kept / empty-Sheet preserve / new-record clean shape / exhaustive counters) plus `real_fixture_merge_covers_the_sheet_and_preserves_the_rest`, which runs over `fixtures/ni/current-bm/ni-{list-price,sale-price,inventory}-1-12-2026.xml` and the Sheet built in-test from `fixtures/ni/source/source.xlsx`. |
| 4 — entity/attribute decisions, overrides, and pending behavior match expected fixtures | **Deferred to Stage 4B** | Requires the three-level review UI and the manual-decision fixtures, which do not exist yet; Stage 4A ships only the approve-all path, where every change is approved explicitly by the merge itself. |
| 5 — no pending change is silently applied | **Met by construction; full machinery in Stage 4B** | `merge_approve_all` has no pending state: it applies exactly the approve-all decision over the four supplied inputs, so nothing can be silently pending. The per-entity/attribute pending machinery that this gate line also governs arrives with Stage 4B. |
| 6 — decision reports explain every output difference | **Met** | Task 4 `the_decision_report_matches_the_approved_report_values` (`serde_json::to_value(bundle.report) == reporte-staging.json`, value for value); Task 5 `the_report_counts_every_category_of_change_and_they_are_exhaustive` — the six counters partition every baseline record (`actualizados + preservados == baseline`) and equal the clean-only count for `agregados`, for both price books and inventory. |
| 7 — clean generation remains independent and unchanged | **Met** | Full workspace battery below: 178 passed / 0 failed / 2 ignored, including every Stage 3 parity test. The only Stage 3-adjacent change in the stage is the additive `ArtifactManifest.reports` field (`#[serde(default)]`), which no clean output serializes differently because of; `generate_clean` merely passes `reports: vec![]`. |

## Environment-agnostic input contract

A merge consumes exactly what the caller supplies: four explicit catalog paths (`generated_master`, `generated_sales`, `baseline_master`, `baseline_sales`) and, optionally, six explicit artifact paths (`clean_list`, `clean_sale`, `clean_inventory`, `baseline_list`, `baseline_sale`, `baseline_inventory`) — no discovery, no date inference, no automatic search for backups. `<fecha>` (the output label) and `run_id` are explicit parameters, never read from the clock inside content-producing code, so repeated runs are byte-stable. The application layer performs no I/O at all: it reads only through the `XmlReader` port, and `std::fs`/`quick-xml` live in `infrastructure` (Review Focus 8).

## Fixture promotion (flagged decision — approved)

The approve-all parity gate and the report-schema gate cannot run in a fresh clone from git-ignored local files alone, so Task 1 copied three inputs into tracked fixtures (plan §"Fixture decision (flagged for review)", flagged explicitly for review before execution; the plan was approved with this promotion included, and the ledger records it as Task 1's first ruling):

| From (local, git-ignored) | To (tracked) | Size |
| --- | --- | ---: |
| `legacy/backup-ni/backup_25-11-26_master_NI.xml` | `fixtures/ni/merge-baseline/backup_25-11-26_master_NI.xml` | 2.7 MB |
| `legacy/backup-ni/backup_25-11-26_storefront_NI.xml` | `fixtures/ni/merge-baseline/backup_25-11-26_storefront_NI.xml` | 66 KB |
| `salida_ni/verification-20261201-191345/reporte-staging.json` | `fixtures/ni/merge-baseline/reporte-staging.json` | 22 KB |

They are ordinary merge inputs of the same class and size as the XML fixtures the repository already tracks (3.3 MB and 3.1 MB), not a special "staging" concept. `fixtures/ni/merge-baseline/manifest.json` records a sha256 per file hashed from the bytes as they sit in the working tree — the same convention the existing manifests follow. The rejected alternative (keep the files local and mark Task 4's parity tests `#[ignore]`) was **not** taken. `salida_ni/` and `legacy/backup-ni/` remain git-ignored; `legacy/NI/` stays read-only reference.

## Pre-planning identity verification

Recorded in the plan before any code was written:

- Running the reference merge on `fixtures/ni/current-generated/NI-cargaX-{master,sales}.xml` plus `legacy/backup-ni/backup_25-11-26_{master,storefront}_NI.xml` reproduces `fixtures/ni/current-generated/NI-2026-12-01-{master,sales}.xml` with **identical SHA-256** — 3,363,757 bytes (master) and 74,770 bytes (sales), sizes re-confirmed against the tracked files during this stage.
- The same run's report is **value-identical** to the approved `reporte-staging.json`.

This proves the four inputs are complete and correspond exactly to the approved baseline. It does not commit the Rust port to byte equality: the standing project rule is *parity decided by `canonicalize`/`compare`, never byte equality*.

## Parser semantics decisions (`infrastructure/src/xml_read.rs`)

`parse_xml` mirrors ElementTree/expat semantics where the merge depends on them, and diverges from the canonicalizer on purpose:

1. **Text is never trimmed.** The reference compares raw values (`online-flag` at `:148-150`); trimming would invent equality.
2. **Container text is cleared when children exist**, so the serializer emits its own indentation instead of inheriting the input's.
3. **Line endings normalize to `\n` on the literal bytes before unescaping** — expat's order. A literal CR/CRLF becomes LF, while a `&#13;` character reference keeps its CR (it is resolved after normalization); `Event::GeneralRef` results are therefore not normalized, `Text`/`CData` are.
4. **Exactly one root element** is required; zero or several roots are `PARSE_FAILED`.
5. **Mixed content is rejected** (`PARSE_FAILED`) instead of silently dropped: `to_xml_string` writes a node's text *or* its children, so accepting `<a>text<b/></a>` would lose the children on write. Blank text between children is whitespace, not mixed content, and is cleared per decision 2.
6. **Blank text outside the root is tolerated** (a trailing newline after `</catalog>`); non-blank text outside the root is `PARSE_FAILED`, matching expat's junk rule.
7. Attributes are read through `normalized_value` in document order; comments, PIs, declarations, and doctypes are dropped. `XmlFileReader` maps a missing file to `MISSING_INPUT`, other I/O failures to `READ_FAILED`, and parse failures to `PARSE_FAILED`.

## Inventory `allocation-timestamp` decision (Review Focus 9)

When the Sheet provides a stock value and any of the three stock fields would change, the merge sets the baseline record's `allocation`, `ats` (mirrors the allocation), and `perpetual` (`false`) — and **keeps the baseline's `allocation-timestamp` untouched**. The timestamp is baseline metadata imported from Business Manager, not a Sheet value; changing it would rewrite provenance for no import-safety gain. New records (Sheet products absent from the baseline) use the clean record's shape, which never carries a timestamp, consistent with clean generation never fabricating one.

## Manifest `reports` field

`ArtifactManifest` gained `#[serde(default)] pub reports: Vec<String>` so the run record distinguishes Business Manager imports (`outputs`) from auxiliary files — exit-gate line 1 made explicit. Existing manifests still deserialize (the field defaults to empty) and older readers ignore the new key. Construction sites: the clean flow passes `reports: vec![]`; `merge_approve_all` passes `reports: vec!["merge-decision.json"]` from the single shared `DECISION_REPORT_FILE` constant defined in `application/src/merge_bundle.rs` and re-exported at the crate root, which the emitter imports — one name, no drift between what the manifest claims and what the emitter writes. `serde_json` moved from `infrastructure`'s dev-dependencies to its regular dependencies to write the report; **no new external crate entered the workspace**.

## Deferred work

| Deferred item | Owning stage |
| --- | --- |
| Three-level review UI (global / entity / attribute approval with overrides) | Stage 4B |
| Manual decision report, pending-state machinery, and the pending half of exit-gate lines 4-5 | Stage 4B |
| Atomic *manual* merge bundle and wiring the engine into the Merge tab | Stage 4B |
| GT source files (still absent; blocks all GT work) | Stage 6 |
| Generalizing merge and sales deletion to HN and GT | Stage 7 |
| Catalog validation view, background worker, packaging (macOS), CI, legacy governance | Stage 8 |

## Commands and results

Run through the stage's Windows wrapper `.superpowers/sdd/2026-12-04-stage4a-merge-engine/cargo.cmd` (VsDevCmd + `PATH`), from the repository root:

```text
cargo fmt    --manifest-path rust/Cargo.toml --check                        → exit 0
cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings   → exit 0
cargo test   --manifest-path rust/Cargo.toml --workspace                    → exit 0 — 178 passed, 0 failed, 2 ignored
cargo build  --manifest-path rust/Cargo.toml --release                      → exit 0
```

The same battery ran green at every task boundary (Tasks 1-5 without `--release`, Tasks 6-7 with it, per the plan's constraint). The 2 ignored tests are the pre-existing manual template-export helpers in `crates/infrastructure/tests/template_roundtrip_tests.rs` (`export_ni_template_for_manual_open`, `write_expected_template_fixtures`), run on demand with `-- --ignored`; this stage neither touches nor un-ignores them.

Stage 4A added **59 tests** across its six implementation tasks (Task 1: 16, Task 2: 14, Task 3: 9, Task 4: 6, Task 5: 10, Task 6: 4); the workspace now reports **178 passed / 0 failed / 2 ignored**, up from 135 / 0 / 2 at the start of Task 2.

## Commits

| Task | Commit |
| --- | --- |
| 1 — fixtures, XML tree primitives, NI order tables | `0a5ddbe` |
| 2 — master merge and report contracts | `c516fd8` |
| 3 — sales merge | `59e2ba6` |
| 4 — approve-all bundle, reader port, parity, decision report | `748cfa8` |
| 5 — merged price books and inventory | `ab5bc69` |
| 6 — atomic emission of the merged bundle | `508dcb2` |
| 7 — this document | (this commit) |

All commits are pushed to `origin` (`makrozai/catalog-studio`), branch `feat/ni-sheet-staging-merge`.
