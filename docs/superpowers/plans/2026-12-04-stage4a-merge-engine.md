# Stage 4A — NI Merge Engine and Approve-All Parity Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Port the NI merge engine so that an approve-all merge of the clean output plus a user-supplied baseline pair reproduces the approved merged baseline (canonical parity), and emits a decision report that explains every difference.

**Architecture:** Layering mirrors the existing workspace. `domain` owns the XML tree primitives and the serde report contracts; `countries` owns the NI XSD order tables; `application` owns the pure merge rules and the `merge_approve_all` use case, reached through an `XmlReader` input port (exactly how `GenerateCleanCatalog` reaches the workbook through `WorkbookReader`); `infrastructure` owns the quick-xml file reader and the atomic emitter. `application` never imports `infrastructure` — file I/O stays at the edges. Nothing in this plan reads an environment, a path convention, or a "staging" concept: the baseline pair is simply the second XML pair the caller supplies, whatever its provenance.

**Tech Stack:** Rust 1.100.1, edition 2024, existing `XmlNode`/`to_xml_string`, `canonicalize`/`compare`, `RunDirectory`, `write_bundle`, `serde` (domain, already present), `serde_json` (root dev-dep already present; infrastructure promotes its existing dev-dep to a regular dep to write the report file). **No new external crates enter the workspace.**

**Specs:**
- `docs/superpowers/specs/2026-12-01-rust-catalog-app-design.md` (Staging merge flow lines 192-214, NI extension lines 38-46, testing and acceptance)
- `docs/roadmap/2026-12-01-rust-migration-plan.md` Stage 4, exit gate lines 111-119
- `legacy/NI/ni_staging_merge.py` (374 lines) and `legacy/NI/tests/test_ni_staging_merge.py` (445 lines) — the reference
- `docs/audit/2026-12-02-ni-pricebook-inventory-baseline.md:75-91` — approved artifact-merge and stock policy
- `odd/tasks/project-audit-rust-migration.md` decisions L9, L10, L19, L20

**Scope split:** roadmap Stage 4 also covers the three-level review UI, the manual-decision report, and the atomic *manual* bundle (work items 3-5, exit-gate lines 4 and 5). Those are Stage 4B. This plan covers the engine, the approve-all path, the artifact merge, and the engine decision report. Nothing in this plan wires the engine into the UI; that is Stage 4B.

**Verified before planning:**
- Running the reference merge on `fixtures/ni/current-generated/NI-cargaX-{master,sales}.xml` plus `legacy/backup-ni/backup_25-11-26_{master,storefront}_NI.xml` reproduces `fixtures/ni/current-generated/NI-2026-12-01-{master,sales}.xml` with **identical SHA-256** (3,363,757 and 74,770 bytes).
- The same run's report is **value-identical** to the approved `reporte-staging.json`.
- This proves the input set is complete and corresponds exactly to the approved baseline. It does **not** commit the Rust port to byte equality: the project's standing rule is *parity decided by `canonicalize`/`compare`, never byte equality* (our serializer also differs from ElementTree in indentation width, declaration format, and self-closing spacing by design). The port's gate is canonical equality; byte tests are used only for our own run-to-run determinism.

## Global Constraints

- The app is **environment-agnostic**: a merge takes the clean output plus whatever baseline master/sales pair the caller selects. No discovery, no date inference, no automatic finding of backups.
- Merge inputs are two **identified pairs**: generated (clean) master+sales, and baseline master+sales — all four selected explicitly as paths.
- Output is **exactly two importable XML files** named `NI-<fecha>-master.xml` and `NI-<fecha>-sales.xml`; the decision report and manifest are auxiliary files and are **not** Business Manager imports.
- `<fecha>` is an explicit input to the merge (the run label), never derived from the clock inside content-producing code, so repeated runs stay byte-stable.
- Products present only in the baseline are **never added**; products present only in the generated output are **never touched**; nothing is ever removed.
- The Sheet always wins on values it already generates — including an empty attribute. The baseline only fills attributes the generated product does not have at all.
- **Parity is decided by `canonicalize`/`compare` with `as_repository_text` on both sides** (the Stage 3A pattern). Byte comparisons are reserved for our own repeated runs.
- **No `HashMap` iteration may determine output order.** Where the reference sorts, we sort; where the reference walks a document (`findall`, dict insertion order), we walk our document-ordered `Vec`s.
- Input XMLs use the single Demandware default namespace with no prefixed elements (verified for all four inputs); the port matches on raw names, which equals Python's `local()` for such documents.
- Clean generation must not change. Every Stage 3 test stays green.
- Fixtures and `legacy/NI/` are read-only. Test paths from a crate use `/../../../fixtures/...`; from the root package `/../fixtures/...`.
- Windows builds go through `.superpowers/sdd/2026-12-04-stage4a-merge-engine/cargo.cmd`. **Task 1 first creates that directory by copying `cargo.cmd` and `quality.cmd` from `.superpowers/sdd/2026-12-03-stage3c-ui-shell/`** (they are repo-specific, not stage-specific).
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test --workspace` pass at every task boundary; `cargo build --release` is required from Task 6 on (Tasks 1-5 run the first three).
- `salida_ni/` and `legacy/backup-ni/` stay git-ignored; only the three copied fixtures below become tracked.

### Fixture decision (flagged for review)

Task 1 copies three local files into tracked fixtures:

| From (local, git-ignored) | To (tracked) | Size |
| --- | --- | ---: |
| `legacy/backup-ni/backup_25-11-26_master_NI.xml` | `fixtures/ni/merge-baseline/backup_25-11-26_master_NI.xml` | 2.7 MB |
| `legacy/backup-ni/backup_25-11-26_storefront_NI.xml` | `fixtures/ni/merge-baseline/backup_25-11-26_storefront_NI.xml` | 66 KB |
| `salida_ni/verification-20261201-191345/reporte-staging.json` | `fixtures/ni/merge-baseline/reporte-staging.json` | 22 KB |

Rationale: the approve-all parity gate and the report-schema gate cannot run in a fresh clone otherwise, and the repository already tracks XML fixtures of the same class and size (`fixtures/ni/current-generated/NI-2026-12-01-master.xml` at 3.3 MB, `NI-cargaX-master.xml` at 3.1 MB). These are the second input pair that reproduces the approved baseline — ordinary merge inputs, not a special "staging" concept. **If the user prefers these to stay local, Task 1 stops at documenting the paths and the parity tests are marked `#[ignore]` with a ledger note instead.**

