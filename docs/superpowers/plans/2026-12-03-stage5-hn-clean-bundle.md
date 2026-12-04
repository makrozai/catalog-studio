# Stage 5 - HN Clean Bundle (5A, 5B, 5C, 5E) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make HN clean generation produce the approved HN bundle — master, sales, both price books, inventory, and PhonePricingMatrix — matching the captured baselines canonically, with per-run image settings (internal default, optional external mode), while NI output stays byte-identical.

**Architecture:** The country adapter pattern from the design spec (lines 157-167) is completed: one shared `Rules` struct in `catalog-countries` (renamed from `ni_rules`) carries the constants that truly vary per country — catalog IDs, currency, payment term, output prefix, price book/inventory IDs, allocation, and image settings — and the application reads them through `rules_for(country)` instead of importing NI constants directly. Shared XML construction stays where it is; the HN reference (`legacy/HN/*.py`, read-only) is the behavioral authority and the captured baselines are the parity truth. Image settings follow the reference's `agregar_ubicacion_imagenes`: `<internal-location base-path="/"/>` by default, `<external-location>` with the same URL in both `http-url` and `https-url` when configured; no network call is ever made by the app or its tests.

**Tech Stack:** Rust 1.100.1, edition 2024, existing `XmlNode`/`to_xml_string`, `canonicalize`/`compare`/`as_repository_text` (Stage 3 parity pattern), `CalamineReader`, `RunDirectory`. **No new external crates and no Cargo.toml changes.**

**Specs:**
- `docs/roadmap/2026-12-01-rust-migration-plan.md` Stage 5 (lines 121-142, quoted verbatim below).
- `docs/superpowers/specs/2026-12-01-rust-catalog-app-design.md` — country adapters lines 157-167, approved decisions lines 341/351/353, testing and acceptance lines 305-326.
- `legacy/HN/` (read-only reference): `hn_core_cabecera_master_sales.py` (config and image function), `hn_core_master_sales.py`, `hn_core_category_sales.py`, `hn_core_pricebook_inventory.py`, `hn_core_phone_pricing.py`, `CONTEXT.md`.
- `docs/audit/2026-12-01-business-rules-and-parity.md` (HN clean row line 177: "Full XML trees, all 5 shared options, prices and stock").
- `docs/audit/2026-12-01-current-state.md:127-132` (HN module line counts).

**Scope split:** This plan covers roadmap slices **5A (master/sales), 5B (pricebooks/inventory), 5C (PhonePricingMatrix), and 5E (per-run image settings)** — 5E is implemented here because the HN master header requires external mode, so the image configuration is a prerequisite of 5A parity. **5D (sales deletion) is deferred: it has no fixture** — its inputs are an "Old export + current sales" pair (`docs/audit/2026-12-01-business-rules-and-parity.md:179`) that do not exist in the repository, so its exit gate ("deletion sets, dependency guard, and ordering match expected XML") cannot be proven; it needs user-supplied inputs the way GT does. Out of scope: HN staging merge (Stage 7), the catalog validation view and background worker (Stage 8), and renaming the `ni/` engine modules to a country-neutral name (a naming debt; behavior is already shared and a rename is churn without behavior change).

## Global Constraints

