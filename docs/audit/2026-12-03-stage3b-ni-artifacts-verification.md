# Stage 3B verification — NI price books and inventory

**Date:** 2026-12-03 · **Branch:** `feat/ni-sheet-staging-merge`
**Plan:** `docs/superpowers/plans/2026-12-02-stage3b-ni-artifacts.md` (6 tasks, all complete)
**Scope:** NI list/sale price books and the NI inventory list as **optional** artifacts. The clean-result UI is Stage 3C; staging merge is Stage 4; GT remains blocked.

## Toolchain

No dependency was added in this stage. Unchanged from Stage 3A: rustc/cargo 1.100.1, edition 2024, `calamine` 0.39.0, `rust_xlsxwriter` 0.105.0, `quick-xml` 0.42.0, `unicode-normalization` 0.1.26, `serde`/`serde_json` 1.0.x.

## User decisions this plan implements

Taken before planning, on 2026-12-02:

1. **Price selection** — reuse the HN rule verbatim (`docs/audit/2026-12-01-business-rules-and-parity.md:107-109`): POSPAGO → both = `OFFER_PRICE`; PLAN → both = `LIST_PRICE`; PREPAGO/OTRO/PLANFIJO → `LIST_PRICE`/`OFFER_PRICE` when `LIST_PRICE > OFFER_PRICE > 0`, otherwise both = `OFFER_PRICE` (or `LIST_PRICE` when `OFFER_PRICE` is zero). Only positive prices produce a record.
2. **Inventory coverage** — one record per Sheet product with a positive price; `<allocation>` only when `ATTR_LIMITE_INVENTARIO` has a value.

## Exit-gate verdict (roadmap Stage 3, line 2)

> *NI price books/inventory, when enabled, contain only Sheet-covered products and match the approved NI auxiliary baseline/mapping; absent stock values are not invented.*

| Clause | Verdict | Evidence |
| --- | --- | --- |
| Sheet-covered products only | **PASS** | `generated_price_books_carry_only_sheet_products` asserts every `product-id` in both books comes from the Sheet; `the_inventory_and_price_books_agree_on_which_products_exist` asserts the inventory and the list book cover exactly the same ids |
| Matches the approved auxiliary baseline/mapping | **PASS (structure and mapping), values not claimed** | see "What is and is not compared" below |
| Absent stock values are not invented | **PASS** | `an_absent_limit_never_invents_stock`, `unpriced_products_get_no_inventory_record`, the `INVENTORY_ALLOCATION_ABSENT` finding, and the manifest note `inventory-allocation=absent-when-sheet-empty` |

### What is and is not compared

`docs/audit/2026-12-02-ni-pricebook-inventory-baseline.md` establishes that `ni-*-1-12-2026.xml` is a **different snapshot** from the current Sheet: the provided master holds two staging-only products, and price values differ (for example `I01.9622.599` is `1500.00` in the baseline list book while the Sheet shows `20616,9`). Value parity against those files is therefore **not claimed and not tested**.

What is matched:

- **Structure**: namespace `…/pricebook/2006-10-31` and `…/inventory/2007-05-31`, header ids `NIO_list_price`, `NIO_sale_price` with `<parent>NIO_list_price</parent>`, `NI_ecomm_inventory`, the `<amount quantity="1">` shape, and the inventory record field set (`allocation`, `perpetual`, `preorder-backorder-handling`, `ats`, `on-order`, `turnover`).
- **Correlation**: in the reference, `perpetual="true"` appears on exactly the 2 records that lack `<allocation>` and `perpetual="false"` on the 220 that have it. `allocation_and_perpetual_follow_the_reference_correlation` reproduces that rule.
- **Mapping**: the approved price-selection rule above, applied per product type.

### Intentional structural difference

The reference carries `<allocation-timestamp>` on every record. The Rust artifacts omit it: a real timestamp would make repeated runs differ, and clean generation has no authoritative one. This is the only known deviation from the reference element set.

## Observed numbers (independent cross-check)

An independent PowerShell application of the approved rule over `fixtures/ni/source/formatted-values.json` produced, and the pinned test confirms:

| Metric | Value |
| --- | ---: |
| Product rows (equipment + both plan tabs) | 100 |
| Products with a usable price | 32 |
| Inventory records emitted | 32 |
| Products without a usable price (`PRICE_NOT_COVERED`) | 68 |
| Products without `ATTR_LIMITE_INVENTARIO` (`INVENTORY_ALLOCATION_ABSENT`) | 32 |

The whole NI fixture currently has an empty `ATTR_LIMITE_INVENTARIO`, so **every** inventory record is emitted without `<allocation>` — the no-invented-stock path is the one the real data exercises.

### Defect found and fixed while gathering this evidence

`PLANES POSTPAGO` carries **`LIST_PRICE` twice**: column 9 holds the five plan prices, column 226 the three fixed-plan values. `ProductRow::from_cells` built its header index with last-occurrence-wins, so plan rows read the empty second column and five products vanished from both price books (27 instead of 32). The index now keeps the **first** occurrence. `LIST_PRICE` is the only duplicate header across the four tabs, and no Stage 3A path reads it, so master/sales parity was unaffected and re-verified. Fixed in `2bfa492`, pinned by `the_priced_sku_count_is_pinned_for_this_fixture`.

## Catalog contract unchanged

| Check | Result |
| --- | --- |
| `Artifacts::Disabled` (the default `run`) produces exactly two catalog files, no artifact fields, no extra findings | `disabled_artifacts_keep_the_stage_3a_bundle_untouched` |
| `Artifacts::Enabled` adds exactly three named artifacts while `files` stays the master/sales pair | `enabled_artifacts_add_exactly_three_files_without_touching_the_catalog_pair` |
| `manifest.outputs` still lists only the two catalog files; artifacts live in `manifest.artifacts` | `the_manifest_still_records_only_the_two_catalog_outputs` |
| Every Stage 3A test still passes with the new fields present | workspace run |

## Determinism

`artifacts_are_byte_stable_across_runs` hashes the canonical form of all three artifacts from two independent runs. Combined with the omission of `allocation-timestamp`, artifact content contains no run-varying value.

## Commands run

```text
cargo fmt --manifest-path rust/Cargo.toml --check
cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings
cargo test   --manifest-path rust/Cargo.toml --workspace
cargo build  --manifest-path rust/Cargo.toml --release
```

Through `.superpowers/sdd/2026-12-02-stage3b-ni-artifacts/cargo.cmd`, which sources `VsDevCmd.bat -arch=x64`.

**111 tests passing, 2 ignored** (the two ignored tests are Stage 2 maintenance tools: regenerating the template expectation files and exporting a workbook for a manual Excel check).

## Open items

1. **Stage 3C** — production Slint shell and the clean-result screen (roadmap Stage 3 work item 6). Not started.
2. **Stage 4** — staging merge, which is where baseline price values are updated.
3. **The two inverse-price baseline rows** (`I02.9622.603`, `I02.9622.635`) are a baseline-snapshot artifact: the Sheet shows `LIST_PRICE > OFFER_PRICE` for both (61356,99/56422,99 and 18775,99/17602,99). Clean generation never reproduces an inverted pair; the explicit treatment decision belongs to Stage 4, where baseline values are written.
4. **GT** — still blocked on real source files (`fixtures/gt/STATUS.md`).
5. **`allocation-timestamp`** remains absent by design; revisit only if Business Manager rejects records without it, in which case a deterministic value sourced from the run manifest is the candidate.