## Review Focus

1. **Child order is part of the contract.** `insertar_en_orden` keeps XSD order from `ORDEN_PRODUCTO`/`ORDEN_CATEGORIA`; inserting at the wrong index produces XML that parses but Business Manager rejects. Task 1 pins the order tables and the insert/replace helpers against the reference ranks.
2. **"Generated wins even if empty"** is the subtlest rule: an attribute the generated product already carries is never overwritten, even when its value is blank. Task 2 pins it with a dedicated case.
3. **Two different predicates, not one.** `tiene_contenido` (`:100-101`) counts *child elements*; the classification check (`:135`) tests *non-blank text*. Collapsing them silently changes which staging nodes are copied.
4. **`by_id` must be document-ordered** (first position, last value on duplicate ids, mirroring Python's dict comprehension). A `HashMap` would randomize the insertion order of staging-only categories (`:255-257`), producing nondeterministic output.
5. **Parser semantics mirror ElementTree:** text is never trimmed (the `online-flag` comparison at `:148-150` is raw), container text is cleared so the serializer emits its own indentation, line endings are normalized like expat, exactly one root element is required, attribute values go through `normalized_value`, and mixed content (non-blank text alongside children) is rejected loudly rather than silently dropped.
6. **Sales:** `description` stays from the Sheet while `display-name` comes from the baseline and is inserted **at the front in baseline order** (`:229-234`, not via `insertar_en_orden`); staging-only categories are inserted **after the last generated category in staging document order** (`:251-258`); all assignments move to the end **preserving relative order** (`:314-317`).
7. **Report schema and array order:** the approved `reporte-staging.json` fixture is the schema authority — Task 4 compares key-for-key against it (`resumen` at `:343-363` hard-codes the same keys as a cross-check). Because JSON arrays are ordered, every list must follow the reference's iteration order — sorted where the reference sorts, document order where it walks the tree. Object key order does not matter (comparison is on parsed `serde_json::Value`).
8. **Layering:** `merge_approve_all` reads only through the `XmlReader` port; the emitter lives in `infrastructure`. A direct `quick-xml` or `std::fs` use inside `application` is a defect.
9. **Inventory timestamps on updated records:** decided in Task 5 — keep the baseline's `allocation-timestamp` when only the stock values change (import-safety; it is baseline metadata, not a Sheet value). Noted here so the decision gets reviewed with the rest.

---

## File structure

### Create

```text
fixtures/ni/merge-baseline/                       # the three copied inputs + manifest.json
rust/crates/domain/src/xml_tree.rs                # insert_in_order, replace, by_id, has_children
rust/crates/domain/src/merge_report.rs            # MasterReport, SalesReport, ArtifactReport, MergeReport (serde)
rust/crates/countries/src/ni_order.rs             # ORDEN_PRODUCTO, ORDEN_CATEGORIA
rust/crates/application/src/ni/merge.rs           # merge_master, merge_sales
rust/crates/application/src/ni/artifact_merge.rs  # merge_pricebook, merge_inventory (Task 5)
rust/crates/application/src/merge_bundle.rs       # MergeInputs, MergeBundle, MergeError, merge_approve_all
rust/crates/infrastructure/src/xml_read.rs        # parse_xml + XmlFileReader (XmlReader impl)
rust/crates/infrastructure/src/merge_emit.rs      # emit_merge_bundle
rust/tests/merge_master_tests.rs
rust/tests/merge_sales_tests.rs
rust/tests/merge_parity_tests.rs
rust/tests/artifact_merge_tests.rs
rust/tests/merge_bundle_tests.rs
docs/audit/2026-12-04-stage4a-merge-engine-verification.md
```

### Modify

- `rust/crates/domain/src/lib.rs`, `rust/crates/domain/src/run.rs` (Task 6 `reports` field), `rust/crates/countries/src/lib.rs`, `rust/crates/application/src/ni/mod.rs`, `rust/crates/application/src/lib.rs`, `rust/crates/application/src/ports.rs` (`XmlReader`), `rust/crates/infrastructure/src/lib.rs` — module wiring and re-exports.
- `rust/crates/infrastructure/Cargo.toml` — promote `serde_json` from dev-dependency to dependency.
- `rust/crates/application/src/generate_clean.rs`, `rust/crates/domain/src/run.rs` (test), `rust/tests/clean_parity_tests.rs`, `rust/crates/application/src/merge_bundle.rs` — construct `ArtifactManifest` with the new `reports` field (Task 6).

---

## Task Right-Sizing note

Seven tasks. Tasks 1-3 build the pure engine with tests that mirror the reference test classes; Task 4 proves approve-all parity end to end through the reader port; Task 5 adds artifact merge; Task 6 adds atomic emission; Task 7 documents the exit gate.

---

### Task 1: Merge fixtures, XML tree primitives, and order tables

**Files:**
- Create: `fixtures/ni/merge-baseline/**`, `rust/crates/domain/src/xml_tree.rs`, `rust/crates/countries/src/ni_order.rs`
- Modify: `.superpowers/sdd/2026-12-04-stage4a-merge-engine/` (new dir, copied wrappers), `rust/crates/domain/src/lib.rs`, `rust/crates/countries/src/lib.rs`
- Test: unit tests inside both new files

**Interfaces:**
- Consumes: `XmlNode` (Stage 3A).
- Produces (all in `domain::xml_tree`):
  - `insert_in_order(parent: &mut XmlNode, order: &[&str], node: XmlNode)` — inserts `node` before the first existing child whose rank in `order` is higher; **children not in `order` are skipped and never act as barriers** (reference guard `if nombre in orden and orden.index(nombre) > posicion`, `:66`). If `node`'s own name is not in `order`, append it (the reference raises `ValueError` here; every call site passes an in-table tag, so the fallback is unreachable — a comment cites `:63`). Reference: `legacy/NI/ni_staging_merge.py:61-69`.
  - `replace(parent: &mut XmlNode, order: &[&str], node: XmlNode)` — removes every same-name child, then `insert_in_order`. Reference: `:72-76`.
  - `by_id<'a>(root: &'a XmlNode, element: &str, attribute: &str) -> Vec<(String, &'a XmlNode)>` — the root's direct children carrying `element`, **in document order**, first position with last value on duplicate ids (Python dict-comprehension semantics, `:79-80`).
  - `has_children(node: &XmlNode) -> bool` — `!node.children.is_empty()` (reference `tiene_contenido`, `:100-101`, which counts child elements only).
- Produces (in `countries::ni_order`): `ORDEN_PRODUCTO: &[&str]` (41 entries) and `ORDEN_CATEGORIA: &[&str]` (20 entries), copied verbatim from `legacy/NI/ni_staging_merge.py:34-44` and `:45-50`.

- [ ] **Step 0: Create the stage SDD directory**

Copy `.superpowers/sdd/2026-12-03-stage3c-ui-shell/cargo.cmd` and `quality.cmd` into `.superpowers/sdd/2026-12-04-stage4a-merge-engine/`.

- [ ] **Step 1: Copy the merge fixtures and write the manifest**

Copy the three files from the table above, then write `fixtures/ni/merge-baseline/manifest.json` using the `fixture-directory-manifest/v1` schema already used by `fixtures/ni/current-generated/manifest.json`, with top-level `artifact_kind: "merge-baseline"`, per-file `artifact_kind: "merge-input"`, and a sha256 per file hashed from the bytes as they sit in the working tree (the same convention the existing manifests follow). If the user has asked for these to stay local, stop here, record the paths in the ledger, and mark Tasks 4's parity tests `#[ignore]`.

- [ ] **Step 2: Write the failing unit tests**

Inside `domain/src/xml_tree.rs` (`#[cfg(test)] mod tests`), use a **local** order table — domain cannot see `countries`:

```rust
const ORDER: &[&str] = &["first", "second", "third"];

#[test]
fn insertion_goes_before_the_first_higher_ranked_child() {
    let mut parent = XmlNode::new("p");
    parent.child(XmlNode::new("first"));
    parent.child(XmlNode::new("third"));
    insert_in_order(&mut parent, ORDER, XmlNode::new("second"));
    let names: Vec<&str> = parent.children.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["first", "second", "third"]);
}

#[test]
fn children_outside_the_order_table_never_block() {
    let mut parent = XmlNode::new("p");
    parent.child(XmlNode::new("mystery"));
    parent.child(XmlNode::new("third"));
    insert_in_order(&mut parent, ORDER, XmlNode::new("second"));
    let names: Vec<&str> = parent.children.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["mystery", "second", "third"]);
}

#[test]
fn replace_keeps_only_one_element_of_that_name_and_preserves_rank() {
    let mut parent = XmlNode::new("p");
    parent.child(XmlNode::new("first"));
    parent.child(XmlNode::new("second"));
    replace(&mut parent, ORDER, XmlNode::text_node("first", "new"));
    let firsts: Vec<_> = parent.children.iter().filter(|c| c.name == "first").collect();
    assert_eq!(firsts.len(), 1);
    assert_eq!(firsts[0].text, "new");
}

#[test]
fn by_id_is_document_ordered_and_last_value_wins() {
    let mut root = XmlNode::new("catalog");
    for (seq, id) in ["A", "B", "A"].iter().enumerate() {
        let mut product = XmlNode::new("product");
        product.attr("product-id", *id);
        product.attr("marker", format!("m{seq}"));
        root.child(product);
    }
    let index = by_id(&root, "product", "product-id");
    assert_eq!(index.len(), 2);
    assert_eq!(index[0].0, "A");
    assert_eq!(index[0].1.attributes[1].1, "m2"); // first position, last value wins
    assert_eq!(index[1].0, "B");
}

#[test]
fn has_children_counts_elements_only() {
    assert!(!has_children(&XmlNode::new("images")));
    let mut container = XmlNode::new("images");
    container.child(XmlNode::new("image"));
    assert!(has_children(&container));
    // Text without children is NOT content for tiene_contenido; the
    // classification check (non-blank text) lives in merge_master instead.
    assert!(!has_children(&XmlNode::text_node("classification-category", "x")));
}
```

Inside `countries/src/ni_order.rs`, pin the real tables and their interaction with `insert_in_order` (countries depends on domain, so both are visible here):

```rust
#[test]
fn the_order_tables_match_the_reference_verbatim() {
    assert_eq!(ORDEN_PRODUCTO.len(), 41);
    assert_eq!(ORDEN_PRODUCTO[0], "ean");
    assert_eq!(ORDEN_PRODUCTO[19], "images");
    assert_eq!(ORDEN_PRODUCTO[29], "page-attributes");
    assert_eq!(ORDEN_PRODUCTO[30], "custom-attributes");
    assert_eq!(ORDEN_PRODUCTO[40], "store-attributes");
    assert_eq!(ORDEN_CATEGORIA.len(), 20);
    assert_eq!(ORDEN_CATEGORIA[0], "display-name");
    assert_eq!(ORDEN_CATEGORIA[16], "page-attributes");
}

#[test]
fn inserting_a_real_product_tag_respects_the_real_rank() {
    let mut product = XmlNode::new("product");
    product.child(XmlNode::new("images"));
    product.child(XmlNode::new("custom-attributes"));
    insert_in_order(&mut product, ORDEN_PRODUCTO, XmlNode::new("page-attributes"));
    let names: Vec<&str> = product.children.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["images", "page-attributes", "custom-attributes"]);
}
```

- [ ] **Step 3: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml -p catalog-domain -p catalog-countries`
Expected: FAIL — the modules do not exist.

- [ ] **Step 4: Implement the helpers and order tables**

Copy `ORDEN_PRODUCTO` and `ORDEN_CATEGORIA` verbatim from `legacy/NI/ni_staging_merge.py:34-50` and cite those lines in the code comment. Export both modules from the crates' `lib.rs`.

- [ ] **Step 5: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml -p catalog-domain -p catalog-countries`
Expected: PASS

- [ ] **Step 6: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add fixtures/ni/merge-baseline rust
git commit -m "feat(rust): add merge fixtures, XML tree primitives, and NI order tables"
```

---

### Task 2: Master merge and report contracts

**Files:**
- Create: `rust/crates/domain/src/merge_report.rs`, `rust/crates/application/src/ni/merge.rs`, `rust/tests/merge_master_tests.rs`
- Modify: `rust/crates/domain/src/lib.rs`, `rust/crates/application/src/ni/mod.rs`, `rust/crates/application/src/lib.rs`
- Test: `rust/tests/merge_master_tests.rs`

**Interfaces:**
- Consumes: `xml_tree` helpers and `ORDEN_PRODUCTO` (Task 1).
- Produces (in `domain::merge_report`, `#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]`, field names equal to the reference JSON keys so no renames are needed):
  - `MasterReport` with the exact reference keys: `solo_staging`, `solo_generado`, `imagenes_de_staging`, `seo_de_staging`, `classification_de_staging`, `online_flag_distinto` (each `Vec<String>`), `atributos_de_staging`, `diferencias_atributos` (each `BTreeMap<String, Vec<String>>`).
  - `SalesReport`, `ArtifactReport` (the six counters named in Task 5), and `MergeReport { master, sales, #[serde(skip_serializing_if = "Option::is_none")] artifacts }` are created here too (Task 3 uses `SalesReport`, Task 4 assembles `MergeReport`, Task 5 fills `artifacts`): `SalesReport` keys `categorias_con_textos_de_staging`, `categorias_de_staging`, `asignaciones_de_staging`, `refinements_distintos` (each `Vec<String>`), `fallback_staging`, `marcas` (each `BTreeMap<String, Vec<String>>`).
  - `application::ni::merge::merge_master(generated: &XmlNode, baseline: &XmlNode) -> (XmlNode, MasterReport)` — returns a new tree so the inputs stay untouched.
  - Rules, with the reference line for each:
    - Iterate the **sorted intersection** of product ids only (`:121`).
    - `images` replaced when the baseline element has children (`tiene_contenido`, `:124-127`).
    - `page-attributes` replaced when the baseline element has children (`:129-132`).
    - `classification-category` replaced when its text is non-blank (`:134-137` — the text predicate, not `has_children`).
    - `completar_atributos`: iterate the baseline's `custom-attribute` children in document order; copy one only when the generated product **does not already have that id** (`:159-170`) and the baseline value is non-blank; multi-`<value>` lists are joined with `\n` and `\r\n` normalized (`texto_attr`, `:83-90`); create the `custom-attributes` container in schema order when missing (`:172-174`).
    - `diferencias_atributos` and `online_flag_distinto` are computed **after** completion and are report-only (`:142-150`). `online-flag` is never copied from the baseline; its comparison is raw text, untrimmed.
    - Baseline-only products are reported, never added; generated-only products are untouched (`:115-116`, both lists `sorted()`).
    - Report lists follow the reference's iteration order: `solo_staging`/`solo_generado` are `sorted()`; the four id lists are appended inside the sorted loop (sorted); `atributos_de_staging` is explicitly sorted at `:152`; `diferencias_atributos` values are appended in sorted-pid order (its *keys* need not be sorted — object key order does not affect the Value comparison).

- [ ] **Step 1: Write the failing tests**

`rust/tests/merge_master_tests.rs` mirrors the reference classes `MergeMasterTest` (`legacy/NI/tests/test_ni_staging_merge.py:183-284`) and `MergeMasterStagingAttributesTest` (`:286-333`) with small synthetic trees built through `XmlNode` — no fixture files, exactly as the reference does:

```rust
fn catalog_with(products: Vec<XmlNode>) -> XmlNode { /* <catalog> wrapper */ }

#[test]
fn the_sheet_wins_on_display_name_online_flag_and_existing_attributes() { /* :189 */ }
#[test]
fn baseline_images_replace_generated_ones_including_alt_and_title() { /* :195 */ }
#[test]
fn a_generated_only_product_keeps_its_generated_images() { /* :202 */ }
#[test]
fn page_attributes_are_inserted_in_schema_order() { /* :206 */ }
#[test]
fn empty_baseline_page_attributes_are_skipped() { /* :212 */ }
#[test]
fn classification_category_is_copied_in_order() { /* :215 */ }
#[test]
fn baseline_only_products_are_reported_but_never_added() { /* :223 */ }
#[test]
fn report_lists_the_differences_between_generated_and_baseline() { /* :228 */ }
#[test]
fn an_absent_attribute_is_copied_with_its_value_children() { /* :294, :298 */ }
#[test]
fn a_generated_attribute_wins_even_when_its_value_is_empty() { /* :302 — Review Focus 2 */ }
#[test]
fn blank_baseline_values_are_not_copied() { /* :308 */ }
#[test]
fn a_missing_container_is_created_in_schema_order() { /* :312 */ }
#[test]
fn products_present_on_only_one_side_stay_untouched() { /* :317 */ }
#[test]
fn the_report_lists_attributes_taken_from_the_baseline_and_the_differences() { /* :321, :325 */ }
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml --test merge_master_tests`
Expected: FAIL — `merge_master` not found.

- [ ] **Step 3: Implement `merge_master` and the report contracts**

Work directly on the `XmlNode` tree: index both sides with `by_id` (document-ordered `Vec`), walk the **sorted** intersection, and emit a **new** tree so the inputs stay untouched. Read `legacy/NI/ni_staging_merge.py:111-178` before writing; it is the authority for ordering and for the "generated wins even if empty" rule. Create `domain/src/merge_report.rs` with all four report structs (pub items in a lib crate, so no dead-code warnings for the not-yet-used `SalesReport`/`ArtifactReport`/`MergeReport`).

- [ ] **Step 4: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml --test merge_master_tests`
Expected: PASS

- [ ] **Step 5: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): port the NI master merge rules and report contracts"
```

---

### Task 3: Sales merge

**Files:**
- Create: `rust/tests/merge_sales_tests.rs`
- Modify: `rust/crates/application/src/ni/merge.rs`
- Test: `rust/tests/merge_sales_tests.rs`

**Interfaces:**
- Consumes: Task 2's report types, `xml_tree`, `has_children`, `ORDEN_CATEGORIA`.
- Produces:
  - `application::ni::merge::merge_sales(generated: &XmlNode, baseline: &XmlNode, merged_master: &XmlNode) -> (XmlNode, SalesReport)`.
  - Rules, with reference lines:
    - `root` is exempt: only refinements are compared (`refinements`, `:183-186`) and the generated side is kept (`:225-228`).
    - For common categories (sorted iteration, `:223`): **when the baseline has any `display-name` elements** they replace all generated ones and are inserted at the front in baseline order (`:229-234` — direct `insert`, not `insertar_en_orden`; otherwise the generated ones stay), baseline `page-attributes` replaces when it has children (`:235-237`), baseline custom attributes win per id with existing entries removed then re-appended (`:238-248`), and **`description` is never copied** (test `:346`).
    - Baseline-only categories are deep-copied **after the last generated category, in baseline document order, and before assignments** (`:251-258`); the report list for them is explicitly sorted (`:258`).
    - Products in the merged master with zero assignments inherit baseline assignments only when the category exists in the union set; one `primary-flag` per product, first wins (`agregar` `:263-268`, fallback loop `:270-281`); `asignados` is a snapshot taken before the loop, so one product may inherit several categories — mirror the reference, do not "fix" it.
    - Assignments to baseline-only categories apply only to products present in the merged master, formatted `cid:pid`, appended in baseline document order (`:283-288`).
    - Brand categories: `normalizar_marca` (NFKD → ascii → lowercase → hyphens, `:104-106`), `marcas_de_productos` where a parent without `<brand>` inherits from its first branded variant (`:189-204`), emitted only when the brand category exists in the baseline and the product is already assigned to its parent (or the parent is `root`) (`:290-312`); the `marcas` report has explicitly sorted keys and values (`:312`).
    - All `<category-assignment>` elements are moved to the end **in their current relative order** for XSD order (`:314-317`).

- [ ] **Step 1: Write the failing tests**

Mirror `MergeSalesTest` (`legacy/NI/tests/test_ni_staging_merge.py:335-401`) with synthetic trees:

```rust
#[test]
fn baseline_texts_and_attributes_replace_generated_ones_but_description_stays() { /* :342 */ }
#[test]
fn baseline_display_names_go_to_the_front_in_baseline_order() { /* :229-234 */ }
#[test]
fn baseline_only_categories_are_inserted_after_the_last_generated_category() { /* :352 */ }
#[test]
fn brand_categories_follow_the_branch_rules_and_are_reported() { /* :361 */ }
#[test]
fn assignments_to_baseline_categories_exist_only_for_master_products() { /* :373 */ }
#[test]
fn fallback_assigns_products_with_no_categories_and_skips_unknown_ones() { /* :378, :389 */ }
#[test]
fn no_assignment_is_duplicated() { /* :393 */ }
#[test]
fn generated_primary_flags_are_untouched() { /* :397 */ }
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml --test merge_sales_tests`
Expected: FAIL — `merge_sales` not found.

- [ ] **Step 3: Implement `merge_sales`**

Read `legacy/NI/ni_staging_merge.py:183-318` first (it includes `refinements`, `marcas_de_productos`, and `nueva_asignacion`, not just `merge_sales`). The `merged_master` parameter exists because assignment membership is decided against the merged master. Keep every iteration order identical to the reference: sorted where it sorts, document order where it calls `findall` or walks dict insertion order.

- [ ] **Step 4: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml --test merge_sales_tests`
Expected: PASS

- [ ] **Step 5: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): port the NI sales merge rules"
```

---

### Task 4: Approve-all bundle, reader port, parity, and decision report

**Files:**
- Create: `rust/crates/infrastructure/src/xml_read.rs`, `rust/crates/application/src/merge_bundle.rs`, `rust/tests/merge_parity_tests.rs`
- Modify: `rust/crates/application/src/ports.rs`, `rust/crates/application/src/lib.rs`, `rust/crates/infrastructure/src/lib.rs`
- Test: `rust/tests/merge_parity_tests.rs`

**Interfaces:**
- Consumes: Tasks 2-3, `to_xml_string`, `ArtifactManifest`, `iso_utc_now` (same crate).
- Produces:
  - `application::ports::XmlReader` — `fn read(&self, path: &Path) -> Result<XmlNode, ReadError>` (mirrors `WorkbookReader`; `ReadError` already carries `code()` and is already imported in `ports.rs`).
  - `infrastructure::xml_read::parse_xml(xml: &str) -> Result<XmlNode, ReadError>` with the Task 1 Review Focus 5 semantics: text unescaped and **never trimmed**, line endings normalized to `\n` (expat parity), container text cleared when children exist, attributes via `normalized_value` in document order, comments/PIs/declarations dropped, **exactly one root element** required, **mixed content rejected** with `PARSE_FAILED`. `XmlFileReader` implements `XmlReader`: missing file → `ReadError("MISSING_INPUT", ...)`, I/O failure → `READ_FAILED`, `parse_xml` failure → `PARSE_FAILED`.
  - `application::MergeInputs { generated_master, generated_sales, baseline_master, baseline_sales: PathBuf }` — four paths supplied explicitly by the caller. No discovery, no date inference. (Task 5 adds `artifacts: Option<ArtifactInputs>`.)
  - `application::MergeBundle` (derive `Debug` — `unwrap_err` in the tests requires it) `{ files: Vec<(String, String)>, artifacts: Vec<(String, String)>, report: MergeReport, manifest: ArtifactManifest }` where `files` holds exactly the two named outputs.
  - `application::MergeError { code, message }` with `code()` — codes `MISSING_INPUT`, `READ_FAILED`, `PARSE_FAILED` (propagated from `ReadError`).
  - `application::merge_approve_all(reader: &dyn XmlReader, inputs: &MergeInputs, fecha: &str, run_id: &str) -> Result<MergeBundle, MergeError>` producing `NI-<fecha>-master.xml` and `NI-<fecha>-sales.xml`, the decision report as the typed `MergeReport`, and an `ArtifactManifest` with `flow: "merge"`, `country: Country::Ni`, `inputs` = the four paths, `outputs` = the two file names, `created_at: iso_utc_now()`.
  - `merge_approve_all` does no file writing — emission is Task 6.

- [ ] **Step 1: Write the failing tests**

`rust/tests/merge_parity_tests.rs` (root package; `as_repository_text` copied from `ni_master_parity_tests.rs:22-24`):

```rust
const CLEAN_MASTER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/ni/current-generated/NI-cargaX-master.xml");
const CLEAN_SALES:  &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/ni/current-generated/NI-cargaX-sales.xml");
const BASE_MASTER:  &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/ni/merge-baseline/backup_25-11-26_master_NI.xml");
const BASE_SALES:   &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/ni/merge-baseline/backup_25-11-26_storefront_NI.xml");
const APPROVED_MASTER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/ni/current-generated/NI-2026-12-01-master.xml");
const APPROVED_SALES:  &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/ni/current-generated/NI-2026-12-01-sales.xml");
const APPROVED_REPORT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/ni/merge-baseline/reporte-staging.json");

fn inputs() -> MergeInputs { /* the four paths */ }

fn assert_canonically_equal(ours: &str, approved_path: &str) {
    let left = canonicalize(&as_repository_text(ours)).unwrap();
    let right = canonicalize(&as_repository_text(&std::fs::read_to_string(approved_path).unwrap())).unwrap();
    let report = compare(&left, &right);
    let shown: Vec<String> = report.differences.iter().take(5).map(|d| format!("{:?}", d)).collect();
    assert!(report.equal, "differences: {}", shown.join("; "));
}

#[test]
fn approve_all_master_matches_the_approved_baseline_canonically() {
    let bundle = merge_approve_all(&XmlFileReader, &inputs(), "2026-12-01", "run-1").unwrap();
    let (name, body) = &bundle.files[0];
    assert_eq!(name, "NI-2026-12-01-master.xml");
    assert_canonically_equal(body, APPROVED_MASTER);
}

#[test]
fn approve_all_sales_matches_the_approved_baseline_canonically() {
    let bundle = merge_approve_all(&XmlFileReader, &inputs(), "2026-12-01", "run-1").unwrap();
    let (name, body) = &bundle.files[1];
    assert_eq!(name, "NI-2026-12-01-sales.xml");
    assert_canonically_equal(body, APPROVED_SALES);
}

#[test]
fn the_decision_report_matches_the_approved_report_values() {
    let bundle = merge_approve_all(&XmlFileReader, &inputs(), "2026-12-01", "run-1").unwrap();
    let approved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(APPROVED_REPORT).unwrap()).unwrap();
    let ours = serde_json::to_value(&bundle.report).unwrap();
    assert_eq!(ours, approved);
}

#[test]
fn the_bundle_contains_only_the_two_importable_files() {
    let bundle = merge_approve_all(&XmlFileReader, &inputs(), "2026-12-01", "run-1").unwrap();
    assert_eq!(bundle.files.len(), 2);
    assert_eq!(bundle.artifacts.len(), 0);
    assert_eq!(bundle.manifest.outputs, ["NI-2026-12-01-master.xml", "NI-2026-12-01-sales.xml"]);
}

#[test]
fn repeated_merges_are_byte_stable() {
    let first = merge_approve_all(&XmlFileReader, &inputs(), "2026-12-01", "run-1").unwrap();
    let second = merge_approve_all(&XmlFileReader, &inputs(), "2026-12-01", "run-1").unwrap();
    assert_eq!(first.files, second.files);
    assert_eq!(first.report, second.report);
}

#[test]
fn a_missing_input_is_reported_not_guessed() {
    let mut inputs = inputs();
    inputs.baseline_master = std::path::PathBuf::from("does-not-exist.xml");
    let err = merge_approve_all(&XmlFileReader, &inputs, "2026-12-01", "run-1").unwrap_err();
    assert_eq!(err.code(), "MISSING_INPUT");
}
```

> **Canonical parity is the gate** (Global Constraints): the reference serializer differs from ours in indentation width, declaration format, and self-closing spacing, and the standing project rule excludes byte equality for parity. Byte stability is still asserted for our own output in `repeated_merges_are_byte_stable`.

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml --test merge_parity_tests`
Expected: FAIL — `merge_approve_all` not found (or fixture missing if Task 1 kept the files local, in which case mark these `#[ignore]` per the plan note).

- [ ] **Step 3: Implement the port, parser, and `merge_approve_all`**

Read `legacy/NI/ni_staging_merge.py:330-340` (`merge_files`) for the call order: **master first, then sales with the already-merged master**. Then:
1. `parse_xml` in infrastructure — mirror `xml_canonical.rs`'s event loop (including quick-xml 0.42's separate `GeneralRef` events, see the comment at `:83`) but build `XmlNode` with document-ordered attributes, untrimmed leaf text, cleared container text, line-ending normalization, a single-root requirement, and a `PARSE_FAILED` error on mixed content.
2. `XmlFileReader` in the same file.
3. `merge_approve_all` in application — reads the four paths through the port, runs `merge_master` then `merge_sales`, serializes both with `to_xml_string` (two-space indentation and `UTF-8` declaration are ours by design), assembles `MergeReport`, builds the manifest. **No `std::fs` or `quick-xml` in application.**