- `legacy/HN/`, `legacy/NI/`, and all fixtures are **read-only**. Test paths from a crate use `/../../../fixtures/...`; from the root package `/../fixtures/...`.
- **NI must not move.** Every NI suite stays green unchanged: `ni_master_parity_tests`, `ni_sales_parity_tests`, `clean_parity_tests`, `ni_pricebook_tests`, `ni_inventory_tests`, `ni_artifact_tests`, `merge_*`, `rows_tests`, `structure_tests`. Any constant extraction keeps NI's values byte-identical.
- **Parity is decided by `canonicalize`/`compare` with `as_repository_text` on both sides** (the `ni_master_parity_tests.rs:22-24` pattern). Byte comparisons are reserved for our own repeated runs.
- **No network, ever.** The app and its tests perform no HTTP calls; image-verification settings are configuration only, and any check that would need the network is explicitly marked unavailable rather than attempted (roadmap 5E).
- Output names come from the rules: `HN-cargaX-master.xml`, `HN-cargaX-sales.xml`, `HN-cargaX-pricebook-HNL_list_price.xml`, `HN-cargaX-pricebook-HNL_sale_price.xml`, `HN-cargaX-inventory.xml`, `HN-cargaX-phonepricingmatrix.xml` — exactly the six files in `fixtures/hn/current-generated/`.
- The run manifest records the real country (`Hn`) and the real input paths; no value is invented.
- **No `HashMap` iteration may determine output order** (document order, `BTreeMap`, or explicit sorts only).
- Application stays free of `std::fs`/`quick-xml` (ports only); file I/O lives in infrastructure.
- Fix the reference's behavior, not the test: where the HN reference and a Rust test disagree, the reference (`legacy/HN/*.py`) and the captured baseline decide, and the ruling goes to the SDD ledger.
- Gates at every task boundary: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`; `cargo build --release` at Task 9.
- Windows builds go through `.superpowers/sdd/2026-12-03-stage5-hn-clean-bundle/cargo.cmd`. **Task 1 first creates that directory by copying `cargo.cmd` and `quality.cmd` from `.superpowers/sdd/2026-12-04-stage4a-merge-engine/`** (the 4B workspace was deleted at its close).
- Rust edition 2024: `gen` is reserved — never use it as an identifier.
- Push goes to `makrozai/catalog-studio`, branch `feat/ni-sheet-staging-merge`, Conventional Commits, no AI attribution.

## Review Focus

1. **Parameterizing constants is the classic way to move NI.** Every hardcoded value the extraction touches (`NI-cargaX`, `NIO_list_price`/`NIO_sale_price`, `NI_ecomm_inventory`, `NI_master_catalog`, `image_base_path`) is currently proven by NI parity; Task 1 and Task 2 keep every NI suite green as the differential check, and `rows_tests.rs:74` (`image_base_path == "/"`) is the canary.
2. **The HN header is external, NI's is internal.** `fixtures/hn/current-generated/HN-cargaX-master.xml:5` uses `<external-location>` with the same URL in `http-url` and `https-url` (the reference's `agregar_ubicacion_imagenes`, `legacy/HN/hn_core_cabecera_master_sales.py:78-86`), while `NI-cargaX-master.xml:5` uses `<internal-location base-path="/"/>`. A generator that still emits internal for HN fails master parity immediately; Task 2 pins both modes, Task 4 pins the HN block.
3. **The reference's image verification is network-bound and its cache is gitignored** (`IMAGE_CHECK_BASE_URL`, `HN-imagenes-cache.json` — `hn_core_cabecera_master_sales.py:19-21`). If the captured baseline's image groups depend on that verification, offline Rust cannot re-derive them: the baseline is the truth, and any rule needed to reproduce it is read from `hn_core_master_sales.py` at execution and ledgered (5E: network checks marked unavailable, never attempted).
4. **Tab discovery must be name-based.** HN's four data tabs sit after three working tabs at fallback positions 3-6 (`hn_core_cabecera_master_sales.py:70-75`); the positions are the reference's rename fallback, not an address. Inspection must find the tabs by name and Task 3 proves it on the real workbook.
5. **Price selection and omitted SKUs are HN's rules, not NI's.** 5B's gate names them explicitly; the price book logic must mirror `hn_core_pricebook_inventory.py` (106 lines) — which SKUs are omitted, list vs sale selection — not NI's assumptions.
6. **Allocation differs from NI's manual range.** `INVENTARIO_ALLOCATION = 1000` (`hn_core_cabecera_master_sales.py:39`) seeds new HN records; NI loaded 1000-10000 by hand. Task 7 pins the baseline's records.
7. **PhonePricingMatrix is provisional by contract.** The reference's own header says Vlocity is the official source and "Los importes NO son los oficiales" (`hn_core_phone_pricing.py:1-9`); 5C's gate requires IDs, fields, omissions, and provisional-source behavior to match, with no official-price claim. Task 8 pins the element-level parity and the provisional marking.
8. **Five shared options + HNL behavior are the 5A gate.** The options live in the reference's shared-options section (NI's twin is `core_master_sales.py:572-597`); canonical master parity proves them, and the plan does not re-derive their values by hand — the reference does.
9. **5D cannot be proven here.** No deletion fixture exists; the plan must not fake one. Its deferral is recorded in Task 9 with the exact inputs the user would need to supply.

## File structure

### Create

```text
rust/crates/countries/src/rules.rs                # renamed from ni_rules.rs: shared Rules struct, NI_RULES, HN_RULES, rules_for(country)
rust/tests/hn_master_parity_tests.rs              # canonical parity vs HN-cargaX-master.xml
rust/tests/hn_sales_parity_tests.rs               # canonical parity vs HN-cargaX-sales.xml
rust/tests/hn_pricebook_tests.rs                  # list + sale parity vs HN-cargaX-pricebook-HNL_{list,sale}_price.xml
rust/tests/hn_inventory_tests.rs                  # parity vs HN-cargaX-inventory.xml (allocation, omitted SKUs)
rust/tests/hn_phonepricingmatrix_tests.rs         # parity vs HN-cargaX-phonepricingmatrix.xml + provisional marking
rust/tests/hn_inspection_tests.rs                 # source.xlsx inspects clean under the HN spec
docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md
```

### Modify

- `rust/crates/countries/src/lib.rs` — module wiring, `rules_for`, `CountrySpec` only if the adapter contract requires it.
- `rust/crates/countries/src/ni_rules.rs` → deleted (content moves to `rules.rs`), `rust/crates/countries/src/hn.rs` — HN's spec gains nothing unless Task 3 proves a tab/column difference.
- `rust/crates/application/src/generate_clean.rs` — output prefix and artifact file names from `rules_for(spec.country)`; manifest country already flows from the spec.
- `rust/crates/application/src/ni/master.rs`, `ni/sales.rs` — catalog IDs, payment term, shared-option constants, and the image-settings block from rules (internal default / external option).
- `rust/crates/application/src/ni/pricebook.rs`, `ni/inventory.rs` — price book IDs, inventory list ID, allocation from rules.
- `rust/crates/application/src/ni/pricing.rs` — only if the HN price rule (OFFER_PRICE, `PRECIO_FIJO_OPCION = None`) differs from the already-ported NI rule; the reference decides.
- `rust/crates/application/tests/rows_tests.rs` — import path updates for the renamed rules module (values unchanged).

---

## Task Right-Sizing note

Nine tasks. Tasks 1-2 make the constants country-driven without moving NI; Task 3 proves inspection on the real HN workbook; Tasks 4-8 are one parity gate each over the six captured HN files; Task 9 records the exit gates (5A/5B/5C/5E), the 5D deferral, and the release/push. Each task is independently testable: a reviewer can reject Task 5's sales parity while approving Task 4's master parity.

---

### Task 1: Shared rules struct with NI and HN values

**Files:**
- Create: `rust/crates/countries/src/rules.rs`
- Modify: `rust/crates/countries/src/lib.rs`, `rust/crates/countries/src/ni_rules.rs` (deleted), `rust/crates/application/src/ni/master.rs`, `ni/sales.rs`, `ni/pricebook.rs`, `ni/attributes.rs`, `ni/options.rs`, `rust/crates/application/tests/rows_tests.rs`, `rust/crates/application/tests/option_tests.rs` (import paths only — every `use catalog_countries::ni_rules` becomes `rules`; the prefix constants move with the file unchanged, since HN's `ATTR_PREFFIXES`/`CEN_PREFFIXES`/`DESCRIPCION_PREFFIXES`/`PLAN_PREFFIXES`/`HOGAR_PREFFIXES` are byte-identical to NI's, `hn_core_cabecera_master_sales.py:43-51`)
- Test: `rust/crates/countries/src/rules.rs` (in-file unit tests) plus the full existing suite as the differential check

**Interfaces:**
- Consumes: the current `ni_rules` struct fields (`currency`, `master_catalog`, `sales_catalog`, `payment_term`, `fixed_option_price`, `prln_price`, `image_base_path`), its prefix constants, `effective_option_price(row, rules)` (`ni/options.rs:56`), and `CountrySpec` (`countries/src/lib.rs:13-18`).
- Produces:

```rust
// rust/crates/countries/src/rules.rs
pub struct Rules {
    pub currency: &'static str,
    pub master_catalog: &'static str,
    pub sales_catalog: &'static str,
    pub payment_term: &'static str,
    pub fixed_option_price: Option<&'static str>,   // None = take the sheet's OFFER_PRICE
    pub prln_price: &'static str,
    pub output_prefix: &'static str,                // "NI-cargaX" | "HN-cargaX"
    pub pricebook_list: &'static str,               // "NIO_list_price" | "HNL_list_price"
    pub pricebook_sale: &'static str,               // "NIO_sale_price" | "HNL_sale_price"
    pub inventory_list: &'static str,               // "NI_ecomm_inventory" | "HN_ecomm_inventory"
    pub inventory_allocation: Option<&'static str>,  // HN: Some("1000"); NI: None (manual loads)
    pub image_base_path: &'static str,              // both: "/"
    pub image_external_url: Option<&'static str>,   // NI: None; HN: Some(staging URL)
    pub image_check_url: Option<&'static str>,      // configuration only; never called (5E)
}

