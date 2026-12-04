# Stage 3B — NI Price Books and Inventory Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Generate NI list/sale price books and the NI inventory list as **separate optional artifacts** from Sheet-covered products only, without inventing stock and without touching the two-file catalog contract.

**Architecture:** Two new pure builder modules under `application::ni` (`pricing` for the price-selection rule, `pricebook` and `inventory` for the XML documents) consume the already-normalized `ProductRow`s and emit `XmlNode`s through the existing serializer. `GenerateCleanCatalog` gains an opt-in `Artifacts::Enabled` path so the Stage 3A behaviour — exactly two catalog files — is unchanged by default. Artifacts are returned separately from `catalog files` and never join the master/sales pair.

**Tech Stack:** Rust 1.100.1, edition 2024, existing `calamine` reader, `XmlNode`/`to_xml_string`, `canonicalize`/`compare`. No new dependencies.

**Specs:**
- `docs/superpowers/specs/2026-12-01-rust-catalog-app-design.md` (NI output contract lines 27-46, decisions line 102, open decision line 342)
- `docs/roadmap/2026-12-01-rust-migration-plan.md` Stage 3, work items 4-5 and exit-gate line 2
- `docs/audit/2026-12-02-ni-pricebook-inventory-baseline.md` (approved behaviour, resolved stock policy)
- `docs/audit/2026-12-01-business-rules-and-parity.md:104-114` (HN pricebook rules reused for NI)
- `odd/tasks/project-audit-rust-migration.md`

**User decisions captured before planning (2026-12-02):**

1. **Price selection**: reuse the HN rule verbatim for NI — POSPAGO → list = sale = `OFFER_PRICE`; PLAN → list = sale = `LIST_PRICE`; PREPAGO/OTRO/PLANFIJO → `LIST_PRICE`/`OFFER_PRICE` when `LIST_PRICE > OFFER_PRICE > 0`, otherwise both = `OFFER_PRICE` (or `LIST_PRICE` when `OFFER_PRICE` is zero). Only positive usable prices produce a record.
2. **Inventory coverage**: one record per Sheet product with a positive price; `<allocation>` only when `ATTR_LIMITE_INVENTARIO` has a value, otherwise the record carries no allocation element.

**Scope split:** roadmap Stage 3 also lists the clean-result UI (work item 6). The production Slint shell is an independent subsystem and is **not** in this plan — it becomes Stage 3C.

## Global Constraints

- The catalog contract is unchanged: a clean run still produces **exactly** `NI-cargaX-master.xml` and `NI-cargaX-sales.xml`. Price books and inventory are optional artifacts in a separate list, never additional catalog XML.
- Artifacts are **opt-in**. `GenerateCleanCatalog::run` keeps Stage 3A behaviour byte-for-byte; only `run_with(..., Artifacts::Enabled)` adds them.
- Clean artifacts cover **Sheet-covered products only**. Baseline-only records are never created here; preserving them is Stage 4 merge work.
- Never invent stock. `ATTR_LIMITE_INVENTARIO` is empty across the whole NI fixture today, so the allocation path must be exercised by a synthetic test, not by the fixture.
- The approved BM reference files (`ni-*-1-12-2026.xml`) are a **different snapshot**: they may be used to check structure (element names, header IDs, namespaces, field set), never values. Value parity against them is not a goal of this stage.
- No timestamps or other run-varying values inside artifact content: repeated runs must be byte-stable after canonicalisation.
- `fixtures/` and the root `ni-*-1-12-2026.xml` files stay read-only.
- Test paths: `/../fixtures/...` from the root package; the BM references live at the repository root, so `/../ni-inventory-1-12-2026.xml` from `rust/tests/`.
- Windows builds go through `.superpowers/sdd/2026-12-02-stage3b-ni-artifacts/cargo.cmd`.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `cargo build --release` pass at every task boundary.

## Review Focus