- [ ] **Step 4: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml --test merge_parity_tests`
Expected: PASS

- [ ] **Step 5: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): reproduce the approved NI approve-all merge"
```

---

### Task 5: Merged price books and inventory

**Files:**
- Create: `rust/crates/application/src/ni/artifact_merge.rs`, `rust/tests/artifact_merge_tests.rs`
- Modify: `rust/crates/application/src/ni/mod.rs`, `rust/crates/application/src/merge_bundle.rs`, `rust/tests/merge_parity_tests.rs` (the `inputs()` constructor gains `artifacts: None`)
- Test: `rust/tests/artifact_merge_tests.rs`

**Interfaces:**
- Consumes: `XmlNode`/`xml_tree`, `XmlReader`, `Country::Ni` constants `LIST_PRICEBOOK_ID`/`SALE_PRICEBOOK_ID`/`INVENTORY_LIST_ID`.
- Produces:
  - `application::ArtifactInputs { clean_list, clean_sale, clean_inventory, baseline_list, baseline_sale, baseline_inventory: PathBuf }` — six explicit paths; `MergeInputs.artifacts: Option<ArtifactInputs>`. When `None`, behavior and report are exactly Task 4's.
  - `application::ni::artifact_merge::merge_pricebook(clean: &XmlNode, baseline: &XmlNode) -> (XmlNode, PricebookCounts)`
  - `application::ni::artifact_merge::merge_inventory(clean: &XmlNode, baseline: &XmlNode) -> (XmlNode, InventoryCounts)`
  - Rules (approved behavior, `docs/audit/2026-12-02-ni-pricebook-inventory-baseline.md:77-89` and design lines 40-44). **Only `<price-tables>` / `<records>` are touched; headers, roots, and namespaces stay exactly as the baseline has them.** Everything is keyed by `product-id`:
    - Sheet-covered product whose value **differs** from the baseline → updated; count `precios_actualizados` / `stock_actualizados`.
    - Sheet product missing from the baseline → appended at the end of the container in clean-file order; count `precios_agregados` / `stock_agregados`.
    - Everything else in the baseline → byte-preserved; count `precios_preservados` / `stock_preservados`. The three counters per artifact are exhaustive, so they directly explain every output difference (exit-gate line 6).
    - Inventory stock values: when the clean record carries an `<allocation>` and any stock value would change, set the baseline record's `allocation`, `ats` (mirrors allocation) and `perpetual` (`false`), inserting `allocation` before `allocation-timestamp` when the baseline record lacked one (record child order: `allocation`, `allocation-timestamp`, `perpetual`, `preorder-backorder-handling`, `ats`, `on-order`, `turnover`), and **keep the baseline's `allocation-timestamp` and every other child untouched** (decided: import-safety — it is baseline metadata, not a Sheet value, and we change only what the Sheet dictates). When the clean record has no allocation, leave the baseline record completely untouched — the approved "preserve baseline stock when the Sheet stock is empty" policy.
    - New inventory records use the clean record's shape (no `allocation-timestamp`), consistent with clean generation never fabricating timestamps.
  - Output names: `NI-<fecha>-pricebook-list.xml`, `NI-<fecha>-pricebook-sale.xml`, `NI-<fecha>-inventory.xml`, listed in `manifest.artifacts`; the six artifact paths are appended to `manifest.inputs`.
  - `MergeReport.artifacts` — `Option<ArtifactReport>` with `#[serde(skip_serializing_if = "Option::is_none")]`, keys `precios_actualizados`, `precios_agregados`, `precios_preservados`, `stock_actualizados`, `stock_agregados`, `stock_preservados` (Spanish, matching the report's established vocabulary; skipped entirely when no artifact inputs are supplied so Task 4's report test keeps passing).

