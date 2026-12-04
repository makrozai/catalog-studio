# Stage 4B - Merge Review UI and Manual Decisions Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let a user inspect every NI staging merge change in a three-level review UI (global / entity / attribute), approve or reject them, and emit an atomic manual bundle whose decision report traces every selection — while approve-all output stays byte-identical to Stage 4A.

**Architecture:** The Stage 4A merge functions gain a decision journal: every application site builds a `ProposedChange`, asks the journal, applies only on approval, and the decision report then describes only what was applied. `merge_preview` runs the same code path with an all-approved journal to collect the changeset; `merge_manual` runs it with a `MergeReview` that resolves attribute > entity > global > pending, refuses to write while anything is pending (`UNRESOLVED`), and stamps the report with a `DecisionRecord`. The application crate stays pure (reader port in, emitter out); `src/lib.rs` wires the new Slint `MergeState` global to `rfd` dialogs exactly like the generate tab, and the atomic emitter writes the bundle.

**Tech Stack:** Rust 1.100.1, edition 2024, Slint 1.19.1 (`export struct` models), Material components, `rfd` 0.18 (`pick_file`/`pick_folder`), existing `XmlNode`/`to_xml_string`, `serde`/`serde_json` (already present). **No Cargo.toml changes and no new external crates.**

**Specs:**
- `docs/superpowers/specs/2026-12-01-rust-catalog-app-design.md` — staging merge flow lines 192-214, merge review UI lines 236-242, approved NI extension lines 38-46, testing and acceptance lines 305-326.
- `docs/roadmap/2026-12-01-rust-migration-plan.md` — Stage 4 goal/work lines 99-109, exit gate lines 111-119 (lines 4-5 owned by this stage).
- `odd/tasks/project-audit-rust-migration.md` decisions L9 and L10 (quoted verbatim below).
- `docs/superpowers/plans/2026-12-04-stage4a-merge-engine.md` and `docs/audit/2026-12-04-stage4a-merge-engine-verification.md` — the engine, contracts, and deferred items this stage completes.

**Audit decisions this plan implements (verbatim):**

- L9: "para todos los paises, una opcion para generar limpio y en base a eso otra opcion para subir data de staging y que haga el merge con la data de staging. en la ui debe notificar que fusionara tipo para aprobar o denegar merges manualmente o todo" — decision: the merge UI presents a preview and supports individual/global approval or rejection before writing final XML; approve-all must reproduce current merge behavior; manual selections need a traceable decision report and intentional output variant.
- L10: "ambos" — decision: review at both entity level (product/category) and nested attribute level; entity actions apply to children with per-attribute overrides, global actions, and visible pending/approved/rejected counters.

**Scope split:** This stage covers the three-level review UI over **all** NI merge changes (master, sales, price book list/sale, inventory), the manual-decision report, the atomic manual bundle (the Stage 4A emitter already provides atomicity), the merge flow state machine, and the Merge-tab wiring. Out of scope: GT/HN merge (Stage 6/7), the catalog validation view, the background worker, packaging and CI (Stage 8), undo/reset of an already-taken decision (non-goal; re-running the preview rebuilds a clean review), reviewing report-only differences as overrides (`diferencias_atributos`, `online_flag_distinto`, `refinements_distintos` stay informational), folder-based input discovery (inputs stay explicit file paths), and auto-navigation to the Result tab (a "Ver resultado" button switches).

**Verified before planning:**
- `emit_merge_bundle(bundle, root, run_id)` writes `root/<run_id>/` atomically and returns the final path (`infrastructure/src/merge_emit.rs:15-45`); the UI's output folder is `root`, `run_id` names the directory.
- Clean output file names use the literal prefix `NI-cargaX` (`generate_clean.rs:15`), but baseline export names are arbitrary (`ni-master-1-12-2026.xml`, `backup_25-11-26_master_NI.xml`), so the merge tab collects explicit file paths rather than resolving folders.
- The reference report lists **every** common sales category in `categorias_con_textos_de_staging` unconditionally (`ni/merge.rs:258-261`); the manual report rule in Task 1 preserves that in approve-all.
- The UI pattern is settled: `rfd::FileDialog` in callbacks, `ModelRc<SharedString>` for lists, source-assertion tests in `rust/tests/ui_shell_tests.rs` (`the_generator_is_invoked_from_exactly_one_callback` is the model for the wiring guards).
- Test fixtures: `fixtures/ni/current-generated/NI-cargaX-{master,sales}.xml` (clean), `fixtures/ni/merge-baseline/backup_25-11-26_{master,storefront}_NI.xml` (baseline), `fixtures/ni/current-generated/NI-2026-12-01-*` (approved approve-all output), `fixtures/ni/current-bm/*` (artifact baseline).

## Global Constraints