1. **Price rule branches silently produce empty price books.** Only 27 of 92 equipment rows carry prices, so a wrong branch yields an empty or near-empty artifact that still "passes". Task 1 pins all four product-type branches plus the zero/invalid cases, and Task 5 asserts the generated table count equals the priced-SKU count computed independently.
2. **`LIST_PRICE` arrives with a comma decimal** (`61356,99`). Reusing `format_price` is required; a naive parse yields zero and drops the product. Task 1 pins both separators through the price path.
3. **Inventory could invent stock.** Setting `ats` from a made-up value violates the approved policy. Task 3 pins `allocation`/`ats`/`perpetual` for present and absent `ATTR_LIMITE_INVENTARIO`, including the exact `perpetual=true` correlation observed in the reference (2 records without allocation, 220 with).
4. **Artifacts leaking into the catalog pair.** Task 5 re-runs every Stage 3A guarantee with `Artifacts::Enabled` and asserts `catalog files` is still exactly the two master/sales names.
5. **Non-deterministic artifact content.** The reference carries `allocation-timestamp` on every record; copying it would use "now" and break the two-runs-identical gate. Task 3 omits it deliberately and Task 5 pins determinism over the artifacts as well.

---

## File structure

### Create

```text
rust/crates/application/src/ni/pricing.rs        # price-selection rule (HN rule, ported)
rust/crates/application/src/ni/pricebook.rs      # NIO_list_price / NIO_sale_price documents
rust/crates/application/src/ni/inventory.rs      # NI_ecomm_inventory document
rust/tests/ni_pricebook_tests.rs                 # rule + pricebook shape + reference structure
rust/tests/ni_inventory_tests.rs                 # inventory rules + reference structure
rust/tests/ni_artifact_tests.rs                  # opt-in bundle guarantees
docs/audit/2026-12-03-stage3b-ni-artifacts-verification.md
```

### Modify

- `rust/crates/application/src/ni/mod.rs` — module wiring and re-exports.
- `rust/crates/application/src/generate_clean.rs` — `Artifacts` switch, artifact assembly, manifest fields.
- `rust/crates/domain/src/run.rs` — `ArtifactManifest` gains `artifacts` and `notes` (both `#[serde(default)]`).
- `rust/crates/application/src/lib.rs`, `rust/src/lib.rs` — re-exports.

---

## Task Right-Sizing note

Six tasks. Tasks 1-3 are pure rules with their own tests; Task 4 wires them into the use case; Task 5 re-proves every Stage 3A guarantee with artifacts enabled; Task 6 writes the exit-gate evidence.

---

### Task 1: Price-selection rule

**Files:**
- Create: `rust/crates/application/src/ni/pricing.rs`
- Modify: `rust/crates/application/src/ni/mod.rs`
- Test: unit tests inside `pricing.rs` plus `rust/tests/ni_pricebook_tests.rs` rule cases

**Interfaces:**
- Consumes: `ProductRow` (Task 3 of Stage 3A), `format_price` (`ni::options`).
- Produces:
  - `application::ni::pricing::PricePair { list: String, sale: String }`.
  - `application::ni::pricing::price_pair(row: &ProductRow) -> Option<PricePair>` returning `None` when no positive usable price exists. Branch on `ATTR_CONF_TIPOPRODUCTO`:
    - `POSPAGO` → both = `format_price(OFFER_PRICE)`
    - `PLAN` → both = `format_price(LIST_PRICE)`
    - anything else (`PREPAGO`, `OTRO`, `PLANFIJO`, empty) → when `LIST_PRICE > OFFER_PRICE > 0` use `LIST_PRICE`/`OFFER_PRICE`; otherwise both = `OFFER_PRICE`, or `LIST_PRICE` when `OFFER_PRICE` is zero/absent. Both sides must be `> 0` or the result is `None`.
  - `application::ni::pricing::priced_products(rows: &[ProductRow]) -> Vec<(String, PricePair)>` keeping worksheet order and skipping rows without a usable price or without `ITEM_CODE`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn postpaid_uses_the_offer_price_for_both_books() {
    let row = product_row(&[("ATTR_CONF_TIPOPRODUCTO", "POSPAGO"), ("ITEM_CODE", "A"),
                            ("LIST_PRICE", "9999"), ("OFFER_PRICE", "1234,5")]);
    let pair = price_pair(&row).unwrap();
    assert_eq!(pair.list, "1234.50");
    assert_eq!(pair.sale, "1234.50");
}