pub static NI_RULES: Rules = Rules { /* the exact current ni_rules values plus the current hardcoded names */ };
pub static HN_RULES: Rules = Rules { /* from legacy/HN/hn_core_cabecera_master_sales.py:2-41, see below */ };
pub fn rules_for(country: Country) -> &'static Rules;
```

HN values (all quoted from `legacy/HN/hn_core_cabecera_master_sales.py`):

| Field | Value | Source |
| --- | --- | --- |
| `currency` | `"HNL"` | `:26` |
| `master_catalog` | `"HN_master_catalog"` | `:3` |
| `sales_catalog` | `"HN_catalog_storefront"` | `:4` |
| `payment_term` | `"18"` | `:28` |
| `fixed_option_price` | `""` (the existing empty-string sentinel for `None` → take the sheet's OFFER_PRICE) | `:32` (`PRECIO_FIJO_OPCION = None`) |
| `output_prefix` | `"HN-cargaX"` | `:41` |
| `pricebook_list` | `"HNL_list_price"` | `:35` |
| `pricebook_sale` | `"HNL_sale_price"` | `:36` |
| `inventory_list` | `"HN_ecomm_inventory"` | `:37` |
| `inventory_allocation` | `Some("1000")` | `:39` |
| `image_base_path` | `"/"` | `:8` |
| `image_external_url` | `Some("https://sf-api-stg.claro.com.hn/on/demandware.static/-/Sites-HN_master_catalog/default/")` | `:13` |
| `image_check_url` | `Some("https://sf-api-stg.claro.com.hn/on/demandware.static/-/Sites-HN_master_catalog/default/v1/")` | `:19` (carried, never called) |
| `prln_price` | `"10.00"` (NI's is `"60.00"` — the PRLN shared-option price) | `hn_core_master_sales.py:1062` (`shared_options.prepagoOptions.OPTION_PRICE`), confirmed by the baseline `<option-value-price currency="HNL">10.00</option-value-price>` at `HN-cargaX-master.xml:42205` |

`NI_RULES` must reproduce today's values exactly, including `NIO_list_price`/`NIO_sale_price`/`NI_ecomm_inventory`/`NI-cargaX` as currently hardcoded in `pricebook.rs:16,28`, `inventory.rs:5`, and `generate_clean.rs:15`. The sketch above is the target shape: where the current NI field type differs (for example a non-`Option` `fixed_option_price` with a sentinel), keep NI's semantics, map the value, and cite the mapping in a comment — the NI suites decide whether the mapping is faithful.

- [ ] **Step 1: Write the failing tests**

In `rules.rs`:

```rust
#[test]
fn ni_rules_keep_every_value_the_ni_suites_depend_on() {
    // output_prefix "NI-cargaX", pricebook_list "NIO_list_price",
    // pricebook_sale "NIO_sale_price", inventory_list "NI_ecomm_inventory",
    // image_base_path "/", image_external_url None, currency "NIO"-equivalent
    // as currently hardcoded — exact strings, no derivation.
}
#[test]
fn hn_rules_match_the_reference_constants() {
    // HN-cargaX / HNL_list_price / HNL_sale_price / HN_ecomm_inventory /
    // HNL / 18 / HN_master_catalog / HN_catalog_storefront / allocation "1000" /
    // external URL present with http-url == https-url == that URL /
    // fixed_option_price None.
}
#[test]
fn rules_for_dispatches_per_country_and_defaults_unknown_to_ni() {
    assert!(std::ptr::eq(rules_for(Country::Ni), &NI_RULES));
    assert!(std::ptr::eq(rules_for(Country::Hn), &HN_RULES));
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml -p catalog-countries --lib`
Expected: FAIL — `rules` module does not exist.

- [ ] **Step 3: Implement `rules.rs` and re-point the application**

Rename `ni_rules.rs` to `rules.rs`, widen the struct with the new fields, add `NI_RULES`/`HN_RULES`/`rules_for`, and change every application import of `ni_rules::RULES` to `rules_for(country)` — the country reaches the application through the `CountrySpec` already passed to `GenerateCleanCatalog::run_with`, `InspectWorkbook`, and the row processors; thread it (or `&Rules`) rather than hardcoding `Country::Ni`. `master.rs`/`sales.rs` keep their current behavior for NI: the same strings, now sourced from `NI_RULES`.

- [ ] **Step 4: Run the full suite (the differential check)**

Run: `$cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS with **no NI test changed** — any NI diff is a defect in this task, not a test to update. (The only allowed edits outside `rules.rs` are import paths.)

- [ ] **Step 5: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "refactor(rust): make catalog rules country-driven with HN values"
```

---

### Task 2: Per-run image settings and artifact names from rules (5E)

**Files:**
- Modify: `rust/crates/countries/src/rules.rs` (the builders land beside the rules Task 1 created), `rust/crates/application/src/generate_clean.rs`, `rust/crates/application/src/ni/master.rs`, `rust/crates/application/src/ni/sales.rs`, `rust/crates/application/src/ni/pricebook.rs`, `rust/crates/application/src/ni/inventory.rs`
- Test: `rust/crates/countries/src/rules.rs` (unit tests for both builders); `rust/tests/clean_parity_tests.rs` stays the unchanged NI proof, and the HN element-level assertions land in Task 4 where the real baseline is parsed

**Interfaces:**
- Consumes: Task 1's `Rules` and `rules_for`.
- Produces two pure, unit-testable builders — they live beside the rules in `catalog-countries/src/rules.rs` (`catalog-countries` already depends on `catalog-domain` for `Country`, and rendering a country's constants is that adapter's job) — with names pinned; the field shape to hold them is the implementer's choice (an extra `Rules` field per file suffix is fine because **the six file names are the contract**):
  - the header block builder: given `&Rules`, produce the `image-settings` child exactly as the reference's `agregar_ubicacion_imagenes` (`hn_core_cabecera_master_sales.py:78-86`): `<external-location><http-url>U</http-url><https-url>U</https-url></external-location>` when `image_external_url` is `Some(U)` (**both URLs are the same value**, as the HN baseline shows at `HN-cargaX-master.xml:5-8`), else `<internal-location base-path="P"/>` with `image_base_path`.
  - the bundle name builder: given `&Rules`, produce the six artifact names — for NI exactly today's strings (`NI-cargaX-master.xml`, `NI-cargaX-sales.xml`, `NI-cargaX-pricebook-list.xml`, `NI-cargaX-pricebook-sale.xml`, `NI-cargaX-inventory.xml`), for HN exactly `HN-cargaX-{master,sales,pricebook-HNL_list_price,pricebook-HNL_sale_price,inventory}.xml`.
  - `image_check_url` is stored in the rules and asserted present for HN / absent for NI in the unit tests; no code path reads it for I/O (5E: network-dependent checks explicitly marked unavailable).
  - `master.rs:215-218`, `sales.rs:410-413`, and `generate_clean.rs` call these builders instead of hardcoding.

- [ ] **Step 1: Write the failing tests**

In `rules.rs` (or a new in-file `#[cfg(test)]` module beside the builders):

```rust
#[test]
fn the_ni_header_is_internal_with_base_path_root() {
    /* build the image-settings block from NI_RULES: one child
       <internal-location base-path="/" />, no external-location */
}
#[test]
fn the_hn_header_is_external_with_the_same_url_twice() {
    /* from HN_RULES: external-location whose http-url and https-url both
       equal HN_RULES.image_external_url, and no internal-location */
}
#[test]
fn bundle_names_are_rules_driven_and_pin_ni_exactly() {
    /* NI_RULES -> the five current NI strings (byte-exact pins);
       HN_RULES -> HN-cargaX-master.xml, HN-cargaX-sales.xml,
       HN-cargaX-pricebook-HNL_list_price.xml, HN-cargaX-pricebook-HNL_sale_price.xml,
       HN-cargaX-inventory.xml */
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml -p catalog-countries --lib`
Expected: FAIL — the builders do not exist.

- [ ] **Step 3: Implement the builders and wire them in**

Write both builders, call them from `master.rs`/`sales.rs` (header) and `generate_clean.rs` (names), and replace the hardcoded `NI-cargaX`/`NIO_*`/`NI_ecomm_inventory` literals with `rules_for(...)` lookups. NI output must not change a byte — the parity suites prove it.

- [ ] **Step 4: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS — every NI suite green with zero edits.

- [ ] **Step 5: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): add per-run image settings and rules-driven artifact names"
```

---

### Task 3: HN workbook inspection and validation

**Files:**
- Create: `rust/tests/hn_inspection_tests.rs`
- Modify: `rust/crates/countries/src/hn.rs` only if the real workbook proves a tab or column difference from `canonical::CANONICAL_TABS`
- Test: `rust/tests/hn_inspection_tests.rs`

**Interfaces:**
- Consumes: `InspectWorkbook`, `catalog_countries::spec(Country::Hn)`, `fixtures/hn/source/source.xlsx`.
- Produces: a test proving the HN workbook inspects clean under the HN spec (tabs found by name, required columns present, findings reported rather than panicking), mirroring `structure_tests`/`inspection_tests` for NI.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn the_hn_source_workbook_inspects_clean_under_the_hn_spec() {
    /* CalamineReader + InspectWorkbook over fixtures/hn/source/source.xlsx
       with spec(Country::Hn): Ok(report); the four data tabs are found by
       name (fallback positions 3-6 are the reference's rename fallback, not
       an address); record the error/warning counts in the assertion comments
       so a spec change that adds findings is visible */
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `$cargo test --manifest-path rust/Cargo.toml --test hn_inspection_tests`
Expected: FAIL — the test file does not exist yet (or the spec rejects the workbook; that failure is the finding, not a reason to weaken the spec).

- [ ] **Step 3: Implement the test; adjust `hn.rs` only if the workbook demands it**

If inspection fails, diagnose against `legacy/HN/hn_core_cabecera_master_sales.py:70-75` (tab names and fallback positions) and the audit's "Tab **name** is the identifier" rule (`docs/audit/2026-12-01-business-rules-and-parity.md:9-15`) before touching the spec. Any spec change gets a ledger ruling.

- [ ] **Step 4: Run test to verify it passes**

Run: `$cargo test --manifest-path rust/Cargo.toml --test hn_inspection_tests`
Expected: PASS.

- [ ] **Step 5: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "test(rust): prove HN workbook inspection under the HN spec"
```