- Environment-agnostic: inputs are explicit file paths chosen by the caller; no discovery, no mtime scanning, no date inference. `<fecha>` is an explicit input to the merge, never derived from the clock, so repeated runs stay byte-stable.
- Output contract: exactly two importable XML files `NI-<fecha>-master.xml` and `NI-<fecha>-sales.xml`; `merge-decision.json` and `manifest.json` are auxiliary and never Business Manager imports; merged price book/inventory files ride `manifest.artifacts`.
- Approve-all stays canonical: `merge_approve_all` files, report, and manifest must remain byte-identical to Stage 4A; every task gate re-runs the Stage 4A parity suite.
- No pending change is ever applied: `merge_manual` refuses with `MergeError` code `UNRESOLVED` while any change resolves to pending, and the journal fail-safe maps an unresolved or unknown key to `Rejected` (never silently applied, never invented).
- Rejection preserves the pre-merge value of the document the change edits: catalog changes (master/sales) reject to the clean value; artifact changes (price book/inventory) reject to the baseline value.
- Report-only fields never become decisions: `solo_staging`, `solo_generado`, `diferencias_atributos`, `online_flag_distinto`, and `refinements_distintos` keep their current unconditional report behavior in every mode.
- No `HashMap` iteration may determine any order: rows, change lists, and the decision record use document order, first-appearance order, or `BTreeMap`.
- Layering: `application` stays free of `std::fs` and `quick-xml`; `merge_preview`/`merge_manual` read only through the `XmlReader` port; the UI writes only through `emit_merge_bundle`.
- Fixtures and `legacy/NI/` are read-only. Test paths from a crate use `/../../../fixtures/...`; from the root package `/../fixtures/...`.
- Gates at every task boundary: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`; `cargo build --release` is required from Task 6 on (Tasks 1-5 run the first three).
- Windows builds go through `.superpowers/sdd/2026-12-03-stage4b-merge-review-ui/cargo.cmd`. **Task 1 first creates that directory by copying `cargo.cmd` and `quality.cmd` from `.superpowers/sdd/2026-12-04-stage4a-merge-engine/`** (they are repo-specific, not stage-specific).
- Rust edition 2024: `gen` is a reserved keyword — never use it as an identifier (hit three times in Stage 4A).
- UI copy is Spanish, matching the existing views; Slint callbacks are kebab-case and properties snake_case; visuals use the brand tokens from `brand.slint`.
- Push goes to `makrozai/catalog-studio`, branch `feat/ni-sheet-staging-merge`, Conventional Commits, no AI attribution.

## Review Focus

1. **Threading decisions must not move approve-all by a byte.** Every application site changes shape, so a missed guard silently alters the canonical output. Task 4 pins `manual_all_approved_reproduces_approve_all_byte_for_byte`; every task gate re-runs the Stage 4A parity suite.
2. **A rejection must keep exactly the pre-merge value *and* make the report tell the truth.** If the value is preserved but `imagenes_de_staging` still lists the product, the decision report lies (exit-gate line 6). Task 1 pins `a_rejected_images_change_keeps_the_clean_images_and_the_report_omits_the_product`; Task 2 pins `a_rejected_price_update_keeps_the_baseline_amount_and_counts_it_preserved`.
3. **Cascade order and the unresolved guard.** A misordered cascade applies the wrong decision; a missing guard writes output with pending changes (exit-gate line 5). Task 3 pins `attribute_overrides_beat_entity_decisions_which_beat_the_global_default`; Task 4 pins `merge_manual_refuses_unresolved_decisions_with_unresolved`.
4. **A rejected baseline-only category must not leave dangling assignments.** Assignments are gated by the output's category set, so a rejected category must remove itself from that set. Task 1 pins `a_rejected_baseline_only_category_is_not_added_and_its_assignments_are_not_proposed`.
5. **Change keys must be unique and row order deterministic.** `(entity key, attribute)` is the decision key across four sources; grouping uses two sections in first-appearance order, never a `HashMap`. Task 3 pins `every_change_key_is_unique_and_rows_group_by_first_appearance`.
6. **No-op replacements are not reviewable changes, but blank/absent adds are.** Equal values are auto-approved and unlogged (otherwise the UI shows rows that decide nothing and approve-all parity depends on the reorder still happening); an added element is real even when its value is blank. Task 1 pins `an_identical_update_is_auto_approved_and_not_logged` (master) and `a_blank_attribute_add_is_still_reviewable` (sales — master never copies blank attributes).
7. **The report-only fields stay report-only.** Rejecting everything must not change `diferencias_atributos`/`online_flag_distinto` (the Sheet still wins). Task 1 pins `the_report_only_differences_stay_report_only`.
8. **Nothing reaches the emitter without complete decisions and both output fields.** `can_apply` binds completeness plus non-empty `fecha`/`output_dir`, and the apply handler re-checks before transitioning. Task 4 pins the `UNRESOLVED` refusal; Task 7 pins `the_merger_is_invoked_from_exactly_one_callback` and `the_emitter_is_invoked_from_exactly_one_callback`.
9. **Failure and cancel paths never write and never dead-end.** A failed preview must offer retry or re-select; cancel must return to inputs without applying. Task 5 pins `a_failed_preview_can_retry_or_reselect` and `cancel_returns_to_inputs_without_applying`.

## File structure

### Create

```text
rust/crates/application/src/merge_review.rs          # MergeSource, EntityId, Decision, ProposedChange, DecisionJournal (Task 1); MergeReview, ReviewRow, filters (Task 3)
rust/crates/application/src/merge_state.rs           # MergeStage, MergeEvent, transition (Task 5)
rust/ui/merge.slint                                  # MergeRow struct, MergeState global, MergeReviewFlow (Task 6)
rust/crates/application/tests/merge_review_tests.rs  # review bookkeeping (Task 3)
rust/crates/application/tests/merge_state_tests.rs   # state machine (Task 5)
rust/tests/merge_manual_tests.rs                     # preview, manual merge, decision record (Task 4)
docs/audit/2026-12-03-stage4b-merge-review-ui-verification.md  # Task 8
```

### Modify

- `rust/crates/application/src/ni/merge.rs` — decided variants of `merge_master`/`merge_sales`, journal at every application site, `agregar` takes the journal (Task 1).
- `rust/crates/application/src/ni/artifact_merge.rs` — decided variants of `merge_pricebook`/`merge_inventory` (Task 2).
- `rust/crates/application/src/merge_bundle.rs` — private `run_merges`, `merge_preview`, `merge_manual`, `merge_approve_all` delegates (Task 4).
- `rust/crates/domain/src/merge_report.rs` — `DecisionRecord` and friends plus `MergeReport.decisions` (Task 3).
- `rust/crates/application/src/lib.rs` — module wiring and re-exports (Tasks 1, 3, 4, 5).
- `rust/tests/merge_master_tests.rs`, `rust/tests/merge_sales_tests.rs`, `rust/tests/artifact_merge_tests.rs` — plumbing tests (Tasks 1, 2).
- `rust/ui/main.slint` — host `MergeReviewFlow` at line ~215 (Task 6); `rust/ui/result.slint` — heading by flow (Task 6).
- `rust/tests/ui_shell_tests.rs` — view and wiring source tests (Tasks 6, 7).
- `rust/src/lib.rs` — `FlowState` merge fields, `register_merge_callbacks`, row mapping, `push_merge_result` (Task 7).

---

## Task Right-Sizing note

Eight tasks. Tasks 1-2 thread decisions through the four merge engines (one test cycle each, parity re-proved by the existing suites). Task 3 builds the review bookkeeping as pure logic. Task 4 delivers the two new use cases and the decision record end to end. Task 5 is the flow machine. Task 6 is the declarative view, Task 7 the wiring, Task 8 the exit-gate evidence and push. Each task is independently testable and reviewable.

---

### Task 1: Decision journal and catalog merge plumbing

**Files:**
- Create: `rust/crates/application/src/merge_review.rs`
- Modify: `rust/crates/application/src/ni/merge.rs`, `rust/crates/application/src/lib.rs`, `rust/tests/merge_master_tests.rs`, `rust/tests/merge_sales_tests.rs`
- Test: `rust/tests/merge_master_tests.rs`, `rust/tests/merge_sales_tests.rs`

**Interfaces:**
- Consumes: `XmlNode`, `MasterReport`, `SalesReport`, `ORDEN_PRODUCTO`/`ORDEN_CATEGORIA` (Stage 4A).
- Produces (all `pub` in `catalog_application::merge_review`, re-exported at the application root):

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MergeSource { Master, Sales, PricebookList, PricebookSale, Inventory }
impl MergeSource { pub fn as_str(self) -> &'static str }   // "master" | "sales" | "list-price" | "sale-price" | "inventory"

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum EntityId { Product(String), Category(String) }
impl EntityId { pub fn key(&self) -> String }              // "product:<id>" | "category:<id>"

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision { Approved, Rejected }
impl Decision { pub fn parse(value: &str) -> Option<Decision> }  // "approved" | "rejected", else None

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposedChange {
    pub source: MergeSource,
    pub entity: EntityId,
    pub attribute: String,      // unique within the entity, see the site table
    pub kind: &'static str,     // "added" when the target is absent pre-merge, else "updated"
    pub old: String,            // value kept when rejected
    pub proposed: String,       // value kept when approved
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoggedChange { pub change: ProposedChange, pub decision: Decision }

pub struct DecisionJournal<'a> { /* private: the decider + entries */ }
impl<'a> DecisionJournal<'a> {
    pub fn new(decide: &'a mut dyn FnMut(&ProposedChange) -> Decision) -> Self;
    /// Asks the decider and records the outcome. An `updated` change whose
    /// `old == proposed` is a no-op: auto-approved and NOT logged (the
    /// replacement still happens, so approve-all ordering stays reference-
    /// identical). An `added` change is always real, even when blank.
    pub fn ask(&mut self, change: ProposedChange) -> Decision;
    pub fn into_entries(self) -> Vec<LoggedChange>;
}
```