#[test]
fn plan_uses_the_list_price_for_both_books() {
    let row = product_row(&[("ATTR_CONF_TIPOPRODUCTO", "PLAN"), ("ITEM_CODE", "P"),
                            ("LIST_PRICE", "500"), ("OFFER_PRICE", "")]);
    let pair = price_pair(&row).unwrap();
    assert_eq!(pair.list, "500.00");
    assert_eq!(pair.sale, "500.00");
}

#[test]
fn prepaid_splits_list_and_offer_only_when_list_is_greater() {
    let split = price_pair(&product_row(&[("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
        ("LIST_PRICE", "1000"), ("OFFER_PRICE", "800")])).unwrap();
    assert_eq!((split.list.as_str(), split.sale.as_str()), ("1000.00", "800.00"));

    let equal = price_pair(&product_row(&[("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
        ("LIST_PRICE", "800"), ("OFFER_PRICE", "800")])).unwrap();
    assert_eq!((equal.list.as_str(), equal.sale.as_str()), ("800.00", "800.00"));

    let inverted = price_pair(&product_row(&[("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
        ("LIST_PRICE", "500"), ("OFFER_PRICE", "900")])).unwrap();
    assert_eq!((inverted.list.as_str(), inverted.sale.as_str()), ("900.00", "900.00"));
}

#[test]
fn zero_or_missing_prices_produce_no_record() {
    assert!(price_pair(&product_row(&[("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
        ("LIST_PRICE", ""), ("OFFER_PRICE", "")])).is_none());
    assert!(price_pair(&product_row(&[("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
        ("LIST_PRICE", "0"), ("OFFER_PRICE", "0")])).is_none());
    assert!(price_pair(&product_row(&[("ATTR_CONF_TIPOPRODUCTO", "POSPAGO"),
        ("OFFER_PRICE", "abc")])).is_none());
}

#[test]
fn priced_products_keep_worksheet_order_and_skip_unpriced_rows() {
    let rows = vec![
        product_row(&[("ITEM_CODE", "A"), ("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
                      ("LIST_PRICE", "100"), ("OFFER_PRICE", "90")]),
        product_row(&[("ITEM_CODE", "B"), ("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
                      ("LIST_PRICE", ""), ("OFFER_PRICE", "")]),
        product_row(&[("ITEM_CODE", "C"), ("ATTR_CONF_TIPOPRODUCTO", "PLAN"),
                      ("LIST_PRICE", "500")]),
    ];
    let priced = priced_products(&rows);
    assert_eq!(priced.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), vec!["A", "C"]);
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml --test ni_pricebook_tests`
Expected: FAIL — `price_pair` not found.

- [ ] **Step 3: Implement the rule**

Reuse `format_price` so `61356,99` becomes `61356.99`. Parse both sides with `format_price` first (it already returns `None` for empty/unparseable), then compare as `f64`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml --test ni_pricebook_tests`
Expected: PASS

- [ ] **Step 5: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): add NI price-selection rule"
```

---

### Task 2: Price book documents

**Files:**
- Create: `rust/crates/application/src/ni/pricebook.rs`
- Modify: `rust/crates/application/src/ni/mod.rs`
- Test: `rust/tests/ni_pricebook_tests.rs`

**Interfaces:**
- Consumes: `PricePair`, `priced_products` (Task 1), `XmlNode`, `ni_rules::RULES`.
- Produces:
  - `application::ni::pricebook::build_list_pricebook(prices: &[(String, PricePair)]) -> XmlNode` producing

    ```xml
    <pricebooks xmlns="http://www.demandware.com/xml/impex/pricebook/2006-10-31">
      <pricebook>
        <header pricebook-id="NIO_list_price">
          <currency>NIO</currency>
          <display-name xml:lang="x-default">List Prices</display-name>
          <online-flag>true</online-flag>
        </header>
        <price-tables>
          <price-table product-id="X"><amount quantity="1">1000.00</amount></price-table>
        </price-tables>
      </pricebook>
    </pricebook>
    ```
  - `application::ni::pricebook::build_sale_pricebook(prices) -> XmlNode` — identical shape with `pricebook-id="NIO_sale_price"`, display name `Sale Prices`, and an extra `<parent>NIO_list_price</parent>` after `online-flag`.
  - Constants `LIST_PRICEBOOK_ID` / `SALE_PRICEBOOK_ID` / `PRICEBOOK_NAMESPACE` so Task 4 cannot re-spell them.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn list_and_sale_books_match_the_reference_structure() {
    let prices = vec![("A".to_string(), PricePair { list: "1000.00".into(), sale: "900.00".into() })];
    let list = to_xml_string(&XmlDocument { declaration: true, root: build_list_pricebook(&prices) });
    let sale = to_xml_string(&XmlDocument { declaration: true, root: build_sale_pricebook(&prices) });

    for xml in [&list, &sale] {
        assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
        assert!(xml.contains("<pricebooks xmlns=\"http://www.demandware.com/xml/impex/pricebook/2006-10-31\">"));
        assert!(xml.contains("<currency>NIO</currency>"));
        assert!(xml.contains("<online-flag>true</online-flag>"));
        assert!(xml.contains("<price-table product-id=\"A\">"));
        assert!(xml.contains("<amount quantity=\"1\">1000.00</amount>"));
    }
    assert!(list.contains("pricebook-id=\"NIO_list_price\""));
    assert!(list.contains(">List Prices<"));
    assert!(!list.contains("<parent>"));
    assert!(sale.contains("pricebook-id=\"NIO_sale_price\""));
    assert!(sale.contains(">Sale Prices<"));
    assert!(sale.contains("<parent>NIO_list_price</parent>"));
}

#[test]
fn sale_parent_element_follows_the_reference_order() {
    let sale = to_xml_string(&XmlDocument { declaration: true, root: build_sale_pricebook(&[]) });
    let header = sale.find("<header").unwrap();
    let parent = sale.find("<parent>").unwrap();
    let tables = sale.find("<price-tables>").unwrap();
    assert!(header < parent && parent < tables);
}

#[test]
fn an_empty_price_list_still_produces_a_well_formed_book() {
    let xml = to_xml_string(&XmlDocument { declaration: true, root: build_list_pricebook(&[]) });
    assert!(xml.contains("<price-tables>\n    </price-tables>") || xml.contains("<price-tables>"));
    assert_eq!(canonicalize(&xml).unwrap().roots[0].name, "pricebooks");
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml --test ni_pricebook_tests`
Expected: FAIL — `build_list_pricebook` not found.

- [ ] **Step 3: Implement the builders**

Structure is taken from the root `ni-list-price-1-12-2026.xml` and `ni-sale-price-1-12-2026.xml` **headers only**; values come from the Sheet.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml --test ni_pricebook_tests`
Expected: PASS

- [ ] **Step 5: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): build NI list and sale price books"
```

---

### Task 3: Inventory document

**Files:**
- Create: `rust/crates/application/src/ni/inventory.rs`
- Modify: `rust/crates/application/src/ni/mod.rs`
- Test: `rust/tests/ni_inventory_tests.rs`

**Interfaces:**
- Consumes: `ProductRow`, `format_price`, `XmlNode`.
- Produces:
  - `application::ni::inventory::InventoryRecord { product_id: String, allocation: Option<String>, ats: String, perpetual: bool }`.
  - `application::ni::inventory::inventory_records(rows: &[ProductRow]) -> Vec<InventoryRecord>` — one record per row with a positive usable price (reuse `priced_products`' notion of priced, so the price and inventory sets never diverge); `allocation` and `ats` come from `ATTR_LIMITE_INVENTARIO` through `format_price`, `None` when absent or non-positive; `perpetual = allocation.is_none()`.
  - `application::ni::inventory::build_inventory(records: &[InventoryRecord]) -> XmlNode` producing

    ```xml
    <inventory xmlns="http://www.demandware.com/xml/impex/inventory/2007-05-31">
      <inventory-list>
        <header list-id="NI_ecomm_inventory">
          <default-instock>true</default-instock>
          <description>NI Inventory List</description>
          <use-bundle-inventory-only>false</use-bundle-inventory-only>
          <on-order>false</on-order>
        </header>
        <records>
          <record product-id="X">
            [<allocation>1000</allocation>]
            <perpetual>false</perpetual>
            <preorder-backorder-handling>none</preorder-backorder-handling>
            <ats>1000</ats>
            <on-order>0</on-order>
            <turnover>0</turnover>
          </record>
        </records>
      </inventory-list>
    </inventory>
    ```
  - **No `allocation-timestamp` element** (the reference has one on every record, but a real timestamp would make output non-deterministic; recorded as an intentional structural difference).

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_sheet_limit_becomes_the_allocation_and_the_ats_value() {
    let records = inventory_records(&[product_row(&[("ITEM_CODE", "A"),
        ("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"), ("LIST_PRICE", "100"), ("OFFER_PRICE", "90"),
        ("ATTR_LIMITE_INVENTARIO", "1000")])]);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].allocation.as_deref(), Some("1000"));
    assert_eq!(records[0].ats, "1000");
    assert!(!records[0].perpetual);
}

#[test]
fn an_absent_limit_never_invents_stock() {
    let records = inventory_records(&[product_row(&[("ITEM_CODE", "A"),
        ("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"), ("LIST_PRICE", "100"), ("OFFER_PRICE", "90")])]);
    assert_eq!(records.len(), 1);
    assert!(records[0].allocation.is_none());
    assert_eq!(records[0].ats, "0");
    assert!(records[0].perpetual);
}

#[test]
fn unpriced_products_get_no_inventory_record() {
    let records = inventory_records(&[product_row(&[("ITEM_CODE", "A"),
        ("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"), ("LIST_PRICE", ""), ("OFFER_PRICE", "")])]);
    assert!(records.is_empty());
}

#[test]
fn the_document_matches_the_reference_shape_without_a_timestamp() {
    let xml = to_xml_string(&XmlDocument { declaration: true, root: build_inventory(&inventory_records(&[product_row(&[
        ("ITEM_CODE", "A"), ("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
        ("LIST_PRICE", "100"), ("OFFER_PRICE", "90")])])) });
    assert!(xml.contains("<inventory xmlns=\"http://www.demandware.com/xml/impex/inventory/2007-05-31\">"));
    assert!(xml.contains("list-id=\"NI_ecomm_inventory\""));
    assert!(xml.contains("<default-instock>true</default-instock>"));
    assert!(xml.contains("<perpetual>true</perpetual>"));
    assert!(xml.contains("<preorder-backorder-handling>none</preorder-backorder-handling>"));
    assert!(xml.contains("<ats>0</ats>"));
    assert!(xml.contains("<on-order>0</on-order>"));
    assert!(xml.contains("<turnover>0</turnover>"));
    assert!(!xml.contains("allocation-timestamp"));
}

#[test]
fn allocation_and_perpetual_follow_the_reference_correlation() {
    // In the approved reference exactly the allocation-less records are
    // perpetual: 2 without allocation and perpetual=true, 220 with and false.
    for (limit, expect_allocation, expect_perpetual) in
        [("1000", true, false), ("", false, true)]
    {
        let mut pairs = vec![("ITEM_CODE", "A"), ("ATTR_CONF_TIPOPRODUCTO", "PREPAGO"),
                             ("LIST_PRICE", "100"), ("OFFER_PRICE", "90")];
        if !limit.is_empty() { pairs.push(("ATTR_LIMITE_INVENTARIO", limit)); }
        let record = &inventory_records(&[product_row(&pairs)])[0];
        assert_eq!(record.allocation.is_some(), expect_allocation);
        assert_eq!(record.perpetual, expect_perpetual);
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml --test ni_inventory_tests`
Expected: FAIL — `inventory_records` not found.

- [ ] **Step 3: Implement the builder**

Header values are copied from `ni-inventory-1-12-2026.xml`. The `perpetual` correlation and the field order are taken from the same reference (allocation, perpetual, preorder-backorder-handling, ats, on-order, turnover).

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml --test ni_inventory_tests`
Expected: PASS

- [ ] **Step 5: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): build the NI inventory list"
```

---

### Task 4: Optional artifacts in the clean use case

**Files:**
- Create: `rust/tests/ni_artifact_tests.rs`
- Modify: `rust/crates/application/src/generate_clean.rs`, `rust/crates/application/src/lib.rs`, `rust/crates/domain/src/run.rs`, `rust/src/lib.rs`
- Test: `rust/tests/ni_artifact_tests.rs`

**Interfaces:**
- Consumes: Tasks 1-3, `GenerateCleanCatalog` (Stage 3A).
- Produces:
  - `application::Artifacts { Disabled, Enabled }`.
  - `GenerateCleanCatalog::run(reader, spec, path, run_id)` keeps Stage 3A semantics and is defined as `run_with(..., Artifacts::Disabled)`.
  - `GenerateCleanCatalog::run_with(reader, spec, path, run_id, artifacts: Artifacts) -> Result<CleanBundle, GenerateError>`.
  - `CleanBundle` gains `artifacts: Vec<(String, String)>` — empty when `Disabled`, otherwise exactly three entries in this order:
    1. `NI-cargaX-pricebook-list.xml`
    2. `NI-cargaX-pricebook-sale.xml`
    3. `NI-cargaX-inventory.xml`
  - `ArtifactManifest` gains `artifacts: Vec<String>` (filenames, `#[serde(default)]`) and `notes: Vec<String>` (`#[serde(default)]`). When artifacts are enabled, `notes` contains the single line `inventory-allocation=absent-when-sheet-empty` so the approved stock policy is recorded in the manifest; when disabled both fields are empty.
  - Two summary findings emitted **only when artifacts are enabled**:
    - `INVENTORY_ALLOCATION_ABSENT` (Info), `entity` = `"{n} products"`, consequence "products keep no invented allocation because ATTR_LIMITE_INVENTARIO is empty", remediation "fill ATTR_LIMITE_INVENTARIO in the workbook to publish stock".
    - `PRICE_NOT_COVERED` (Warning), `entity` = `"{n} products"`, consequence "Sheet products without a usable price are omitted from both price books and inventory", remediation "fill LIST_PRICE/OFFER_PRICE for those products".

- [ ] **Step 1: Write the failing tests**

```rust
fn run(artifacts: Artifacts) -> CleanBundle {
    GenerateCleanCatalog::run_with(&CalamineReader, catalog_countries::spec(Country::Ni),
        Path::new(NI_SOURCE), "run-1", artifacts).unwrap()
}

#[test]
fn disabled_artifacts_keep_the_stage_3a_bundle_untouched() {
    let bundle = run(Artifacts::Disabled);
    assert_eq!(bundle.artifacts.len(), 0);
    assert_eq!(bundle.files.len(), 2);
    assert!(bundle.manifest.artifacts.is_empty());
    assert!(bundle.manifest.notes.is_empty());
    assert!(!bundle.findings.codes().contains(&"PRICE_NOT_COVERED"));
}

#[test]
fn enabled_artifacts_add_exactly_three_files_without_touching_the_catalog_pair() {
    let bundle = run(Artifacts::Enabled);
    let mut names: Vec<&str> = bundle.files.iter().map(|(n, _)| n.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, vec!["NI-cargaX-master.xml", "NI-cargaX-sales.xml"]);
    assert_eq!(bundle.artifacts.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(),
        vec!["NI-cargaX-pricebook-list.xml", "NI-cargaX-pricebook-sale.xml", "NI-cargaX-inventory.xml"]);
    assert_eq!(bundle.manifest.artifacts.len(), 3);
    assert_eq!(bundle.manifest.notes, vec!["inventory-allocation=absent-when-sheet-empty".to_string()]);
}

#[test]
fn the_stock_policy_reaches_the_findings() {
    let codes = run(Artifacts::Enabled).findings.codes();
    assert!(codes.contains(&"INVENTORY_ALLOCATION_ABSENT"));
    assert!(codes.contains(&"PRICE_NOT_COVERED"));
}

#[test]
fn every_catalog_product_in_the_sheet_appears_in_the_list_book() {
    let bundle = run(Artifacts::Enabled);
    let list = &bundle.artifacts.iter().find(|(n, _)| n.contains("pricebook-list")).unwrap().1;
    let expected = priced_products(&sheet_equipment_rows()).len();
    assert_eq!(list.matches("<price-table ").count(), expected);
}

#[test]
fn artifacts_are_byte_stable_across_runs() {
    assert_eq!(canonical_hashes(&run(Artifacts::Enabled).artifacts),
               canonical_hashes(&run(Artifacts::Enabled).artifacts));
}
```

`sheet_equipment_rows()` reads `fixtures/ni/source/source.xlsx` and applies `rows_normalized`, so the expected count is computed independently of the builder.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml --test ni_artifact_tests`
Expected: FAIL — `Artifacts` not found.

- [ ] **Step 3: Implement the switch**

`run_with` performs the same read/build steps as `run`, then, when enabled, builds `priced_products` once and feeds the same list to both price books and the inventory records so the three artifacts can never disagree about which products are covered.

Define the two test helpers here as well: `sheet_equipment_rows()` (reads `fixtures/ni/source/source.xlsx` through `CalamineReader` and applies `rows_normalized` to tab 0) and a local `canonical_hashes(&[(String, String)]) -> Vec<u64>` that canonicalises each body before hashing — `clean_parity_tests.rs` has an equivalent, but test files cannot share code, so this file carries its own copy.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml --test ni_artifact_tests`
Expected: PASS

- [ ] **Step 5: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS — this also re-runs every Stage 3A test, which must stay green because `run` is now a thin wrapper.

```bash
git add rust
git commit -m "feat(rust): add optional NI price book and inventory artifacts"
```

---

### Task 5: Re-prove the clean guarantees with artifacts enabled

**Files:**
- Create: `rust/tests/ni_artifact_tests.rs` additions (same file as Task 4)
- Test: that file

**Interfaces:**
- Consumes: Stage 3A guarantees (`clean_parity_tests.rs`) and Task 4's `run_with`.
- Produces: assertions only.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn no_staging_text_reaches_any_artifact() {
    for (name, content) in run(Artifacts::Enabled).artifacts {
        assert!(!content.to_lowercase().contains("staging"), "{name} leaked staging content");
    }
}

#[test]
fn findings_stay_inside_the_allowed_clean_set() {
    let allowed = ["ROW_DUPLICATE_ITEM", "CATEGORY_ROW_INVALID", "CATEGORY_PATH_UNMATCHED",
                   "OPTION_PRICE_MISSING", "IMAGE_UNVERIFIED",
                   "INVENTORY_ALLOCATION_ABSENT", "PRICE_NOT_COVERED"];
    let codes = run(Artifacts::Enabled).findings.codes();
    assert!(codes.iter().all(|code| allowed.contains(code)), "unexpected codes: {codes:?}");
}

#[test]
fn the_manifest_still_records_only_the_two_catalog_outputs() {
    let bundle = run(Artifacts::Enabled);
    assert_eq!(bundle.manifest.outputs,
        vec!["NI-cargaX-master.xml".to_string(), "NI-cargaX-sales.xml".to_string()]);
}

#[test]
fn generated_price_books_carry_only_sheet_products() {
    let bundle = run(Artifacts::Enabled);
    let sheet_ids: Vec<String> = sheet_equipment_rows().iter()
        .map(|row| row.get("ITEM_CODE").to_string()).collect();
    for (name, content) in &bundle.artifacts {
        if !name.contains("pricebook") { continue; }
        for id in product_ids_in(content) {
            assert!(sheet_ids.contains(&id), "{name} contains non-Sheet product {id}");
        }
    }
}
```

`product_ids_in` extracts `product-id="…"` values with a plain string scan; no XML dependency is needed for the assertion. `sheet_equipment_rows()` was already defined in Task 4 Step 3.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml --test ni_artifact_tests`
Expected: PASS already for most, but `generated_price_books_carry_only_sheet_products` will fail to compile until `product_ids_in` and `sheet_equipment_rows` exist — add them in Step 3.

- [ ] **Step 3: Add the `product_ids_in` helper and re-run**

`product_ids_in` scans for `product-id="` up to the next `"` and returns the collected ids.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml --test ni_artifact_tests`
Expected: PASS

- [ ] **Step 5: Run gates and commit**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace && cargo build --manifest-path rust/Cargo.toml --release`
Expected: PASS.

```bash
git add rust
git commit -m "test(rust): pin clean guarantees with artifacts enabled"
```

---

### Task 6: Stage 3B verification report

**Files:**
- Create: `docs/audit/2026-12-03-stage3b-ni-artifacts-verification.md`
- Test: none (documentation task)

**Interfaces:**
- Consumes: Tasks 1-5.
- Produces: the exit-gate evidence document.

- [ ] **Step 1: Write the report**

Record against roadmap Stage 3 exit-gate line 2:

- **Sheet-covered products only** — cite `generated_price_books_carry_only_sheet_products` and the independently computed priced-SKU count.
- **Matches the approved auxiliary baseline/mapping** — state plainly that value parity against `ni-*-1-12-2026.xml` is *not* claimed: the baseline report documents it as a different snapshot (176 products, baseline-only IDs). What is matched is the **structure** (namespace, header IDs, parent link, record field set, `perpetual`/`allocation` correlation) plus the approved price-selection mapping.
- **Absent stock is never invented** — cite `an_absent_limit_never_invents_stock`, the `INVENTORY_ALLOCATION_ABSENT` finding, and the manifest `notes` line.
- **Catalog contract unchanged** — cite `disabled_artifacts_keep_the_stage_3a_bundle_untouched` and `enabled_artifacts_add_exactly_three_files_without_touching_the_catalog_pair`.
- **Two runs identical** — cite `artifacts_are_byte_stable_across_runs`.

List deferred items: the clean-result UI (Stage 3C), staging merge (Stage 4), GT, and the two inverse-price baseline rows — record that they are a **baseline snapshot artifact**: the Sheet shows `LIST_PRICE > OFFER_PRICE` for both products (`I02.9622.603` 61356,99 / 56422,99 and `I02.9622.635` 18775,99 / 17602,99), so clean generation never reproduces the inverted pair; the decision belongs to Stage 4 merge, where baseline values are updated.

Record the intentional structural difference: no `allocation-timestamp` element, because a real timestamp would break output determinism.

Record the pinned dependency versions (none added) and the exact commands run.

- [ ] **Step 2: Run the full gate battery**

Run: `cargo fmt --manifest-path rust/Cargo.toml --check && cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path rust/Cargo.toml --workspace && cargo build --manifest-path rust/Cargo.toml --release`
Expected: PASS. Record the exact test count in the SDD ledger.

- [ ] **Step 3: Commit**

```bash
git add docs/audit/2026-12-03-stage3b-ni-artifacts-verification.md
git commit -m "docs: record Stage 3B NI artifact verification"
```
