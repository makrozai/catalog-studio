# Stage 3A — NI Clean Catalog Generation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Reproduce the approved NI clean master and sales XML from the canonical workbook in Rust, byte-for-byte equivalent under the canonical XML contract, with no staging behavior anywhere in the path.

**Architecture:** Pure transformation modules in `domain` and `application` turn a `Workbook` into an in-memory `XmlDocument` tree; `infrastructure` serializes that tree to text and writes the bundle. The `GenerateCleanCatalog` use case returns filenames plus content instead of touching the filesystem, so parity tests compare generated output against the frozen baseline with the `canonicalize`/`compare` pair built in Stage 2. Python stays the reference and is read, never modified.

**Tech Stack:** Rust 1.100.1, edition 2024, `quick-xml` 0.42 (already present), `calamine` 0.39.0, `serde`/`serde_json` 1.0.x, `unicode-normalization` for the NFKD step.

**Specs:**
- `docs/superpowers/specs/2026-12-01-rust-catalog-app-design.md` (Domain model, Application use cases, NI output contract, Testing and acceptance)
- `docs/roadmap/2026-12-01-rust-migration-plan.md` Stage 3, work items 1-3 and exit-gate lines 1, 3, 4, 5, 6
- `odd/tasks/project-audit-rust-migration.md`
- `docs/audit/2026-12-01-business-rules-and-parity.md`

**Scope split:** roadmap Stage 3 also carries NI price books/inventory (work item 4-5, exit-gate line 2) and the clean-result UI (work item 6). Those belong to Stage 3B and are explicitly out of scope here. This plan still produces the raw artifact manifest because the exit gate requires repeatable output records.

## Global Constraints

- NI clean generation produces **exactly two** files: `NI-cargaX-master.xml` and `NI-cargaX-sales.xml`. No third artifact, no pricebook, no inventory, no report file inside the clean bundle.
- No staging attribute may appear through the clean path. Staging merge is Stage 4.
- Parity is decided by `canonicalize` + `compare` from Stage 2, never by byte equality: indentation, attribute order, and comments may differ, element/text content may not.
- The approved baselines are read-only: `fixtures/ni/current-generated/NI-cargaX-master.xml` and `fixtures/ni/current-generated/NI-cargaX-sales.xml`.
- Python under `legacy/NI/` is the reference implementation. Read it; never edit it, never call it at test time.
- `fixtures/` stays read-only. Test paths: `/../../../fixtures/...` from `rust/crates/<name>/`, `/../fixtures/...` from the root package.
- Cell values remain displayed strings; no numeric re-typing. Normalization order is fixed by Task 2 and must not be reordered.
- Empty-cell semantics are the exact set `{"", "vacio", "nan"}` after normalization.
- Windows builds require the `VsDevCmd.bat -arch=x64` wrapper (`cargo.cmd`) created in the Stage 3 SDD workspace; bare `cargo` fails.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, and `cargo build --release` pass at every task boundary.
- Test scratch state goes to `std::env::temp_dir()`, never the worktree.

## Review Focus

1. **Comparing generated XML by bytes instead of canonically.** Indentation alone would fail every parity test. Task 1 pins a round-trip test proving the serializer and `canonicalize` agree, and every later parity test goes through `compare`.
2. **Custom-attribute id casing differs by prefix** — `ATTR_*`, `descripcion_*`, `plan_*`, `hogar_*` lowercase the column, while the `CEN_*` loop preserves case, with a rename map and a skip list. Getting this wrong changes only some ids, so parity looks "almost right". Task 4 pins ids for one column of each prefix group.
3. **Normalization order is observable.** `fillna('vacio')` runs before `\n → -` and NFKD stripping, and emptiness is evaluated after all three. Reordering changes values silently. Task 2 pins each step as a separate test plus one combined ordering test.
4. **Category assignment drops products silently.** A path only counts when the full `/`-joined chain exists in the tree; multi-path cells split on `\n`; unmatched paths emit an `AVISO` and skip. Task 7 pins matched, multi-path, and unmatched cases with their finding codes.
5. **Price handling has three interacting rules**: `PAYMENT_TERM == '18'` filtered as text, `formatear_precio` normalizing `1,234.5`/`1234,5` to `1234.50`, and `PRECIO_FIJO_OPCION` (`666.00`) overriding `OFFER_PRICE`. Task 5 pins all three together.

---

## File structure

### Create

```text
rust/crates/domain/src/xml.rs              # XmlNode, XmlDocument, escaping
rust/crates/domain/src/normalize.rs        # cell normalization pipeline
rust/crates/domain/src/product.rs          # ProductRow, CategoryRow, OptionRow views
rust/crates/countries/src/ni_rules.rs      # NI constants: prices, prefixes, maps, images
rust/crates/application/src/ni/mod.rs      # ni module root
rust/crates/application/src/ni/rows.rs     # dedup + category path derivation
rust/crates/application/src/ni/attributes.rs # custom attribute mapping
rust/crates/application/src/ni/options.rs  # product/shared options + price formatting
rust/crates/application/src/ni/master.rs   # master document builder
rust/crates/application/src/ni/sales.rs    # category tree + sales document builder
rust/crates/application/src/generate_clean.rs # GenerateCleanCatalog use case
rust/crates/infrastructure/src/xml_write.rs  # XmlDocument -> String, bundle writer
rust/crates/application/tests/normalize_tests.rs
rust/crates/application/tests/attribute_tests.rs
rust/crates/application/tests/option_tests.rs
rust/crates/application/tests/ni_master_tests.rs
rust/crates/application/tests/ni_sales_tests.rs
rust/tests/clean_parity_tests.rs           # end-to-end parity against frozen baselines
docs/audit/2026-12-02-stage3a-ni-clean-verification.md
```