- `ni/merge.rs` gains:

```rust
pub fn merge_master_decided(generated: &XmlNode, baseline: &XmlNode,
    journal: &mut DecisionJournal<'_>) -> (XmlNode, MasterReport);
pub fn merge_sales_decided(generated: &XmlNode, baseline: &XmlNode, merged_master: &XmlNode,
    journal: &mut DecisionJournal<'_>) -> (XmlNode, SalesReport);
// merge_master(generated, baseline) and merge_sales(generated, baseline, merged_master)
// keep their exact current signatures and become thin wrappers that run the
// decided variant with an all-approved journal and drop the entries.
```

**Application sites** (each builds the change, calls `journal.ask`, applies and reports only on `Approved`):

| Site (`ni/merge.rs`) | Entity | Attribute | Kind | `old` | `proposed` |
| --- | --- | --- | --- | --- | --- |
| master images `:62-67` | `Product(pid)` | `images` | updated/added by presence | `to_xml_string` of the clean node, `""` if absent | `to_xml_string` of the baseline node |
| master SEO `:70-75` | `Product(pid)` | `page-attributes` | same | same | same |
| master classification `:79-84` | `Product(pid)` | `classification-category` | updated/added | clean text | baseline text |
| master copied attributes `:87-93` (`completar_atributos` gains the journal) | `Product(pid)` | `custom-attribute:<id>` | `added` | `""` | `texto_attr` of the baseline attribute |
| sales display-names `:188-201` | `Category(cid)` | `display-names` | updated/added | serialized clean nodes joined with `"\n"`, `""` if none | serialized baseline nodes joined with `"\n"` |
| sales SEO `:205-211` | `Category(cid)` | `page-attributes` | updated/added | as master | as master |
| sales custom attributes `:213-256` | `Category(cid)` | `custom-attribute:<id>` | `added` when the clean category lacks the id, else `updated` | `texto_attr` of the clean attribute, `""` if absent | `texto_attr` of the baseline attribute |
| baseline-only category `:266-281` | `Category(cid)` | `category` | `added` | `""` | `to_xml_string` of the baseline category node |
| assignment (`agregar` at `:314`, `:341`, `:381`) | `Product(pid)` | `category-assignment:<cid>` | `added` | `""` | the `cid` |

Rendering rule: a node replaced as a unit serializes with `to_xml_string(&XmlDocument { declaration: false, root: node.clone() })`; multiple sibling nodes join with `"\n"`; scalar values are the raw text/`texto_attr`.

Report effects (approve-all must be unchanged, manual must tell the truth):

- Master: a rejected site drops its pid from `imagenes_de_staging` / `seo_de_staging` / `classification_de_staging`, and a rejected copied attribute drops its pid from `atributos_de_staging[attr]` (the key disappears when its list would be empty — `entry` is only created on push).
- Sales display/SEO/custom attributes: the category joins `categorias_con_textos_de_staging` when it had **no** reviewable text change (approve-all parity for the degenerate case) **or** when at least one of its text changes was applied; if all of its changes exist and all are rejected, the category is not listed.
- Baseline-only categories: a rejected category is not inserted, is not listed in `categorias_de_staging`, **and is removed from `categorias`** (the output's category set built at `:152`), so steps 3-5 (`agregar`'s membership check at `:422`, the brand gate at `:374`) never propose an assignment to a missing category, and step 4's gate on `categorias_de_staging` already excludes it.
- `agregar` gains the journal: it pre-checks its own condition (pair not present, category in the output set), asks, inserts and returns `true` only when approved; a rejection returns `false`, so `fallback_staging`, `asignaciones_de_staging`, and `marcas` (derived from the applied `asignaciones` set) stay honest, and `con_primaria` only records applied primaries.
- Report-only: `solo_staging`, `solo_generado`, `diferencias_atributos`, `online_flag_distinto`, `refinements_distintos` are computed exactly as today, with no journal call.

- [ ] **Step 1: Write the failing tests**

Append to `rust/tests/merge_master_tests.rs`, reusing the file's in-memory `GEN_MASTER`/`STG_MASTER` strings:

```rust
#[test]
fn all_approved_decisions_reproduce_the_current_master_output() {
    /* merge_master(...) vs merge_master_decided(..., all-approved journal):
       identical tree (to_xml_string) and identical MasterReport */
}
#[test]
fn a_rejected_images_change_keeps_the_clean_images_and_the_report_omits_the_product() {
    /* baseline images differ from clean: reject -> output keeps the clean
       <images>, report.imagenes_de_staging lacks the pid,
       journal entry decision == Rejected */
}
#[test]
fn a_rejected_copied_attribute_leaves_the_product_without_it() {
    /* baseline-only custom attribute, rejected -> no custom-attribute element,
       atributos_de_staging lacks the pid */
}
#[test]
fn an_identical_update_is_auto_approved_and_not_logged() {
    /* classification text identical on both sides -> no journal entry (the
       replacement still happens, so approve-all bytes do not move) */
}
#[test]
fn the_report_only_differences_stay_report_only() {
    /* diferencias_atributos and online_flag_distinto are identical whether
       every decision is Approved or every decision is Rejected */
}
```

Append to `rust/tests/merge_sales_tests.rs`:

```rust
#[test]
fn all_approved_decisions_reproduce_the_current_sales_output() { /* as master */ }
#[test]
fn a_rejected_display_name_keeps_the_generated_names() {
    /* reject display-names for a common category -> generated names survive
       and the category is not listed in categorias_con_textos_de_staging
       when it had no other applied text change */
}
#[test]
fn a_rejected_baseline_only_category_is_not_added_and_its_assignments_are_not_proposed() {
    /* reject the category -> absent from the tree and from
       categorias_de_staging; a baseline assignment to it is not proposed,
       so no <category-assignment> references a missing category */
}
#[test]
fn a_rejected_assignment_leaves_the_product_unassigned_and_the_report_silent() {
    /* reject one fallback assignment -> no element, no fallback_staging entry;
       the product's other approved assignments still apply */
}
#[test]
fn a_blank_attribute_add_is_still_reviewable() {
    /* baseline custom attribute absent from the clean category with a blank
       value: kind "added" -> logged and rejectable (master never copies blank
       attributes, so this case exists only on the sales side) */
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml --test merge_master_tests`
Expected: FAIL — unresolved import `catalog_application::merge_review` (expected compile failure).