- [ ] **Step 1: Write the failing tests**

`rust/tests/artifact_merge_tests.rs` — synthetic inputs first (the reference Python has no pricebook/inventory merge to mirror, so these pin the approved behavior):

```rust
#[test]
fn a_differing_sheet_price_updates_the_baseline_amount() { /* actualizados */ }
#[test]
fn an_equal_sheet_price_leaves_the_baseline_record_untouched() { /* preservados: no output difference */ }
#[test]
fn sheet_products_missing_from_the_baseline_are_appended() { /* agregados */ }
#[test]
fn baseline_only_products_are_preserved_byte_for_byte() { /* preservados */ }
#[test]
fn headers_and_roots_are_never_touched() { /* only price-tables/records change */ }
#[test]
fn inventory_allocation_is_updated_when_the_sheet_provides_one() { /* ats mirrors, perpetual false, timestamp kept */ }
#[test]
fn inventory_allocation_is_preserved_when_the_sheet_stock_is_empty() { /* baseline record untouched */ }
#[test]
fn a_new_inventory_record_uses_the_clean_shape_without_a_timestamp() { /* agregados */ }
#[test]
fn the_report_counts_every_category_of_change_and_they_are_exhaustive() { /* 3+3 counters partition the records */ }
```

Then one real-fixture integration test: build the clean artifacts in-test from `fixtures/ni/source/source.xlsx` (Stage 3B's `rows_normalized` on sheets 0 and 1, `priced_products`, `build_list_pricebook`, `build_sale_pricebook`, `inventory_records`, `build_inventory`), parse the baseline from `fixtures/ni/current-bm/ni-{list-price,sale-price,inventory}-1-12-2026.xml` through `XmlFileReader`, merge, and assert dynamically: every Sheet-priced product is present in the output with the Sheet's amount; every baseline product absent from the Sheet keeps its original amount; counts are exhaustive. For inventory this exercises the real stock policy — the Sheet's `ATTR_LIMITE_INVENTARIO` is currently empty, so every Sheet-covered baseline record must keep its baseline allocation and every new Sheet product is added with `perpetual=true` and no `<allocation>`.

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml --test artifact_merge_tests`
Expected: FAIL — the module does not exist.

- [ ] **Step 3: Implement the merge functions and wire them into `merge_approve_all`**

When `inputs.artifacts` is `Some`, read the six paths through the port, run both merges, put the three merged documents in `MergeBundle.artifacts`, the names in `manifest.artifacts`, the six paths in `manifest.inputs`, and the counts in `report.artifacts`. Catalog behavior and the two-file contract are unchanged.

- [ ] **Step 4: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml --test artifact_merge_tests`
Expected: PASS

- [ ] **Step 5: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): merge NI price books and inventory"
```

---

### Task 6: Atomic emission of the merged bundle

**Files:**
- Create: `rust/crates/infrastructure/src/merge_emit.rs`, `rust/tests/merge_bundle_tests.rs`
- Modify: `rust/crates/infrastructure/src/lib.rs`, `rust/crates/infrastructure/Cargo.toml`, `rust/crates/domain/src/run.rs`, `rust/crates/application/src/merge_bundle.rs`, `rust/crates/application/src/generate_clean.rs`, `rust/tests/clean_parity_tests.rs`
- Test: `rust/tests/merge_bundle_tests.rs`

**Interfaces:**
- Consumes: `RunDirectory`, `write_bundle`, `ArtifactManifest` (Stage 2), Task 4/5's `MergeBundle`, `serde_json`.
- Produces:
  - `domain::ArtifactManifest` gains `#[serde(default)] pub reports: Vec<String>` — additive and defaulted, so existing manifests still deserialize and old readers ignore the new key. Construction sites gain `reports: vec![]` (clean flow) or `reports: vec![DECISION_REPORT_FILE]` (merge, where `merge_approve_all` sets it and `merge_emit.rs` writes the file under the same shared `DECISION_REPORT_FILE` const defined in `merge_bundle.rs` — one name, no drift). Rationale: the manifest must distinguish BM imports (`outputs`) from auxiliary files (`reports`), which is exit-gate line 1 made explicit.
  - `infrastructure::merge_emit::emit_merge_bundle(bundle: &MergeBundle, root: &Path, run_id: &str) -> Result<PathBuf, MergeError>` — creates `RunDirectory::create(root, run_id)`, writes the two XML files, the decision report (pretty JSON plus trailing newline, the repo's template convention), and `manifest.json`, then `commit(run_id)` — **the final directory is named after `run_id`**. A failure before `commit` leaves no final directory (RunDirectory has no Drop commit). Error codes from `WriteError`/`RunDirError` are propagated verbatim into `MergeError`.
  - The manifest lists `outputs` as the two XML files, `reports` as `[DECISION_REPORT_FILE]`, and `artifacts` as the three merged artifact names when present, so auxiliary output is always distinguishable from importable output.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn emitting_writes_two_xml_files_one_report_and_the_manifest() {
    /* construct a minimal bundle (two dummy XML files, a report, a manifest
       with reports set), emit, assert the four exact file names exist */
}
#[test]
fn a_failure_before_commit_leaves_no_final_directory() {
    /* emit with run_id = "bad id" (space is invalid) -> INVALID_RUN_ID,
       root.join("bad id") absent */
}
#[test]
fn the_manifest_separates_outputs_from_reports() { /* outputs == 2 xml, reports == [DECISION_REPORT_FILE] */ }
#[test]
fn emitted_bytes_match_the_bundle_exactly() { /* no reformatting on write */ }
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml --test merge_bundle_tests`
Expected: FAIL — `emit_merge_bundle` not found (or the `reports` field missing, which fails compilation — expected).

- [ ] **Step 3: Implement the emitter and the manifest field**

Add the `reports` field to `ArtifactManifest` and update its four construction sites (domain test, `generate_clean.rs`, `clean_parity_tests.rs`, and `merge_bundle.rs` where `merge_approve_all` sets `reports: vec![DECISION_REPORT_FILE]`). Reuse `RunDirectory::create`/`commit` and `write_bundle` unchanged; the only new logic is manifest construction and report serialization. Promote `serde_json` to a regular dependency of `infrastructure`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml --test merge_bundle_tests`
Expected: PASS

- [ ] **Step 5: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace && $cargo build --manifest-path rust/Cargo.toml --release`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): emit the merged bundle atomically"
```

---

### Task 7: Stage 4A verification report

**Files:**
- Create: `docs/audit/2026-12-04-stage4a-merge-engine-verification.md`
- Test: none (documentation task)

**Interfaces:**
- Consumes: Tasks 1-6.
- Produces: the exit-gate evidence document.

- [ ] **Step 1: Write the report**

Record against the in-scope Stage 4 exit-gate lines (`docs/roadmap/2026-12-01-rust-migration-plan.md:111-119`):

| Gate line | Verdict | Evidence |
| --- | --- | --- |
| 1 — exactly two merged importable files; reports are not BM imports | | Task 4 `the_bundle_contains_only_the_two_importable_files`, Task 6 `the_manifest_separates_outputs_from_reports` |
| 2 — approve-all matches the approved NI merge baseline | | the two canonical-parity tests, with the pre-planning SHA-256 identity of the reference run recorded and the canonical-vs-byte rule cited |
| 3 — merged price books/inventory update, add, preserve, and keep baseline stock when Sheet stock is empty | | Task 5's synthetic suite plus the real-fixture integration test against `fixtures/ni/current-bm/*` |
| 4 — decisions/overrides/pending behavior match expected fixtures | | **deferred to Stage 4B** with the reason (manual review UI) |
| 5 — no pending change is silently applied | | approve-all has no pending state by construction (everything is approved explicitly); the pending-change machinery is Stage 4B |
| 6 — decision reports explain every output difference | | `the_decision_report_matches_the_approved_report_values`, Task 5's exhaustive counters |
| 7 — clean generation remains independent and unchanged | | the full workspace battery, all Stage 3 tests green |

Also record: the environment-agnostic input contract; that the three fixture files were promoted from local-only inputs and why (with the flagged-decision outcome); the pre-planning SHA-256 and report-identity verification; the parser semantics decisions (no trim, container text cleared, line-ending normalization, single root, mixed-content rejection); the `allocation-timestamp` keep decision; the `reports` manifest field addition; every deferred item with its owning stage; and the exact commands run with the test count.

- [ ] **Step 2: Run the full gate battery**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace && $cargo build --manifest-path rust/Cargo.toml --release`
Expected: PASS. Record the exact test count in the SDD ledger.

- [ ] **Step 3: Commit**

```bash
git add docs/audit/2026-12-04-stage4a-merge-engine-verification.md
git commit -m "docs: record Stage 4A merge engine verification"
```