### Modify

- `rust/crates/domain/src/lib.rs`, `rust/crates/countries/src/lib.rs`, `rust/crates/application/src/lib.rs`, `rust/crates/infrastructure/src/lib.rs` — module and re-export wiring.
- `rust/Cargo.toml` — add `unicode-normalization` to `catalog-domain`.

---

## Task Right-Sizing note

Nine tasks. Each ends in an independently testable deliverable with its own commit; the two parity tasks (6 and 7) are the gate.

---

### Task 1: XML document model and serializer

**Files:**
- Create: `rust/crates/domain/src/xml.rs`, `rust/crates/infrastructure/src/xml_write.rs`
- Modify: `rust/crates/domain/src/lib.rs`, `rust/crates/infrastructure/src/lib.rs`
- Test: unit tests inside both files

**Interfaces:**
- Consumes: nothing.
- Produces:
  - `domain::xml::XmlNode { name: String, attributes: Vec<(String, String)>, children: Vec<XmlNode>, text: String }`.
  - `domain::xml::XmlDocument { declaration: bool, root: XmlNode }`.
  - `XmlNode::new(name)`, `XmlNode::text_node(name, text)`, `XmlNode::child(&mut self, node)`, `XmlNode::attr(&mut self, key, value)`.
  - `infrastructure::xml_write::to_xml_string(&XmlDocument) -> String` emitting `<?xml version="1.0" encoding="UTF-8"?>` when `declaration` is set, 2-space indentation, and escaping `&`, `<`, `>`, `"`, `'` in text and attribute values.
  - `infrastructure::xml_write::write_bundle(dir: &Path, files: &[(String, String)]) -> Result<Vec<PathBuf>, WriteError>` with `WriteError` codes `INVALID_FILENAME` (rejects anything that is not a single normal component) and `WRITE_FAILED`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn serializer_escapes_reserved_characters() {
    let mut root = XmlNode::new("product");
    root.attr("name", "a<b & \"c\"");
    root.child(XmlNode::text_node("description", "5 < 6 & 7"));
    let xml = to_xml_string(&XmlDocument { declaration: true, root });
    assert!(xml.contains("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
    assert!(xml.contains("name=\"a&lt;b &amp; &quot;c&quot;\""));
    assert!(xml.contains("5 &lt; 6 &amp; 7"));
    let canonical = canonicalize(&xml).unwrap();
    assert_eq!(canonical.roots[0].name, "product");
    assert_eq!(canonical.roots[0].attributes["name"], "a<b & \"c\"");
    assert_eq!(canonical.roots[0].children[0].text, "5 < 6 & 7");
}

#[test]
fn serializer_and_canonicalizer_agree_after_a_reparse_round_trip() {
    let doc = sample_document();
    let first = canonicalize(&to_xml_string(&doc)).unwrap();
    let reparsed = canonicalize(&to_xml_string(&first_document(&first))).unwrap();
    assert!(compare(&first, &reparsed).equal);
}

#[test]
fn write_bundle_rejects_traversal_filenames() {
    let dir = std::env::temp_dir().join(format!("bundle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let err = write_bundle(&dir, &[("../escape.xml".into(), "<r/>".into())]).unwrap_err();
    assert_eq!(err.code(), "INVALID_FILENAME");
    let written = write_bundle(&dir, &[("a.xml".into(), "<r/>".into())]).unwrap();
    assert_eq!(written.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}
```

The three helpers (`sample_document`, `first_document`, and the `canonicalize`/`compare` imports) live in the test module; `first_document` rebuilds an `XmlDocument` from a `CanonicalDocument` so the round trip exercises both directions.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-domain --lib && cargo test --manifest-path rust/Cargo.toml -p catalog-infrastructure`
Expected: FAIL — `XmlNode` not found.

- [ ] **Step 3: Implement the model and serializer**

`to_xml_string` indents children with two spaces and always closes elements explicitly; `canonicalize` must then treat the output as equivalent to any other indentation of the same tree.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-domain --lib && cargo test --manifest-path rust/Cargo.toml -p catalog-infrastructure`
Expected: PASS

- [ ] **Step 5: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): add XML document model and serializer"
```

---

### Task 2: Cell normalization pipeline

**Files:**
- Create: `rust/crates/domain/src/normalize.rs`, `rust/crates/application/tests/normalize_tests.rs`
- Modify: `rust/crates/domain/src/lib.rs`, `rust/Cargo.toml` (add `unicode-normalization`)
- Test: `rust/crates/application/tests/normalize_tests.rs`

**Interfaces:**
- Consumes: `CellValue`, `Worksheet` (Task 2 of Stage 2).
- Produces:
  - `domain::normalize::FILL_COLUMNS: [&str; 11]` — the exact eleven columns Python fills, taken from `legacy/NI/ni_core_cabecera_master_sales.py:184-194`.
  - `domain::normalize::PANDAS_NA` (private) — pandas' default `na_values`, matched exactly. `pd.read_csv(dtype=str)` turns a cell holding one of them into NaN **before** any cleaning, so `normalize_cell` must apply that conversion first. Evidence: the NI fixture contains exactly three `N/A` cells, all in `ATTR_TECHSPECH_ENTRETENIMIENTO_CAMARA_TRASERA` (rows 64-66), which are not fill columns and must end up empty rather than as the literal text `N/A`.
  - `domain::normalize::normalize_cell(column: &str, raw: &str) -> String` applying, **in this order**: (1) pandas NA conversion — if `raw` is an NA literal, return `"vacio"` when `column` is in `FILL_COLUMNS`, otherwise an empty string; (2) for the five `TEXT_COLUMNS` (`NAME`, `DESCRIPTION`, `ATTR_CHARS_EXT_A_DESC`, `ATTR_CHARS_EXT_B_DESC`, `ATTR_CHARS_EXT_C_DESC`) replace `\n` with `-`; (3) for those same five columns run NFKD and keep ASCII only, matching Python's `normalize('NFKD').encode('ascii', errors='ignore')`.
  - `domain::normalize::is_empty(value: &str) -> bool` — trims, lowercases, then matches `"" | "vacio" | "nan"`, mirroring `es_vacio` at `legacy/NI/ni_core_master_sales.py:21-25`.
  - `domain::normalize::normalize_row(headers: &[String], row: &[CellValue]) -> Vec<String>` mapping every cell through `normalize_cell`, padded or truncated to the header width.

- [ ] **Step 1: Write the failing tests**

`rust/crates/application/tests/normalize_tests.rs`:

```rust
#[test]
fn fill_columns_receive_the_vacio_marker_before_other_steps() {
    assert_eq!(normalize_cell("NAME", ""), "vacio");
    assert_eq!(normalize_cell("NAME", "Galaxy"), "Galaxy");
    assert_eq!(normalize_cell("ITEM_CODE", ""), "");
}

#[test]
fn newline_and_diacritics_are_stripped_only_on_text_columns() {
    assert_eq!(normalize_cell("NAME", "línea\nde\nlínea"), "linea-de-linea");
    assert_eq!(normalize_cell("DESCRIPTION", "Café"), "Cafe");
    assert_eq!(normalize_cell("KEYWORDS", "Café\ncon"), "Café\ncon");
}

#[test]
fn emptiness_is_evaluated_after_normalization() {
    assert!(is_empty(""));
    assert!(is_empty("vacio"));
    assert!(is_empty("nan"));
    assert!(!is_empty("0"));
    assert!(!is_empty("false"));
}

#[test]
fn row_normalization_keeps_column_count() {
    let headers = vec!["ITEM_CODE".into(), "NAME".into(), "KEYWORDS".into()];
    let row = vec![
        CellValue::Text("A-1".into()),
        CellValue::Text("x\ny".into()),
        CellValue::Empty,
    ];
    assert_eq!(normalize_row(&headers, &row), vec!["A-1", "x-y", ""]);
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-application --test normalize_tests`
Expected: FAIL — `normalize_cell` not found.

- [ ] **Step 3: Implement the pipeline**

Read `legacy/NI/ni_core_cabecera_master_sales.py:180-206` and `legacy/NI/ni_core_master_sales.py:10-25` to copy the exact eleven column names and the emptiness set; do not guess them. Add `unicode-normalization` with `cargo add unicode-normalization --manifest-path rust/crates/domain/Cargo.toml` and record the resolved version in the ledger.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-application --test normalize_tests`
Expected: PASS

- [ ] **Step 5: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): port NI cell normalization"
```

---

### Task 3: Row views, duplicate handling, and category path derivation

**Files:**
- Create: `rust/crates/domain/src/product.rs`, `rust/crates/countries/src/ni_rules.rs`, `rust/crates/application/src/ni/{mod,rows}.rs`, `rust/crates/application/tests/rows_tests.rs`
- Modify: `rust/crates/domain/src/lib.rs`, `rust/crates/countries/src/lib.rs`, `rust/crates/application/src/lib.rs`
- Test: `rust/crates/application/tests/rows_tests.rs`

**Interfaces:**
- Consumes: `Workbook`, `normalize_row` (Task 2).
- Produces:
  - `domain::product::ProductRow` — a `Vec<String>` row plus a `HashMap<String, String>` column index for O(1) lookup, built by `ProductRow::from_cells(headers, cells)`.
  - `application::ni::rows::dedup_by(rows: Vec<ProductRow>, key: &str) -> (Vec<ProductRow>, Vec<&'static str>)` keeping the first occurrence and returning the dropped keys, mirroring `legacy/NI/ni_core_cabecera_master_sales.py:123-129`.
  - `application::ni::rows::derive_category_code(row: &ProductRow) -> String` — non-empty `CATEGORY_CODE` wins, otherwise join non-empty `CATEGORIA TELV2` / `SUBCATEGORIA TELV2` / `CATEGORIA TERCER NIVEL` with `/`, per `legacy/NI/ni_core_cabecera_master_sales.py:132-152`.
  - `countries::ni_rules::NiRules { currency: &'static str, master_catalog: &'static str, sales_catalog: &'static str, payment_term: &'static str, fixed_option_price: &'static str, prln_price: &'static str, image_base_path: &'static str }` and `countries::ni_rules::RULES: NiRules`. This is **separate** from `ni::SPEC`, which stays the `CountrySpec` used by inspection; do not add these fields to `CountrySpec`.
  - Test-file helper used by Tasks 3-7: `fn product_row(pairs: &[(&str, &str)]) -> ProductRow` building a row from column/value pairs (declare it in each test file that needs it).

- [ ] **Step 1: Write the failing tests**

`rust/crates/application/tests/rows_tests.rs`:

```rust
#[test]
fn duplicate_item_codes_keep_the_first_row_and_report_the_dropped_keys() {
    let rows = vec![product_row(&[("ITEM_CODE", "A"), ("NAME", "first")]), product_row(&[("ITEM_CODE", "A"), ("NAME", "second")]), product_row(&[("ITEM_CODE", "B"), ("NAME", "other")])];
    let (kept, dropped) = dedup_by(rows, "ITEM_CODE");
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[0].get("NAME"), Some("first"));
    assert_eq!(dropped, vec!["A"]);
}

#[test]
fn explicit_category_code_wins_over_derived_levels() {
    let row = product_row(&[("CATEGORY_CODE", "telefonos/pospago"), ("CATEGORIA TELV2", "otra"), ("SUBCATEGORIA TELV2", "x")]);
    assert_eq!(derive_category_code(&row), "telefonos/pospago");
}

#[test]
fn missing_category_code_joins_non_empty_levels_with_slash() {
    let row = product_row(&[("CATEGORY_CODE", ""), ("CATEGORIA TELV2", "telefonos"), ("SUBCATEGORIA TELV2", ""), ("CATEGORIA TERCER NIVEL", "gama-alta")]);
    assert_eq!(derive_category_code(&row), "telefonos/gama-alta");
}

#[test]
fn ni_rules_carry_the_approved_constants() {
    assert_eq!(ni_rules::RULES.currency, "NIO");
    assert_eq!(ni_rules::RULES.master_catalog, "NI_master_catalog");
    assert_eq!(ni_rules::RULES.sales_catalog, "NI_catalog_storefront");
    assert_eq!(ni_rules::RULES.fixed_option_price, "666.00");
    assert_eq!(ni_rules::RULES.prln_price, "60.00");
    assert_eq!(ni_rules::RULES.payment_term, "18");
    assert_eq!(ni_rules::RULES.image_base_path, "/");
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-application --test rows_tests`
Expected: FAIL — `dedup_by` not found.

- [ ] **Step 3: Implement row views and NI rules**

Port `legacy/NI/ni_core_cabecera_master_sales.py:123-152` exactly, including its warning text as a stable code (`ROW_DUPLICATE_ITEM`). Populate `ni_rules.rs` from the constants listed at `legacy/NI/ni_core_cabecera_master_sales.py:4-33` and `legacy/NI/ni_core_master_sales.py:1058-1084`; cite those lines in a code comment.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-application --test rows_tests`
Expected: PASS

- [ ] **Step 5: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): add NI row views, dedup, and category derivation"
```

---

### Task 4: Custom attribute mapping

**Files:**
- Create: `rust/crates/application/src/ni/attributes.rs`, `rust/crates/application/tests/attribute_tests.rs`
- Modify: `rust/crates/application/src/ni/mod.rs`, `rust/crates/countries/src/ni_rules.rs`
- Test: `rust/crates/application/tests/attribute_tests.rs`

**Interfaces:**
- Consumes: `ProductRow`, `normalize_row` (Tasks 2-3).
- Produces:
  - `application::ni::attributes::collect_attributes(row: &ProductRow) -> Vec<(String, AttributeValue)>` where `AttributeValue` is `Text(String) | Bool(bool) | List(Vec<String>) | BareTag`.
  - Prefix rules from `legacy/NI/ni_core_master_sales.py:633-761`:
    - prefixes `ATTR_`, `CEN_`, `descripcion_`, `plan_`, `hogar_` (list from `legacy/NI/ni_core_cabecera_master_sales.py:35-43`);
    - id is the lowercased column except the `CEN_` loop, which preserves the column's own case;
    - skip `category_code`, `attr_conf_esim`, `attr_conf_tipo_sim`;
    - rename `c_cen_esim_support` → `cen_esim_support`;
    - suppress `cen_color`, `cen_storage`, `cen_modality` inside the `CEN_` loop;
    - empty → `BareTag`;
    - modality and tipoproducto go through the code maps at `legacy/NI/ni_core_master_sales.py:655-685`;
    - list attributes split on bullets and newlines (`legacy/NI/ni_core_master_sales.py:302`);
    - `Yes`/`No` → `Bool` (`legacy/NI/ni_core_master_sales.py:347`);
    - `cenDataSheet` HTML is always appended (`legacy/NI/ni_core_master_sales.py:761`).

- [ ] **Step 1: Write the failing tests**

`rust/crates/application/tests/attribute_tests.rs`:

```rust
#[test]
fn attribute_ids_follow_the_prefix_specific_casing_rules() {
    let row = product_row(&[
        ("ATTR_CONF_TIPOPRODUCTO", "EQUIPO"),
        ("CEN_ScreenSize", "6.5"),
        ("descripcion_promocion_larga_1", "3 meses"),
        ("c_cen_esim_support", "true"),
    ]);
    let ids: Vec<String> = collect_attributes(&row).iter().map(|(id, _)| id.clone()).collect();
    assert!(ids.contains(&"attr_conf_tipoproducto".to_string()));
    assert!(ids.contains(&"CEN_ScreenSize".to_string()));
    assert!(ids.contains(&"descripcion_promocion_larga_1".to_string()));
    assert!(ids.contains(&"cen_esim_support".to_string()));
}

#[test]
fn skipped_and_suppressed_columns_never_emit() {
    let row = product_row(&[
        ("category_code", "telefonos"),
        ("attr_conf_esim", "true"),
        ("attr_conf_tipo_sim", "nano"),
        ("cen_color", "Rojo"),
        ("cen_storage", "128"),
        ("cen_modality", "PREPAGO"),
    ]);
    assert!(collect_attributes(&row).is_empty());
}

#[test]
fn empty_values_become_bare_tags_and_yes_no_becomes_bool() {
    let row = product_row(&[("ATTR_CONF_ESIM_ALT", ""), ("ATTR_CONF_OBLIGATORIO", "Yes")]);
    let attributes = collect_attributes(&row);
    assert_eq!(attributes[0].1, AttributeValue::BareTag);
    assert_eq!(attributes[1].1, AttributeValue::Bool(true));
}

#[test]
fn list_attributes_split_on_bullets_and_newlines() {
    let row = product_row(&[("ATTR_CHARS_MAIN_COLOR", "Rojo\nAzul • Verde")]);
    let attributes = collect_attributes(&row);
    assert_eq!(attributes[0].1, AttributeValue::List(vec!["Rojo".into(), "Azul".into(), "Verde".into()]));
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-application --test attribute_tests`
Expected: FAIL — `collect_attributes` not found.

- [ ] **Step 3: Implement the mapping**

Read `legacy/NI/ni_core_master_sales.py:633-761` end to end before writing code; it is the authority for loop order, casing, renames, and the two code maps. Emit attributes in column order so serialization order matches the baseline's canonical attribute set.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-application --test attribute_tests`
Expected: PASS

- [ ] **Step 5: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): port NI custom attribute mapping"
```

---

### Task 5: Prices and product options

**Files:**
- Create: `rust/crates/application/src/ni/options.rs`, `rust/crates/application/tests/option_tests.rs`
- Modify: `rust/crates/application/src/ni/mod.rs`
- Test: `rust/crates/application/tests/option_tests.rs`

**Interfaces:**
- Consumes: `ProductRow`, `ni_rules::RULES` (Tasks 3-4).
- Produces:
  - `application::ni::options::format_price(raw: &str) -> Option<String>` — normalizes `1,234.5` and `1234,5` to `1234.50`, returns `None` for empty/unparseable, per `legacy/NI/ni_core_master_sales.py:34-46`.
  - `application::ni::options::effective_option_price(row: &ProductRow, rules: &NiRules) -> Option<String>` — returns `rules.fixed_option_price` when configured, otherwise `format_price(row.get("OFFER_PRICE"))`.
  - `application::ni::options::phone_options(row, relations) -> Vec<OptionValue>` and `plan_options(row, relations) -> Vec<OptionValue>` implementing the `PAYMENT_TERM == "18"` text filter, the `PRECIO_FIJO_OPCION` (`666.00`) override, and the missing-price omission with a finding, per `legacy/NI/ni_core_master_sales.py:763-902`.
  - `application::ni::options::shared_options() -> Vec<OptionValue>` returning `PRLN = 60.00`, `PPLN`, `PPR`, `PCELN`, `PCERP`, `PSELN`, `PSER = 0.00`, and `mesesContrato = 18`, per `legacy/NI/ni_core_master_sales.py:1058-1084`.
  - `OptionValue { id: String, name: String, price: String, list_id: Option<String> }`.

- [ ] **Step 1: Write the failing tests**

`rust/crates/application/tests/option_tests.rs`:

```rust
#[test]
fn price_formatting_normalizes_both_thousand_and_decimal_separators() {
    assert_eq!(format_price("1,234.5"), Some("1234.50".into()));
    assert_eq!(format_price("1234,5"), Some("1234.50".into()));
    assert_eq!(format_price("1000"), Some("1000.00".into()));
    assert_eq!(format_price(""), None);
}

#[test]
fn fixed_option_price_overrides_offer_price_when_configured() {
    assert_eq!(ni_rules::RULES.fixed_option_price, "666.00");
    let row = product_row(&[("ITEM_CODE", "A"), ("OFFER_PRICE", "999")]);
    assert_eq!(
        effective_option_price(&row, &ni_rules::RULES),
        Some("666.00".into())
    );
}

#[test]
fn only_payment_term_18_relations_are_used() {
    let relations = vec![
        relation(&[("ITEM_CODE", "A"), ("PLAN_CODE", "P1"), ("PAYMENT_TERM", "18")]),
        relation(&[("ITEM_CODE", "A"), ("PLAN_CODE", "P2"), ("PAYMENT_TERM", "12")]),
    ];
    let options = phone_options(&product_row(&[("ITEM_CODE", "A"), ("OFFER_PRICE", "1000")]), &relations);
    assert_eq!(options.len(), 1);
    assert_eq!(options[0].list_id.as_deref(), Some("P1"));
}

#[test]
fn shared_options_match_the_approved_values() {
    let options = shared_options();
    let prln = options.iter().find(|option| option.id == "PRLN").unwrap();
    assert_eq!(prln.price, "60.00");
    let zero_ids: Vec<&str> = options.iter().filter(|option| option.price == "0.00").map(|option| option.id.as_str()).collect();
    assert_eq!(zero_ids, vec!["PPLN", "PPR", "PCELN", "PCERP", "PSELN", "PSER"]);
    assert!(options.iter().any(|option| option.id == "mesesContrato" && option.price == "18"));
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-application --test option_tests`
Expected: FAIL — `format_price` not found.

- [ ] **Step 3: Implement prices and options**

Read `legacy/NI/ni_core_master_sales.py:34-46`, `:763-902`, and `:1058-1084`. Preserve the omission-with-finding behavior for a missing price: it becomes a `ValidationFinding` with code `OPTION_PRICE_MISSING` (Warning) and consequence "the option is left out of the master output".

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-application --test option_tests`
Expected: PASS

- [ ] **Step 5: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): port NI price and option rules"
```

---

### Task 6: Master document generation and parity

**Files:**
- Create: `rust/crates/application/src/ni/master.rs`, `rust/crates/application/tests/ni_master_tests.rs`
- Modify: `rust/crates/application/src/ni/mod.rs`
- Test: `rust/crates/application/tests/ni_master_tests.rs`

**Interfaces:**
- Consumes: everything from Tasks 1-5.
- Produces:
  - `application::ni::master::build_master(workbook: &Workbook, spec: &CountrySpec) -> Result<(XmlNode, ValidationReport), GenerateError>` returning the `<catalog>` root for `NI_master_catalog`.
  - `application::GenerateError { code: &'static str, message: String }` with `fn code(&self)`, defined **here** (first task that needs it) with codes `READ_FAILED`, `UNSUPPORTED_COUNTRY`, `BUILD_FAILED`. Task 9 consumes it instead of redefining it.
  - Warning codes emitted: `ROW_DUPLICATE_ITEM`, `OPTION_PRICE_MISSING`, `CATEGORY_PATH_UNMATCHED`, `CATEGORY_ROW_INVALID`, `IMAGE_UNVERIFIED` — each with `consequence` and `remediation` copied from the Python `AVISO` text's effect (`legacy/NI/ni_core_master_sales.py` and `legacy/NI/ni_core_category_sales.py:242`).

- [ ] **Step 1: Write the failing test**

`rust/crates/application/tests/ni_master_tests.rs`:

```rust
const NI_SOURCE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures/ni/source/source.xlsx");
const NI_MASTER_BASELINE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures/ni/current-generated/NI-cargaX-master.xml");

#[test]
fn generated_master_matches_the_approved_baseline_canonically() {
    let workbook = CalamineReader.read(Path::new(NI_SOURCE)).unwrap();
    let (root, _findings) = build_master(&workbook, countries::spec(Country::Ni)).unwrap();
    let generated = to_xml_string(&XmlDocument { declaration: true, root });
    let baseline = std::fs::read_to_string(NI_MASTER_BASELINE).unwrap();
    let report = compare(&canonicalize(&generated).unwrap(), &canonicalize(&baseline).unwrap());
    assert!(report.equal, "differences: {:#?}", report.differences);
}
```

- [ ] **Step 2: Run tests to verify it fails**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-application --test ni_master_tests`
Expected: FAIL — `build_master` not found.

- [ ] **Step 3: Implement the master builder**

Read `legacy/NI/ni_core_master_sales.py:48-1094` and `legacy/NI/ni_core_cabecera_master_sales.py:80-213` in that order: header, parent products, child products (attributes and options), shared options, image groups, write. Use `XmlNode` directly; do not format strings by hand.

- [ ] **Step 4: Pin the image conventions**

Add a test in `ni_master_tests.rs` covering `legacy/NI/ni_core_cabecera_master_sales.py:10-18` and `legacy/NI/ni_core_master_sales.py:157-180, 218-221`:

```rust
#[test]
fn images_use_the_internal_location_convention() {
    let rules = &ni_rules::RULES;
    assert_eq!(rules.image_base_path, "/");
    // No external base URL and no check URL are configured for NI clean, so
    // only the fixed convention groups are emitted and every image carries
    // <internal-location>; no verification finding is produced for them.
    let (root, findings) = build_master(&fixture_workbook(), countries::spec(Country::Ni)).unwrap();
    let xml = to_xml_string(&XmlDocument { declaration: true, root });
    assert!(xml.contains("<internal-location>"));
    assert!(!xml.contains("<external-url>"));
    assert!(!findings.codes().contains(&"IMAGE_UNVERIFIED"));
}
```

- [ ] **Step 5: Run the parity test and triage**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-application --test ni_master_tests`
Expected: PASS. If it fails, record the **first three** `ComparisonReport.differences` verbatim in the SDD ledger and fix the builder against the cited Python line. Never weaken `compare` or edit the baseline to make it pass.

- [ ] **Step 6: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): generate NI master with baseline parity"
```

---

### Task 7: Sales document generation and parity

**Files:**
- Create: `rust/crates/application/src/ni/sales.rs`, `rust/crates/application/tests/ni_sales_tests.rs`
- Modify: `rust/crates/application/src/ni/mod.rs`
- Test: `rust/crates/application/tests/ni_sales_tests.rs`

**Interfaces:**
- Consumes: Tasks 1-6.
- Produces:
  - `application::ni::sales::build_sales(workbook: &Workbook, spec: &CountrySpec) -> Result<(XmlNode, ValidationReport), GenerateError>` returning the `<catalog>` root for `NI_catalog_storefront`.
  - `application::ni::sales::valid_category_rows(rows) -> (Vec<CategoryRow>, Vec<ValidationFinding>)` implementing the discard rules at `legacy/NI/ni_core_category_sales.py:196-238`.
  - `application::ni::sales::assign_products(categories, products) -> (Vec<Assignment>, Vec<ValidationFinding>)` implementing multi-path split on `\n`, exact path matching, one `primary-flag` per product, and pruning of unused deduced branches (`legacy/NI/ni_core_category_sales.py:247-288, 350-429`).

- [ ] **Step 1: Write the failing test**

`rust/crates/application/tests/ni_sales_tests.rs`:

```rust
const NI_SOURCE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures/ni/source/source.xlsx");
const NI_SALES_BASELINE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures/ni/current-generated/NI-cargaX-sales.xml");

#[test]
fn generated_sales_matches_the_approved_baseline_canonically() {
    let workbook = CalamineReader.read(Path::new(NI_SOURCE)).unwrap();
    let (root, _findings) = build_sales(&workbook, countries::spec(Country::Ni)).unwrap();
    let generated = to_xml_string(&XmlDocument { declaration: true, root });
    let baseline = std::fs::read_to_string(NI_SALES_BASELINE).unwrap();
    let report = compare(&canonicalize(&generated).unwrap(), &canonicalize(&baseline).unwrap());
    assert!(report.equal, "differences: {:#?}", report.differences);
}
```

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-application --test ni_sales_tests`
Expected: FAIL — `build_sales` not found.

- [ ] **Step 3: Implement the sales builder**

Read `legacy/NI/ni_core_category_sales.py:9-420`. Preserve refinement definitions and cutoffs at `:37-154` exactly.

- [ ] **Step 4: Add assignment behavior tests**

Add tests pinning: a matched single path assigns; a two-line cell assigns both paths with exactly one `primary-flag`; an unmatched path yields `CATEGORY_PATH_UNMATCHED` and no assignment; an invalid `CATEGORY_SALES` row yields `CATEGORY_ROW_INVALID` and is discarded.

- [ ] **Step 5: Run the parity test and triage**

Run: `cargo test --manifest-path rust/Cargo.toml -p catalog-application --test ni_sales_tests`
Expected: PASS. On failure, record the first three differences in the ledger and fix against the cited Python lines.

- [ ] **Step 6: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): generate NI sales with baseline parity"
```

---

### Task 8: Findings parity, determinism, and the clean-path guarantee

**Files:**
- Create: `rust/tests/clean_parity_tests.rs`
- Test: that file

**Interfaces:**
- Consumes: `build_master` and `build_sales` (Tasks 6-7), `CalamineReader`, `countries::spec`. Task 9 later replaces the local helper with `GenerateCleanCatalog::run`.
- Produces: assertions only — no new API, plus two test-local helpers (`generate_clean`, `allowed_clean_codes`).

- [ ] **Step 1: Write the failing tests**

`rust/tests/clean_parity_tests.rs`:

```rust
const NI_SOURCE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/ni/source/source.xlsx");

struct TestBundle {
    files: Vec<(String, String)>,
    findings: ValidationReport,
}

fn canonical_hashes(files: &[(String, String)]) -> Vec<u64> {
    files
        .iter()
        .map(|(_, body)| {
            let canonical = canonicalize(body).unwrap();
            let mut hasher = DefaultHasher::new();
            format!("{canonical:?}").hash(&mut hasher);
            hasher.finish()
        })
        .collect()
}

fn generate_clean() -> TestBundle {
    let workbook = CalamineReader.read(Path::new(NI_SOURCE)).unwrap();
    let spec = countries::spec(Country::Ni);
    let (master, master_findings) = build_master(&workbook, spec).unwrap();
    let (sales, sales_findings) = build_sales(&workbook, spec).unwrap();
    let mut findings = master_findings;
    findings.findings.extend(sales_findings.findings);
    TestBundle {
        files: vec![
            ("NI-cargaX-master.xml".into(), to_xml_string(&XmlDocument { declaration: true, root: master })),
            ("NI-cargaX-sales.xml".into(), to_xml_string(&XmlDocument { declaration: true, root: sales })),
        ],
        findings,
    }
}

#[test]
fn two_runs_produce_identical_canonical_output() {
    assert_eq!(
        canonical_hashes(&generate_clean().files),
        canonical_hashes(&generate_clean().files)
    );
}

#[test]
fn clean_bundle_contains_exactly_the_two_required_files() {
    let mut names: Vec<&str> = generate_clean().files.iter().map(|(name, _)| name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, vec!["NI-cargaX-master.xml", "NI-cargaX-sales.xml"]);
}

#[test]
fn no_staging_attribute_reaches_the_clean_output() {
    for (name, content) in &generate_clean().files {
        assert!(!content.to_lowercase().contains("staging"), "{name} leaked staging content");
    }
}

#[test]
fn findings_match_the_baseline_warning_set() {
    let codes = generate_clean().findings.codes();
    assert!(
        codes.iter().all(|code| allowed_clean_codes().contains(code)),
        "unexpected finding codes: {codes:?}"
    );
}
```

`canonical_hashes` is a free function over the file list so Task 9 can reuse it unchanged after `generate_clean()` starts returning `CleanBundle`.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml --test clean_parity_tests`
Expected: FAIL — `build_master` not found.

- [ ] **Step 3: Implement the helpers**

`generate_clean()` assembles the two files from `build_master` + `build_sales` exactly as the use case in Task 9 will; keeping it local here lets the guarantees be pinned before the use case exists. `allowed_clean_codes()` is the exact set Tasks 6-7 can emit; pin it as a `const` in the test file so an unexpected new code fails loudly.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml --test clean_parity_tests`
Expected: PASS

- [ ] **Step 5: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "test(rust): pin clean bundle shape, determinism, and findings"
```

---

### Task 9: GenerateCleanCatalog use case, manifest, and Stage 3A verification

**Files:**
- Create: `rust/crates/application/src/generate_clean.rs`, `docs/audit/2026-12-02-stage3a-ni-clean-verification.md`
- Modify: `rust/crates/application/src/lib.rs`, `rust/src/lib.rs`, `rust/tests/clean_parity_tests.rs`
- Test: `rust/tests/clean_parity_tests.rs` (switch helpers to the use case)

**Interfaces:**
- Consumes: Tasks 1-8, including `GenerateError` already defined in Task 6.
- Produces:
  - `application::GenerateCleanCatalog` with `fn run(reader: &dyn WorkbookReader, spec: &CountrySpec, path: &Path, run_id: &str) -> Result<CleanBundle, GenerateError>`.
  - `CleanBundle { files: Vec<(String, String)>, findings: ValidationReport, manifest: ArtifactManifest }` where `manifest.flow` is `"clean"` and `manifest.outputs` lists the two filenames.
  - Root package helper `pub fn write_clean_bundle(dir: &Path, bundle: &CleanBundle) -> Result<Vec<PathBuf>, WriteError>` delegating to `infrastructure::xml_write::write_bundle`, which already exists from Task 1.

- [ ] **Step 1: Write the failing tests**

Extend `rust/tests/clean_parity_tests.rs`:

```rust
#[test]
fn manifest_records_both_outputs_and_the_input_path() {
    let bundle = GenerateCleanCatalog::run(
        &CalamineReader,
        countries::spec(Country::Ni),
        Path::new(NI_SOURCE),
        "run-1",
    )
    .unwrap();
    assert_eq!(bundle.manifest.flow, "clean");
    assert_eq!(bundle.manifest.country, Country::Ni);
    assert_eq!(bundle.manifest.outputs, vec!["NI-cargaX-master.xml".to_string(), "NI-cargaX-sales.xml".to_string()]);
    assert!(bundle.manifest.inputs[0].ends_with("source.xlsx"));
}

#[test]
fn unsupported_country_is_reported_not_fabricated() {
    let err = GenerateCleanCatalog::run(&CalamineReader, countries::spec(Country::Gt), Path::new("x.xlsx"), "run-1").unwrap_err();
    assert_eq!(err.code(), "UNSUPPORTED_COUNTRY");
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml --test clean_parity_tests`
Expected: FAIL — `GenerateCleanCatalog` not found.

- [ ] **Step 3: Implement the use case**

Wire `InspectWorkbook`-style ports: read through `WorkbookReader`, call `build_master` and `build_sales`, assemble the two `(filename, content)` pairs, build the `ArtifactManifest`, and return. GT returns `UNSUPPORTED_COUNTRY` because `spec.source_available` is false.

- [ ] **Step 4: Point Task 8 helpers at the use case and re-run everything**

Replace the helper with `fn generate_clean() -> CleanBundle { GenerateCleanCatalog::run(&CalamineReader, countries::spec(Country::Ni), Path::new(NI_SOURCE), "run-1").unwrap() }`, delete the now-unused `TestBundle` struct, and leave `canonical_hashes` unchanged. Run `cargo test --manifest-path rust/Cargo.toml --workspace`.

- [ ] **Step 5: Write `docs/audit/2026-12-02-stage3a-ni-clean-verification.md`**

Record against each in-scope Stage 3 exit-gate line: exactly two files (test), raw master/sales match the approved baseline canonically (Tasks 6-7), validation findings and consequences match (Task 8 `allowed_clean_codes`), no staging attribute through the clean path (Task 8), repeated runs identical (Task 8). List the deferred items — NI price books/inventory, clean-result UI, staging merge — and name Stage 3B/Stage 4 as their owners. Record `unicode-normalization`'s resolved version and any Python line ranges you could not reproduce exactly.

- [ ] **Step 6: Run the full gate battery**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace && cargo build --manifest-path rust/Cargo.toml --release`
Expected: PASS. Record the exact test count in the SDD ledger.

- [ ] **Step 7: Commit**

```bash
git add rust docs/audit/2026-12-02-stage3a-ni-clean-verification.md
git commit -m "feat(rust): add GenerateCleanCatalog use case and Stage 3A verification"
```