- [ ] **Step 3: Implement the journal and the decided merge variants**

Create `merge_review.rs` with the types above; add `pub mod merge_review;` and the re-exports to `application/src/lib.rs`; add `merge_master_decided`/`merge_sales_decided` by moving the current bodies behind `journal.ask` at each site, and make `merge_master`/`merge_sales` thin all-approved wrappers. Give `completar_atributos` and `agregar` the journal parameter. Apply the report rules in the table above; no report-only site gets a journal call.

- [ ] **Step 4: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml --test merge_master_tests && $cargo test --manifest-path rust/Cargo.toml --test merge_sales_tests`
Expected: PASS (old and new tests).

- [ ] **Step 5: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS — the Stage 4A parity suite is the approve-all proof.

```bash
git add rust docs/superpowers/plans/2026-12-03-stage4b-merge-review-ui.md
git commit -m "feat(rust): thread merge decisions through the catalog merge"
```

---

### Task 2: Artifact merge plumbing

**Files:**
- Modify: `rust/crates/application/src/ni/artifact_merge.rs`, `rust/tests/artifact_merge_tests.rs`
- Test: `rust/tests/artifact_merge_tests.rs`

**Interfaces:**
- Consumes: Task 1's `DecisionJournal`, `MergeSource`, `ProposedChange`, `EntityId`, `Decision`.
- Produces:

```rust
pub fn merge_pricebook_decided(clean: &XmlNode, baseline: &XmlNode, source: MergeSource,
    journal: &mut DecisionJournal<'_>) -> (XmlNode, PricebookCounts);
pub fn merge_inventory_decided(clean: &XmlNode, baseline: &XmlNode,
    journal: &mut DecisionJournal<'_>) -> (XmlNode, InventoryCounts);
// merge_pricebook(clean, baseline) and merge_inventory(clean, baseline) keep their
// current signatures as all-approved wrappers (used by the existing test suites).
// `source` is PricebookList for the list book and PricebookSale for the sale book.
```

**Application sites:**

| Site | Entity | Attribute | Kind | `old` | `proposed` |
| --- | --- | --- | --- | --- | --- |
| price book update `:87-103` | `Product(pid)` | `prices` | `updated` | baseline `amounts_of` rendered `"<quantity>=<text>"` joined with `"\n"` | clean `amounts_of` rendered the same |
| price book add `:105-110` | `Product(pid)` | `prices` | `added` | `""` | clean `amounts_of` rendered the same |
| inventory update `:165-179` | `Product(pid)` | `stock` | `updated` | `"allocation=<v>; ats=<v>; perpetual=<v>"` from the baseline record (`<none>` for an absent child) | the same rendering of the post-state the Sheet proposes (`allocation=<v>; ats=<v>; perpetual=false`) |
| inventory add `:182-187` | `Product(pid)` | `stock` | `added` | `""` | the clean record's three stock values rendered the same |

Counters stay exhaustive against the **output**: a rejected update counts as `preservados` (the baseline value survives), a rejected add is not appended and not counted, so `actualizados + preservados` still partitions the baseline records and `agregados` counts applied additions (in approve-all this is exactly today's meaning). Only `PricebookList`/`PricebookSale`/`Inventory` are valid `source` values here; the wrappers pass `PricebookList` and drop the entries.

- [ ] **Step 1: Write the failing tests**

Append to `rust/tests/artifact_merge_tests.rs`, reusing the file's synthetic documents:

```rust
#[test]
fn all_approved_decisions_reproduce_the_current_artifact_output() {
    /* merge_pricebook/merge_inventory vs the decided variants with an
       all-approved journal: identical trees and identical counts */
}
#[test]
fn a_rejected_price_update_keeps_the_baseline_amount_and_counts_it_preserved() {
    /* reject -> baseline <amount> survives, precios_actualizados not
       incremented, precios_preservados +1, the journal entry is Rejected */
}
#[test]
fn a_rejected_inventory_add_keeps_the_output_free_of_the_record() {
    /* clean-only product, rejected -> no <record>, stock_agregados unchanged */
}
#[test]
fn the_artifact_counters_partition_the_output_in_manual_mode() {
    /* a mix of approved/rejected updates and adds: actualizados+preservados
       == baseline record count, agregados == applied adds */
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml --test artifact_merge_tests`
Expected: FAIL — the decided variants do not exist.

- [ ] **Step 3: Implement the decided artifact merges**

Move the current bodies behind `journal.ask` at the four sites; wrappers stay thin and all-approved. No other behavior changes.

- [ ] **Step 4: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml --test artifact_merge_tests`
Expected: PASS.

- [ ] **Step 5: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): thread merge decisions through the artifact merge"
```

---

### Task 3: The merge review bookkeeping and the decision record

**Files:**
- Create: `rust/crates/application/tests/merge_review_tests.rs`
- Modify: `rust/crates/application/src/merge_review.rs`, `rust/crates/domain/src/merge_report.rs`, `rust/crates/application/src/lib.rs`, `rust/crates/application/src/merge_bundle.rs:222`, `rust/tests/merge_bundle_tests.rs:20`
- Test: `rust/crates/application/tests/merge_review_tests.rs`

**Interfaces:**
- Consumes: Task 1's `ProposedChange`, `Decision`, `EntityId`, `MergeSource`.
- Produces — `merge_review.rs` additions:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectiveState { Pending, Approved, Rejected }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReviewCounts { pub pending: usize, pub approved: usize, pub rejected: usize }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewFilter { All, Pending, Approved, Rejected }
impl ReviewFilter { pub fn parse(value: &str) -> Self }   // "all"|"pending"|"approved"|"rejected", unknown -> All

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewRow {
    pub kind: &'static str,     // "entity" | "attribute"
    pub entity: String,         // bare display id
    pub entity_key: String,     // "product:<id>" | "category:<id>"
    pub attribute: String,      // "" on entity rows
    pub source: String,         // MergeSource::as_str(), "" on entity rows
    pub change_kind: String,    // "added" | "updated" from ProposedChange.kind, "" on entity rows
    pub old: String,
    pub proposed: String,
    pub decision: String,       // "pending"|"approved"|"rejected"; entity rows may also be "mixed"
    pub is_override: bool,      // attribute rows carrying an explicit decision
}

pub struct MergeReview { /* private: changes, global, entity map, override map */ }
impl MergeReview {
    pub fn new(changes: Vec<ProposedChange>) -> Self;      // everything pending
    pub fn set_global(&mut self, decision: Decision);
    pub fn set_entity(&mut self, entity_key: &str, decision: Decision);
    pub fn set_attribute(&mut self, entity_key: &str, attribute: &str, decision: Decision);
    pub fn effective(&self, change: &ProposedChange) -> EffectiveState;
    pub fn counts(&self) -> ReviewCounts;                  // over every change, unfiltered
    pub fn is_complete(&self) -> bool;                     // no change resolves to Pending
    pub fn decider(&self) -> impl FnMut(&ProposedChange) -> Decision + '_;
    pub fn record(&self) -> DecisionRecord;                // domain type, Task 3 below
    pub fn rows(&self, filter: ReviewFilter) -> Vec<ReviewRow>;
}
```

Resolution order: explicit attribute override > explicit entity decision > global default > `Pending`. The maps are `BTreeMap` keyed by `entity_key` (and `(entity_key, attribute)`), so `record()` lists them in key order; `resolved` follows the changes' preview order. Entity rows: `decision` is the explicit entity decision when set, otherwise the aggregate of the children's effective states (`"approved"`/`"rejected"`/`"pending"` when unanimous, `"mixed"` otherwise). `rows()` emits all product entities first and then all category entities, each in first-appearance order, each followed by its attribute rows in preview order; a filter keeps attribute rows whose effective state matches and keeps an entity row when at least one child survives. `decider()` maps `Approved => Approved` and everything else (including `Pending` and unknown keys) to `Rejected` — the fail-safe that makes "never silently applied" structural.

- Produces — `domain/merge_report.rs` additions:

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionRecord {
    pub mode: String,                        // "manual"
    pub global: String,                      // "pending" | "approved" | "rejected"
    pub entities: Vec<EntityDecision>,       // explicit selections, key order
    pub overrides: Vec<AttributeDecision>,   // explicit selections, key order
    pub resolved: Vec<ResolvedChange>,       // every change in preview order
}
pub struct EntityDecision   { pub entity: String, pub action: String }
pub struct AttributeDecision{ pub entity: String, pub attribute: String, pub action: String }
pub struct ResolvedChange   { pub entity: String, pub attribute: String, pub decision: String }
// MergeReport gains:
#[serde(default, skip_serializing_if = "Option::is_none")]
pub decisions: Option<DecisionRecord>,
```

The `skip_serializing_if` keeps an approve-all report byte-identical to `reporte-staging.json` (the Stage 4A fixture test), while a manual report carries the record under the same `merge-decision.json` file — one atomic report, no second file.

- [ ] **Step 1: Write the failing tests**

Create `rust/crates/application/tests/merge_review_tests.rs` (construct `ProposedChange`s in memory; no fixtures):

```rust
#[test]
fn attribute_overrides_beat_entity_decisions_which_beat_the_global_default() {
    /* global Approved + entity Rejected + one attribute Approved ->
       effective() returns Rejected for the entity's other changes and
       Approved for the overridden one; no global set -> Pending */
}
#[test]
fn an_unresolved_change_keeps_the_review_incomplete_and_the_counters_honest() {
    /* one Pending -> is_complete() false, counts().pending == 1; resolve it
       -> true, pending 0, approved 1 */
}
#[test]
fn every_change_key_is_unique_and_rows_group_by_first_appearance() {
    /* changes interleaved across master/sales/pricebook: two sections, product
       entities first then category entities, first-appearance order, each
       entity's attribute rows contiguous and in preview order; assert
       (entity_key, attribute) uniqueness across the whole set */
}
#[test]
fn entity_rows_aggregate_their_children_and_mark_mixed_states() {
    /* all approved -> "approved"; half/half -> "mixed"; an explicit entity
       decision wins the badge; attribute rows report is_override true only
       when explicitly set */
}
#[test]
fn the_record_lists_explicit_selections_and_every_resolution_in_order() {
    /* record(): mode "manual", global string, entities/overrides only for
       explicit selections in key order, resolved covers every change in
       preview order with its effective decision */
}
#[test]
fn filter_narrows_attribute_rows_and_keeps_entities_with_visible_children() {
    /* Pending filter hides approved attribute rows but keeps an entity row
       that still has a pending child; All restores everything */
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml -p catalog-application --test merge_review_tests`
Expected: FAIL — `MergeReview` does not exist.

- [ ] **Step 3: Implement the review and the record types**

Add the review types and `MergeReview` to `merge_review.rs` (BTreeMap storage, cascade as specified), the record types to `merge_report.rs` with the new defaulted `MergeReport.decisions` field, and the re-exports to `application/src/lib.rs`. The added field breaks struct literals, so update the two existing construction sites in the same task — `merge_bundle.rs:222` and `rust/tests/merge_bundle_tests.rs:20` — with `decisions: None`; only Task 4's manual path ever sets `Some`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml -p catalog-application --test merge_review_tests`
Expected: PASS.

- [ ] **Step 5: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS — the Stage 4A report-fixture test still passes (the new key is skipped when `None`).

```bash
git add rust
git commit -m "feat(rust): add the merge review model and decision record"
```

---

### Task 4: Preview, manual merge, and the atomic manual bundle

**Files:**
- Create: `rust/tests/merge_manual_tests.rs`
- Modify: `rust/crates/application/src/merge_bundle.rs`, `rust/crates/application/src/lib.rs`
- Test: `rust/tests/merge_manual_tests.rs`

**Interfaces:**
- Consumes: Tasks 1-3 (`*_decided`, `DecisionJournal`, `MergeReview`), the `XmlReader` port, `MergeInputs`/`MergeBundle`/`MergeError` (Stage 4A).
- Produces (`merge_bundle.rs`, re-exported at the application root):

```rust
pub fn merge_preview(reader: &dyn XmlReader, inputs: &MergeInputs)
    -> Result<Vec<ProposedChange>, MergeError>;
pub fn merge_manual(reader: &dyn XmlReader, inputs: &MergeInputs, fecha: &str, run_id: &str,
    review: &MergeReview) -> Result<MergeBundle, MergeError>;
// merge_approve_all keeps its exact signature and now delegates to the same
// private core with an all-approved journal and decisions: None.
```

Internals: a private `run_merges(reader, inputs, journal) -> Result<MergedTrees, MergeError>` performs the reads and the four decided merges (one shared implementation for preview, approve-all, and manual); `merge_preview` returns `journal.into_entries()` mapped to their changes and never serializes; `merge_manual` returns `MergeError::new("UNRESOLVED", ...)` when `!review.is_complete()` **before** reading anything, then runs `run_merges` with `review.decider()` and builds the bundle with `report.decisions = Some(review.record())`. `merge_approve_all` runs the same core with `decisions = None`, so its report keeps the exact Stage 4A shape.

- [ ] **Step 1: Write the failing tests**

Create `rust/tests/merge_manual_tests.rs` with the Stage 4A fixture paths (`current-generated/NI-cargaX-*`, `merge-baseline/backup_25-11-26_*`, `current-bm/*` for artifacts) and `XmlFileReader`:

```rust
#[test]
fn manual_all_approved_reproduces_approve_all_byte_for_byte() {
    /* same inputs + fecha + run_id: merge_approve_all vs merge_manual with a
       global-Approved review -> identical XML file bytes; reports equal after
       removing the manual record's `decisions` key; manifests equal on every
       field except created_at (iso_utc_now differs between the two runs) */
}
#[test]
fn a_rejected_change_preserves_the_pre_merge_value_and_the_report_explains_it() {
    /* reject the first images change found by merge_preview -> the master XML
       keeps the clean <images> for that product, imagenes_de_staging omits the
       pid, decisions.resolved lists it as "rejected" */
}
#[test]
fn merge_manual_refuses_unresolved_decisions_with_unresolved() {
    /* a review with one Pending change -> Err with code "UNRESOLVED";
       nothing else runs (no reader error for otherwise-valid inputs) */
}
#[test]
fn the_decision_record_is_the_only_manual_report_difference() {
    /* approve-all report has no `decisions` key; manual report has exactly
       mode/global/entities/overrides/resolved with the pinned field names */
}
#[test]
fn merge_preview_lists_the_changes_in_document_order_and_is_repeatable() {
    /* two preview runs over the same inputs -> identical Vec<ProposedChange>
       (order and content); the four sources appear, entities unique-keyed */
}
#[test]
fn merge_preview_reports_missing_inputs() {
    /* a nonexistent clean master path -> Err code "MISSING_INPUT" */
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml --test merge_manual_tests`
Expected: FAIL — `merge_preview`/`merge_manual` do not exist.

- [ ] **Step 3: Implement the preview and manual use cases**

Extract `run_merges` from the current `merge_approve_all` body, add `merge_preview` and `merge_manual` as specified, and keep `merge_approve_all`'s public signature and output unchanged. Re-export the two new functions from `application/src/lib.rs`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml --test merge_manual_tests`
Expected: PASS.

- [ ] **Step 5: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS — this gate is the approve-all byte-identity proof alongside the Stage 4A parity suite.

```bash
git add rust
git commit -m "feat(rust): add the preview and manual merge use cases"
```

---

### Task 5: The merge flow state machine

**Files:**
- Create: `rust/crates/application/src/merge_state.rs`, `rust/crates/application/tests/merge_state_tests.rs`
- Modify: `rust/crates/application/src/lib.rs`
- Test: `rust/crates/application/tests/merge_state_tests.rs`

**Interfaces:**
- Consumes: `inspection_state::TransitionError` (reused as-is — same `INVALID_TRANSITION` contract).
- Produces:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeStage { InputsSelected, Inspecting, PreviewReady, Applying, Completed, Failed }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeEvent {
    SelectInputs, StartInspection, InspectionFinished, InspectionFailed,
    Apply, ApplySucceeded, ApplyFailed, Cancel,
}

pub fn transition(stage: MergeStage, event: MergeEvent) -> Result<MergeStage, TransitionError>;
```

Transition table (everything else is `Err(TransitionError::invalid())`):

| From | Event | To |
| --- | --- | --- |
| `InputsSelected` | `SelectInputs` | `InputsSelected` |
| `InputsSelected` | `StartInspection` | `Inspecting` |
| `Inspecting` | `InspectionFinished` | `PreviewReady` |
| `Inspecting` | `InspectionFailed` | `Failed` |
| `PreviewReady` | `SelectInputs` | `InputsSelected` |
| `PreviewReady` | `Apply` | `Applying` |
| `PreviewReady` | `Cancel` | `InputsSelected` |
| `Applying` | `ApplySucceeded` | `Completed` |
| `Applying` | `ApplyFailed` | `Failed` |
| `Completed` | `SelectInputs` | `InputsSelected` |
| `Failed` | `SelectInputs` | `InputsSelected` |
| `Failed` | `StartInspection` | `Inspecting` |
| `Failed` | `Apply` | `Applying` |

Decisions (global/entity/attribute) do not transition stages — they mutate the `MergeReview` and are only offered by the UI while the stage is `PreviewReady`. Completeness is checked by the caller and by `merge_manual`; the machine only guards stage legality. `Applying` has no cancel: the emitter is atomic, and the spec allows cancellation only at explicit safe boundaries.

- [ ] **Step 1: Write the failing tests**

Create `rust/crates/application/tests/merge_state_tests.rs`:

```rust
#[test]
fn happy_path_follows_the_approved_flow() {
    /* InputsSelected -> StartInspection -> InspectionFinished -> Apply ->
       ApplySucceeded == Completed */
}
#[test]
fn apply_is_accepted_only_from_preview_ready() {
    /* Apply from every other stage -> Err(INVALID_TRANSITION) */
}
#[test]
fn a_failed_preview_can_retry_or_reselect() {
    /* Inspecting -> InspectionFailed == Failed; Failed + StartInspection ==
       Inspecting; Failed + SelectInputs == InputsSelected */
}
#[test]
fn cancel_returns_to_inputs_without_applying() {
    /* PreviewReady + Cancel == InputsSelected; Cancel anywhere else errors */
}
#[test]
fn reselect_is_rejected_while_inspecting_or_applying() {
    /* SelectInputs from Inspecting/Applying -> Err */
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml -p catalog-application --test merge_state_tests`
Expected: FAIL — the module does not exist.

- [ ] **Step 3: Implement the machine**

Add `merge_state.rs` with the enum and the table above, `pub mod merge_state;` to `application/src/lib.rs`, and the re-exports (`MergeStage`, `MergeEvent`; the function stays module-scoped — `src/lib.rs` imports it as `catalog_application::merge_state::transition as merge_transition`).

- [ ] **Step 4: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml -p catalog-application --test merge_state_tests`
Expected: PASS.

- [ ] **Step 5: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): add the merge flow state machine"
```

---

### Task 6: The merge review view

**Files:**
- Create: `rust/ui/merge.slint`
- Modify: `rust/ui/main.slint` (after line 214), `rust/ui/result.slint` (heading), `rust/tests/ui_shell_tests.rs`
- Test: `rust/tests/ui_shell_tests.rs`

**Interfaces:**
- Consumes: brand tokens (`brand.slint`), Material `FilledButton`/`TextButton`, `std-widgets` `LineEdit`/`CheckBox`/`ScrollView`, the `Navigation` global.
- Produces — `rust/ui/merge.slint`:

```slint
export struct MergeRow {
    kind: string,        // "entity" | "attribute"
    entity: string,      // bare display id
    entity_key: string,  // "product:<id>" | "category:<id>"
    attribute: string,
    source: string,      // "master" | "sales" | "list-price" | "sale-price" | "inventory"
    change_kind: string, // "added" | "updated" ("" on entity rows)
    old: string,
    proposed: string,
    decision: string,    // "pending" | "approved" | "rejected" (entity rows may be "mixed")
    is_override: bool,
}

export global MergeState {
    // Inputs (explicit paths; empty until picked)
    in-out property <string> clean_master: "";
    in-out property <string> clean_sales: "";
    in-out property <string> staging_master: "";
    in-out property <string> staging_sales: "";
    in-out property <bool> include_artifacts: false;
    in-out property <string> clean_list: "";
    in-out property <string> clean_sale: "";
    in-out property <string> clean_inventory: "";
    in-out property <string> staging_list: "";
    in-out property <string> staging_sale: "";
    in-out property <string> staging_inventory: "";
    in-out property <string> output_dir: "";
    in-out property <string> fecha: "";
    // Flow
    in-out property <string> run_state: "InputsSelected";   // stage name or "Failed"
    in-out property <string> error_code: "";
    // Review
    in-out property <[MergeRow]> rows: [];
    in-out property <int> pending_count: 0;
    in-out property <int> approved_count: 0;
    in-out property <int> rejected_count: 0;
    in-out property <bool> can_apply: false;
    in-out property <string> filter: "all";                 // "all"|"pending"|"approved"|"rejected"

    callback select-input(string);        // keys: "clean-master" "clean-sales" "clean-list" "clean-sale"
                                          // "clean-inventory" "staging-master" "staging-sales"
                                          // "staging-list" "staging-sale" "staging-inventory" "output-dir"
    callback start-inspection();
    callback decide-global(string);        // "approved" | "rejected"
    callback decide-entity(string, string);      // entity_key, action
    callback decide-attribute(string, string, string); // entity_key, attribute, action
    callback set-filter(string);
    callback apply();
    callback cancel();
    callback restart();                    // back to InputsSelected with the same paths
}

export component MergeReviewFlow inherits VerticalBox { ... }
```

Copy (Spanish, matching the existing views): title `"Fusión de staging"`; input labels `"Catálogo limpio — master"`, `"Catálogo limpio — sales"`, `"Staging — master"`, `"Staging — sales"`, toggle `"Incluir precios e inventario"` with the six artifact labels `"Precio de lista (limpio)"`, `"Precio de venta (limpio)"`, `"Inventario (limpio)"`, `"Precio de lista (staging)"`, `"Precio de venta (staging)"`, `"Inventario (staging)"`; field button `"Seleccionar..."` (folder: `"Seleccionar carpeta"`); labels `"Fecha"` and `"Carpeta de salida"`, with two live lines showing `NI-\{MergeState.fecha}-master.xml` and `NI-\{MergeState.fecha}-sales.xml`; counters `"Pendientes: N · Aprobados: N · Rechazados: N"`; filter labels `"Todos"`, `"Pendientes"`, `"Aprobados"`, `"Rechazados"`; global buttons `"Aprobar todo"`, `"Rechazar todo"`; row buttons `"Aprobar"`, `"Rechazar"`; apply `"Aplicar decisiones"`; cancel `"Cancelar"`; preview `"Vista previa"`; states `"Inspeccionando…"`, `"Fusión completada"` with `"Ver resultado"` (sets `Navigation.current_view = "Result"`) and `"Nueva fusión"` (calls `MergeState.restart()`), `"Error: \{MergeState.error_code}"`; column headers `"Entidad"`, `"Atributo"`, `"Origen"`, `"Tipo"`, `"Actual"`, `"Propuesto"`, `"Decisión"` (the `"Tipo"` column shows `change_kind`: `"agregado"`/`"actualizado"`).

Layout: a scrollable column — inputs form; preview/cancel controls while `run_state == "InputsSelected"` or `"Failed"`; counters + filter + global buttons while `"PreviewReady"`; entity rows as section headers with their attribute rows indented beneath (attribute rows render `old`/`proposed` in the mono font with word wrap, and badge `is_override` with an "override" marker); an apply area that shows the counters, the two output file names, and the output folder as the final decision summary before writing, with the apply button enabled only when `MergeState.can_apply && MergeState.fecha != "" && MergeState.output_dir != ""`; the `Inspecting`/`Applying` states show progress text and hide the decision controls. `main.slint` gains `import { MergeReviewFlow } from "merge.slint";` and `if Navigation.current_view == "Merge" : MergeReviewFlow {}` after line 214. `result.slint`'s heading becomes flow-aware: `"Resultado de la fusión"` when `ResultState.flow == "merge"`, else the current text.

- [ ] **Step 1: Write the failing tests**

Append to `rust/tests/ui_shell_tests.rs`:

```rust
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
        "export global MergeState", "export struct MergeRow", "change_kind: string,",
        "callback select-input(string);", "callback start-inspection();",
        "callback decide-global(string);", "callback decide-entity(string, string);",
        "callback decide-attribute(string, string, string);", "callback set-filter(string);",
        "callback apply();", "callback cancel();", "callback restart();",
        "in-out property <[MergeRow]> rows: [];", "in-out property <int> pending_count: 0;",
        "in-out property <int> approved_count: 0;", "in-out property <int> rejected_count: 0;",
        "in-out property <bool> can_apply: false;", "in-out property <string> filter: \"all\";",
        "in-out property <string> fecha: \"\";", "in-out property <string> output_dir: \"\";",
    ] {
        assert!(source.contains(needle), "missing {needle}");
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml --test ui_shell_tests`
Expected: FAIL — the new assertions fail (`merge.slint` does not exist yet; the test itself only reads source strings, so nothing else breaks).

- [ ] **Step 3: Implement the view**

Write `merge.slint` with the global, the struct, and the flow component per the contract above; host it in `main.slint`; make `result.slint`'s heading flow-aware. Keep every visual on the brand tokens and the approved fonts.

- [ ] **Step 4: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml --test ui_shell_tests`
Expected: PASS.

- [ ] **Step 5: Run gates, release build, and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace && $cargo build --manifest-path rust/Cargo.toml --release`
Expected: PASS.

```bash
git add rust
git commit -m "feat(ui): add the merge review view"
```

---

### Task 7: Wiring the Merge tab

**Files:**
- Modify: `rust/src/lib.rs`, `rust/tests/ui_shell_tests.rs`
- Test: `rust/tests/ui_shell_tests.rs`

**Interfaces:**
- Consumes: Tasks 3-6 (`MergeReview`, `MergeStage`/`transition as merge_transition`, `merge_preview`, `merge_manual`, `emit_merge_bundle`, `XmlFileReader`, `MergeState`).
- Produces — `rust/src/lib.rs`:

```rust
struct FlowState {
    inspection: InspectionState,
    workbook: Option<PathBuf>,
    run_counter: u32,
    merge_stage: MergeStage,               // new: MergeStage::InputsSelected
    merge_review: Option<MergeReview>,     // new: None
    merge_filter: ReviewFilter,            // new: ReviewFilter::All
    merge_counter: u32,                    // new: 0
}

fn register_merge_callbacks(ui: &MainWindow, flow: &Rc<RefCell<FlowState>>);
// run_id for an apply: format!("merge-{fecha}-{counter}") with counter = ++merge_counter
```

Callback behavior:

- `select-input(key)` — first `transition(current, SelectInputs)` and return on error (so pickers are inert while `Inspecting`/`Applying`); then `rfd::FileDialog::pick_file()` with an `XML` filter for the ten file keys or `pick_folder()` for `"output-dir"`; cancel returns without touching state; on success set the matching `MergeState` property, clear `error_code`, and set `merge_review = None` when the stage left `PreviewReady`.
- `start-inspection()` — accept only from `InputsSelected` or `Failed`; set `run_state = "Inspecting"`; build `MergeInputs` from the properties (`artifacts: None` unless `include_artifacts`); call `merge_preview(&XmlFileReader, &inputs)`. On success: `InspectionFinished` → `PreviewReady`, store `MergeReview::new(changes)`, push `rows(review.rows(filter))`, the three counts, `can_apply = review.is_complete()`, `run_state = "PreviewReady"`, `error_code = ""`. On error: `InspectionFailed` → `Failed`, `run_state = "Failed"`, `error_code = err.code()`, `merge_review = None`.
- `decide-global` / `decide-entity` / `decide-attribute` — no-op unless the stage is `PreviewReady` and a review exists; parse the action with `Decision::parse` (unknown action → return); mutate the review; re-push rows, counts, `can_apply`.
- `set-filter` — `ReviewFilter::parse`, store in `FlowState`, re-push rows.
- `apply()` — require `PreviewReady` + a complete review (else return); read `fecha`/`output_dir` from the global (trimmed) and on empty set `error_code = "MISSING_INPUT"` **without** changing `run_state` (the button binding already disables this path; no dead end); `Apply` → `Applying`, `run_state = "Applying"`; `merge_manual(&XmlFileReader, &inputs, &fecha, &run_id, &review)` then `emit_merge_bundle(&bundle, &output_dir, &run_id)`. Success: `ApplySucceeded` → `Completed`, `run_state = "Completed"`, `push_merge_result(&ui, &bundle, &run_dir)`. Failure: `ApplyFailed` → `Failed`, `run_state = "Failed"`, `error_code = err.code()` (the review survives for a `Failed` + `Apply` retry).
- `cancel()` — `PreviewReady` + `Cancel` → `InputsSelected`, `merge_review = None`, `run_state = "InputsSelected"`.
- `restart()` — `SelectInputs` → `InputsSelected`, `merge_review = None`, `run_state = "InputsSelected"` (used by the Completed screen's "Nueva fusión").

`push_merge_result(ui, bundle, run_dir)` fills `ResultState` from the bundle only: `run_id`, `country = "NI"`, `flow = "merge"`, `created_at`, `catalog_files` = the two XML names, `artifact_files` = merged artifact names + `DECISION_REPORT_FILE` + `"manifest.json"`, counts `0/0/0`, `finding_codes = []`, and one note `"Salida: <run_dir>"`.

- [ ] **Step 1: Write the failing tests**

Append to `rust/tests/ui_shell_tests.rs`:

```rust
#[test]
fn the_preview_is_invoked_from_exactly_one_callback() {
    let source = std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert_eq!(source.matches("merge_preview(").count(), 1);
}

#[test]
fn the_merger_is_invoked_from_exactly_one_callback() {
    let source = std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert_eq!(source.matches("merge_manual(").count(), 1);
}

#[test]
fn the_emitter_is_invoked_from_exactly_one_callback() {
    let source = std::fs::read_to_string(format!("{}/src/lib.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert_eq!(source.matches("emit_merge_bundle(").count(), 1);
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml --test ui_shell_tests`
Expected: FAIL — the counts are zero.

- [ ] **Step 3: Implement the wiring**

Add the `FlowState` fields, `register_merge_callbacks`, the `ReviewRow` → `MergeRow` mapping (`ModelRc<VecModel<MergeRow>>`), and `push_merge_result` to `rust/src/lib.rs`, and call `register_merge_callbacks` from `ui()` beside the generate registration. Every callback follows the behavior contract above; the review is dropped on every path that leaves `PreviewReady` toward `InputsSelected`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml --test ui_shell_tests`
Expected: PASS.

- [ ] **Step 5: Run gates, release build, and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace && $cargo build --manifest-path rust/Cargo.toml --release`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): wire the merge tab to the merge engine"
```

---

### Task 8: Stage 4B verification report and push

**Files:**
- Create: `docs/audit/2026-12-03-stage4b-merge-review-ui-verification.md`
- Test: none (documentation task)

**Interfaces:**
- Consumes: Tasks 1-7.
- Produces: the exit-gate evidence document and the pushed branch.

- [ ] **Step 1: Write the report**

Record the Stage 4 exit gate (`docs/roadmap/2026-12-01-rust-migration-plan.md:111-119`) with this stage's evidence:

| Gate line | Verdict | Evidence |
| --- | --- | --- |
| 1 — exactly two merged importable files; reports are not BM imports | carried forward | Task 4 `manual_all_approved_reproduces_approve_all_byte_for_byte` (bundle shape unchanged), Stage 4A `the_manifest_separates_outputs_from_reports` |
| 2 — approve-all matches the approved NI merge baseline | carried forward | the Stage 4A canonical-parity suite, green at every 4B gate |
| 3 — merged price books/inventory update, add, preserve, keep baseline stock | carried forward + Task 2 | Stage 4A suite plus Task 2's rejected-change counters |
| 4 — entity and attribute decisions, overrides, and pending behavior match expected fixtures | **this stage** | Task 3's cascade/filter/record suite, Task 4's real-fixture rejection test, Task 6/7's view and wiring tests |
| 5 — no pending change is silently applied | **this stage** | Task 4 `merge_manual_refuses_unresolved_decisions_with_unresolved`, Task 3's `decider()` fail-safe (pending → rejected) |
| 6 — decision reports explain every output difference | carried forward + this stage | Stage 4A report tests plus Task 1/2 report-truth tests and Task 4's `decisions` record |
| 7 — clean generation remains independent and unchanged | carried forward | the full workspace battery with all Stage 3 tests green |

Also record: the manual-variant expectations live in their own test file while the approve-all fixtures stay untouched (roadmap work line 109); the per-site decision table (which changes are reviewable and which stay report-only); the rejection direction per source (clean value for catalog, baseline value for artifacts); the `UNRESOLVED` contract and the pending→rejected fail-safe; the `decisions` field's `skip_serializing_if` keeping approve-all reports byte-identical; the explicit-file input contract; and the exact commands with the final test count.

- [ ] **Step 2: Run the full gate battery**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace && $cargo build --manifest-path rust/Cargo.toml --release`
Expected: PASS. Record the exact test count in the SDD ledger.

- [ ] **Step 3: Commit and push**

```bash
git add docs/audit/2026-12-03-stage4b-merge-review-ui-verification.md
git commit -m "docs: record Stage 4B merge review verification"
git push origin feat/ni-sheet-staging-merge
```

Push target: `makrozai/catalog-studio` (the only origin). Never force-push.