---

### Task 4: HN master parity (5A)

**Files:**
- Create: `rust/tests/hn_master_parity_tests.rs`
- Modify: `rust/crates/application/src/ni/master.rs` only where the parity diff proves a rule gap
- Test: `rust/tests/hn_master_parity_tests.rs`

**Interfaces:**
- Consumes: the clean generation path with `spec(Country::Hn)`, `fixtures/hn/source/source.xlsx`, baseline `fixtures/hn/current-generated/HN-cargaX-master.xml`, helpers `canonicalize`/`compare`/`to_xml_string` and the `as_repository_text` CRLF normalizer (`ni_master_parity_tests.rs:22-24`).
- Produces: canonical equality of a generated HN master against the baseline, plus a direct assertion on the header's `<external-location>` block (both URLs equal to `HN_RULES.image_external_url`).

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn generated_hn_master_matches_the_approved_baseline_canonically() {
    /* generate from fixtures/hn/source/source.xlsx with Country::Hn into a
       temp dir; canonicalize both sides through as_repository_text and
       assert compare() == equal against
       fixtures/hn/current-generated/HN-cargaX-master.xml */
}
#[test]
fn the_hn_header_carries_the_external_location_with_both_urls() {
    /* parse the generated master: image-settings > external-location with
       http-url == https-url == HN_RULES.image_external_url, and no
       internal-location element */
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml --test hn_master_parity_tests`
Expected: FAIL — either the file does not exist, or (more likely once written) the canonical comparison reports the first differing node: start with the header/image block and the shared options.

- [ ] **Step 3: Close the parity gaps the diff reveals**

Work the differences in the order the reference explains them: header/image settings (Task 2's emission), then catalog IDs and payment term, then the five shared options, then OFFER_PRICE handling (`PRECIO_FIJO_OPCION = None` → the sheet's value), then any HN-specific transforms (tab-derived fields, catalogs, staging images per `legacy/HN/CONTEXT.md:24-33`). Every rule change cites the reference line in a code comment, as the NI ports do. Never edit the baseline or the source fixture.

The 5A gate's "five shared options" are these, verbatim from `hn_core_master_sales.py:1058-1084` (the emission loop follows at `:1086-1088`; the NI twin dict is `core_master_sales.py:1058-1084` with the PRLN price 60.00 instead of 10.00):

| option-id | codes | prices (HNL) |
| --- | --- | --- |
| `prepagoOptions` | `PRLN` | `10.00` |
| `postpagoOptions` | `PPLN`, `PPR` | `0.00`, `0.00` |
| `mesesContratoOptions` | `18` | `0.00` |
| `planConEquipoOptions` | `PCELN`, `PCERP` | `0.00`, `0.00` |
| `planSinEquipoOptions` | `PSELN`, `PSER` | `0.00`, `0.00` |

Canonical master equality proves all five; the table is the map for reading a diff, not a second source of truth.

- [ ] **Step 4: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml --test hn_master_parity_tests`
Expected: PASS (canonical equality on both assertions).

- [ ] **Step 5: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS — including every NI suite unchanged.

```bash
git add rust
git commit -m "feat(rust): match the approved HN master baseline canonically"
```

---

### Task 5: HN sales parity (5A)

**Files:**
- Create: `rust/tests/hn_sales_parity_tests.rs`
- Modify: `rust/crates/application/src/ni/sales.rs` only where the parity diff proves a rule gap
- Test: `rust/tests/hn_sales_parity_tests.rs`

**Interfaces:**
- Consumes: the same generation path and helpers as Task 4; baseline `fixtures/hn/current-generated/HN-cargaX-sales.xml`.
- Produces: canonical equality of the generated HN sales catalog against the baseline.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn generated_hn_sales_matches_the_approved_baseline_canonically() {
    /* same flow as the master test, asserting against
       fixtures/hn/current-generated/HN-cargaX-sales.xml */
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml --test hn_sales_parity_tests`
Expected: FAIL with the first differing node named.

- [ ] **Step 3: Close the parity gaps the diff reveals**

Same discipline as Task 4: cite `hn_core_category_sales.py` for every rule change (display names, refinements, assignments, brand categories — the sales engine is shared, so HN gaps are usually constants or option lists, not traversal).

- [ ] **Step 4: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml --test hn_sales_parity_tests`
Expected: PASS.

- [ ] **Step 5: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): match the approved HN sales baseline canonically"
```

---

### Task 6: HN price book parity (5B)

**Files:**
- Create: `rust/tests/hn_pricebook_tests.rs`
- Modify: `rust/crates/application/src/ni/pricebook.rs`, `ni/pricing.rs` only where the parity diff proves a rule gap
- Test: `rust/tests/hn_pricebook_tests.rs`

**Interfaces:**
- Consumes: `rules_for(Country::Hn)` price book IDs, `legacy/HN/hn_core_pricebook_inventory.py` (106 lines — the whole reference), baselines `HN-cargaX-pricebook-HNL_list_price.xml` and `HN-cargaX-pricebook-HNL_sale_price.xml`.
- Produces: canonical equality for **both** books, with explicit assertions for price selection (which price column wins) and omitted SKUs (which products are absent from the books).

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn generated_hn_list_pricebook_matches_the_baseline_canonically() { /* as Task 4 */ }
#[test]
fn generated_hn_sale_pricebook_matches_the_baseline_canonically() { /* as Task 4 */ }
#[test]
fn the_price_selection_and_omitted_skus_follow_the_reference() {
    /* assert the reference's rules directly: the chosen price column and
       the SKUs the reference omits are absent/present as it dictates —
       read hn_core_pricebook_inventory.py and cite the lines */
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml --test hn_pricebook_tests`
Expected: FAIL — first differing node.

- [ ] **Step 3: Close the parity gaps the diff reveals**

The whole reference is 106 lines; read it end to end before changing code. The list/sale IDs come from rules (Task 1); selection and omission rules are the gate's substance.

- [ ] **Step 4: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml --test hn_pricebook_tests`
Expected: PASS.

- [ ] **Step 5: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): match the approved HN price book baselines"
```

---

### Task 7: HN inventory parity (5B)

**Files:**
- Create: `rust/tests/hn_inventory_tests.rs`
- Modify: `rust/crates/application/src/ni/inventory.rs` only where the parity diff proves a rule gap
- Test: `rust/tests/hn_inventory_tests.rs`

**Interfaces:**
- Consumes: `rules_for(Country::Hn).inventory_list` / `inventory_allocation`, baseline `HN-cargaX-inventory.xml`.
- Produces: canonical equality of the generated HN inventory, plus explicit assertions for allocation seeding (`"1000"` for new records) and omitted SKUs, and for the warnings the flow emits (5B's gate names them).

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn generated_hn_inventory_matches_the_baseline_canonically() { /* as Task 4 */ }
#[test]
fn new_records_are_seeded_with_the_reference_allocation() {
    /* HN_RULES.inventory_allocation == Some("1000") is applied exactly where
       hn_core_pricebook_inventory.py / the cabecera's INVENTARIO_ALLOCATION
       applies it; baseline records are preserved byte-for-byte */
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml --test hn_inventory_tests`
Expected: FAIL — first differing node.

- [ ] **Step 3: Close the parity gaps the diff reveals**

The NI inventory merge/policy code (Stage 3B/4A) already encodes "never invent stock"; HN differences are the seed value and the list ID. Cite the reference lines for each change.

- [ ] **Step 4: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml --test hn_inventory_tests`
Expected: PASS.

- [ ] **Step 5: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS.

```bash
git add rust
git commit -m "feat(rust): match the approved HN inventory baseline"
```

---

### Task 8: PhonePricingMatrix parity (5C)

**Files:**
- Create: `rust/tests/hn_phonepricingmatrix_tests.rs`, and the generator module the application chooses (see Interfaces)
- Modify: `rust/crates/application/src/generate_clean.rs` (emit the seventh artifact for HN), `rust/crates/application/src/lib.rs` if a new module needs wiring
- Test: `rust/tests/hn_phonepricingmatrix_tests.rs`

**Interfaces:**
- Consumes: `legacy/HN/hn_core_phone_pricing.py` (93 lines, with the Vlocity/provisional warning at `:1-9`), baseline `HN-cargaX-phonepricingmatrix.xml` (5,665 B, `artifact_kind: custom-object`).
- Produces: a `hn` module (e.g. `rust/crates/application/src/ni/phone_pricing.rs` — **ruling:** keep it beside the shared engine; the artifact is HN-only today, and a `hn/` module directory is not warranted for one file) generating the custom-object XML; canonical parity against the baseline; and the provisional-source marking the gate requires: Sheet-generated objects are labeled provisional in the output/manifest such that no official-price claim is made (the reference: "Vlocity sigue siendo la fuente oficial; los importes NO son los oficiales").

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn generated_hn_phonepricingmatrix_matches_the_baseline_canonically() { /* as Task 4 */ }
#[test]
fn sheet_generated_objects_are_marked_provisional() {
    /* every object the sheet produced carries the provisional marker the
       reference's warning implies, and nothing claims to be an official
       price; cite hn_core_phone_pricing.py:1-9 */
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `$cargo test --manifest-path rust/Cargo.toml --test hn_phonepricingmatrix_tests`
Expected: FAIL — the generator does not exist.

- [ ] **Step 3: Implement the generator from the reference**

The reference is 93 lines: port its IDs, fields, and omissions exactly; wire emission into the HN clean bundle (`generate_clean.rs`) so the run produces the file; keep NI's bundle unchanged (NI must not gain a PhonePricingMatrix file — the NI parity suites and the two-file contract guard this).

- [ ] **Step 4: Run tests to verify they pass**

Run: `$cargo test --manifest-path rust/Cargo.toml --test hn_phonepricingmatrix_tests`
Expected: PASS.

- [ ] **Step 5: Run gates and commit**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS — NI's bundle is still exactly its own files.

```bash
git add rust
git commit -m "feat(rust): add the HN PhonePricingMatrix generator with provisional marking"
```

---

### Task 9: Stage 5 verification report, release, and push

**Files:**
- Create: `docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md`
- Test: none (documentation task)

**Interfaces:**
- Consumes: Tasks 1-8.
- Produces: the exit-gate evidence document and the pushed branch.

- [ ] **Step 1: Write the report**

Record the Stage 5 exit gates (`docs/roadmap/2026-12-01-rust-migration-plan.md:121-142`):

| Gate line | Verdict | Evidence |
| --- | --- | --- |
| 5A — master/sales match the approved HN baseline, including all five shared options and HNL behavior | **this stage** | `hn_master_parity_tests` + `hn_sales_parity_tests` (canonical) and `hn_inspection_tests`; the shared options and HNL are inside the canonical equality, with the reference section cited in code comments |
| 5B — both pricebooks and inventory match baseline, including price selection, omitted SKUs, allocation, and warnings | **this stage** | `hn_pricebook_tests` (two books + selection/omission assertions), `hn_inventory_tests` (allocation + omitted SKUs + warnings) |
| 5C — IDs, fields, omissions, and provisional-source behavior match expected custom objects; Vlocity remains the official source | **this stage** | `hn_phonepricingmatrix_tests` (canonical + provisional marking); the report states explicitly that no official-price claim is made for Sheet-generated objects |
| 5D — deletion sets, dependency guard, and ordering match expected XML | **deferred: blocked** | no fixture exists; inputs required are an "Old export + current sales" pair (`business-rules-and-parity.md:179`) the user must supply, like GT |
| 5E — every country defaults to internal location `/`; optional external mode produces approved outputs with its URL/verification settings; network checks marked unavailable | **this stage** | `NI_RULES.image_external_url == None` + NI parity (internal `/` proven by the NI baseline), `HN_RULES.image_external_url == Some(...)` + the HN header assertion (external with both URLs, exactly the baseline), `image_check_url` carried but unread by any I/O path (unit test), and this report's statement that no test performs network calls |

Also record: the rules-extraction shape and why `ni_rules` became `rules.rs`; the HN constants table with their reference lines; the image-settings ruling (baseline is the truth if verification shaped the captured groups); every execution-time ruling from the ledger; the `ni/` module-naming debt left in place; and the exact commands with the final test count.

- [ ] **Step 2: Run the full gate battery**

Run: `$cargo fmt --manifest-path rust/Cargo.toml --check && $cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings && $cargo test --manifest-path rust/Cargo.toml --workspace && $cargo build --manifest-path rust/Cargo.toml --release`
Expected: PASS. Record the exact test count in the SDD ledger.

- [ ] **Step 3: Commit and push**

```bash
git add docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md
git commit -m "docs: record Stage 5 HN clean bundle verification"
git push origin feat/ni-sheet-staging-merge
```

Push target: `makrozai/catalog-studio` (the only origin). Never force-push.
