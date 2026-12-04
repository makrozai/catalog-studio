# NI operations — generation, import, merge, and deletion

This is the end-to-end run configuration for Nicaragua (NI): which inputs the
repository contains, what the generate flow produces, the Business Manager
import order, the optional staging merge, the sales-deletion flow, and the
known data caveats. Every claim cites the repository file it came from.

GT is blocked and generates nothing; see `fixtures/gt/STATUS.md`.

## Quick path

1. Generate: open the app, country **NI**, pick the canonical workbook
   (`fixtures/ni/source/source.xlsx`), inspect findings, generate.
2. Export from the Result view to a folder of your choice — the two catalog
   XMLs (plus artifacts when enabled) and `manifest.json` land there.
3. Import in Business Manager: `NI-<fecha>-master.xml` first, then
   `NI-<fecha>-sales.xml`, then reindex (`NI/CONTEXT.md:131-134`).
4. Optional: staging merge (preview → review → decide → apply), or a
   sales-deletion preview for cleanup runs.

## Inputs (exact repository paths)

| Input | Path | Purpose |
|---|---|---|
| Canonical NI workbook | `fixtures/ni/source/source.xlsx` (+ `manifest.json`) | The local XLSX the Rust app reads; frozen from the Sheet's formatted values (`fixtures/README.md:18`) |
| Original Drive export | `fixtures/ni/source/source-original.xlsx` | Raw typed/formula values, kept for compatibility tests (`fixtures/README.md:19-20`) |
| Approved clean baselines | `fixtures/ni/current-generated/NI-cargaX-{master,sales}.xml` (+ `manifest.json`) | Parity targets for clean generation (`fixtures/README.md:10`) |
| Approved merge baseline | `fixtures/ni/current-generated/NI-2026-12-01-{master,sales}.xml`, `fixtures/ni/merge-baseline/` (+ `manifest.json`) | Approve-all merge parity inputs and targets (`docs/audit/2026-12-04-stage4a-merge-engine-verification.md:29-31`) |
| Staging snapshots (merge inputs) | `fixtures/ni/merge-baseline/backup_25-11-26_master_NI.xml`, `fixtures/ni/merge-baseline/backup_25-11-26_storefront_NI.xml` | The paired staging master/storefront for merge (`docs/audit/2026-12-04-stage4a-merge-engine-verification.md:29-31`) |
| Business Manager baseline artifacts | `fixtures/ni/current-bm/` (+ `manifest.json`) | The five user-provided BM XMLs (master/sales/two pricebooks/inventory) used for structure and merge (`docs/audit/2026-12-02-ni-pricebook-inventory-baseline.md:7-13`) |
| Old storefront export (deletion) | `fixtures/ni/merge-baseline/backup_25-11-26_storefront_NI.xml` | The "old export" half of the deletion pair (feature spec S2, `odd/tasks/ni-hn-functional.md`) |

The legacy Python flow reads the live Google Sheet through a service account
instead (`NI/CONTEXT.md:30-36`); the app path above is local and credential-free.

## Generate flow (clean, no staging)

In the app: pick country **NI**, select the workbook (`rust/ui/generate.slint:23`),
run inspection, then confirm generation (`rust/ui/generate.slint:25-27`).
Optional artifacts are behind the `include_artifacts` toggle
(`rust/ui/generate.slint:12`).

Files produced (names are the contract, pinned in
`rust/crates/countries/src/rules.rs:322-327`):

| File | Always? |
|---|---|
| `NI-cargaX-master.xml` | yes |
| `NI-cargaX-sales.xml` | yes |
| `NI-cargaX-pricebook-list.xml` | artifacts enabled |
| `NI-cargaX-pricebook-sale.xml` | artifacts enabled |
| `NI-cargaX-inventory.xml` | artifacts enabled |

The generate flow holds the bundle in memory; nothing is written until you
export from the Result view, which writes the catalog files, the artifacts,
and `manifest.json` into the folder you pick (`rust/src/lib.rs:1265-1294`).

### What the findings mean

Findings are structured codes with counters, not free text
(`docs/audit/2026-12-02-stage2-verification.md:31-33`):

- **Inspection (pre-generation):** `TAB_MISSING`, `COLUMN_MISSING`,
  `HEADER_ROW_MISSING` (Error), `SHEET_EMPTY` (Warning), `TAB_EXTRA` (Info)
  — workbook structure problems; Errors cancel unless you generate anyway.
- **Generation (NI clean set, pinned so no new code ships unnoticed):**
  `ROW_DUPLICATE_ITEM` (duplicate `ITEM_CODE`, first row kept),
  `CATEGORY_ROW_INVALID`, `CATEGORY_PATH_UNMATCHED` (out-of-tree path, not
  assigned), `OPTION_PRICE_MISSING`, `IMAGE_UNVERIFIED`
  (`docs/audit/2026-12-02-stage3a-ni-clean-verification.md:35-39`).
- Warnings do not fail the run; current warnings are preserved behavior
  (`docs/audit/2026-12-01-business-rules-and-parity.md:39`).

## Business Manager import order (NI)

From `NI/CONTEXT.md:131-134`:

1. `NI-<fecha>-master.xml` → catalog `NI_master_catalog`
2. `NI-<fecha>-sales.xml` → catalog `NI_catalog_storefront`
3. Reindex the site's search.

The repository records import **modes only for HN**
(`salida_hn/carga-2026-12-04/LEEME.txt:6-14`); no NI mode instruction exists
in-repo, so confirm REPLACE/MERGE settings with the operator procedure before
importing. The optional NI price books/inventory were historically loaded in
BM manually (`HN/CONTEXT.md:33`); the app generates them with the same IDs
(`NIO_list_price`, `NIO_sale_price`, `NI_ecomm_inventory`) documented in
`docs/audit/2026-12-02-ni-pricebook-inventory-baseline.md:11-13`.

## Merge flow (staging)

Inputs — four explicit catalog paths, no folder discovery or date inference
(`docs/audit/2026-12-03-stage4b-merge-review-ui-verification.md:43`):

- generated (clean): `NI-cargaX-master.xml`, `NI-cargaX-sales.xml`
- staging: `backup_25-11-26_master_NI.xml`, `backup_25-11-26_storefront_NI.xml`
- optional six artifact paths behind the "Incluir precios e inventario" toggle
  (`rust/ui/merge.slint:25-31`)
- an output folder and a `<fecha>` label (`rust/ui/merge.slint:32-33`)

Decision flow in the Merge view (`rust/ui/merge.slint:45-54`):
**preview** (`start-inspection` shows every change with pending/approved/
rejected counters) → **review** (filter by state) → **decide** (global, per
entity, or per attribute, with overrides) → **apply**. Apply refuses before
reading anything while any decision is unresolved (`rust/src/lib.rs:938-946`),
so no pending change is silently applied.

Outputs land under `<output-folder>/merge-<fecha>-<n>/`, written atomically:
the two importable XMLs (`NI-<fecha>-master.xml`, `NI-<fecha>-sales.xml`),
merged artifacts when enabled, `merge-decision.json` (the decision report,
not a BM import), and `manifest.json`
(`rust/crates/infrastructure/src/merge_emit.rs:10-44`,
`docs/audit/2026-12-04-stage4a-merge-engine-verification.md:11`).

The legacy equivalent is the six-path script
`NI/ni_staging_merge.py …` or the combined runner `NI/ni_generar.py`
(`README.md:80-92`). The legacy behavior it must reproduce — staging fills
what the Sheet does not generate; the Sheet wins everywhere else — is
documented in `NI/CONTEXT.md:138-147`.

## Sales-deletion flow

Purpose: produce the XML of categories/assignments that exist in the **old
storefront export** but not in the **current sales** document, for a cleanup
run.

- Inputs (NI): old export
  `fixtures/ni/merge-baseline/backup_25-11-26_storefront_NI.xml` + current sales
  `fixtures/ni/current-generated/NI-cargaX-sales.xml` (feature spec S2,
  `odd/tasks/ni-hn-functional.md`).
- Output name: `NI-cargaX-sales-ELIMINAR.xml`, following the reference
  pattern `<prefix>-sales-ELIMINAR.xml`
  (`rust/tests/sales_deletion_tests.rs:382-391`,
  `HN/hn_eliminar_sales.py:57`).
- **Dependency guard:** if a *current* category hangs from a category selected
  for deletion, the run refuses with an error and produces no document
  (`rust/crates/application/src/engine/deletion.rs:166-189`,
  `HN/hn_eliminar_sales.py:48-50`).
- **Ordering:** categories children-before-parents (descending depth, then id
  ascending), and `<category>` elements before `<category-assignment>` per the
  XSD (`rust/crates/application/src/engine/deletion.rs:191-227`,
  `HN/hn_eliminar_sales.py:54-59`).
- Import mode: **DELETE** in `Catalogs > Import`. The only in-repo instruction
  for this mode is the HN reference script (`HN/hn_eliminar_sales.py:9`); the
  NI file is the same catalog-import class produced by the same engine.

The app's Deletion view currently **previews**: it runs the engine over the
two picked files and shows category/assignment counts plus the output file
name; it does not write the deletion document
(`rust/src/lib.rs:1092-1151`). No legacy NI deletion script exists — the NI
expectations are engine-proven (independent set difference computed by the
test, `rust/tests/sales_deletion_tests.rs:290`), not reference-proven
(`odd/tasks/ni-hn-functional.md`, spec S2).

## Images

NI images are internal: `<internal-location base-path="/"/>`, inside
`Catalogs/NI_master_catalog/default/<ITEM_CODE>/`, with no URL verification
(`NI/CONTEXT.md:192`; `docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:17`).
The Generate view's optional image-cache field therefore changes nothing for
NI runs — it exists for countries that verify external image URLs (HN).

## Known data caveats

- **Provisional plan-option price:** plan options currently carry the
  temporary fixed `666.00 NIO` (`NI/CONTEXT.md:156`,
  `docs/audit/2026-12-01-business-rules-and-parity.md:52`).
- **Out-of-tree category paths:** three paths are reported and not assigned
  (`docs/audit/2026-12-01-baseline-verification.md:36`).
- **Products without category:** `I02.9622.368` and `I14.7413.045` inherit
  their staging assignments; `I02.9622.654` has neither and stays without
  category (not visible in the storefront)
  (`docs/audit/2026-12-01-baseline-verification.md:37`, `NI/CONTEXT.md:163`).
- **Pricebook baseline snapshot:** `ni-*-1-12-2026.xml` is a different
  snapshot from the current Sheet (two staging-only products, differing
  prices); value parity against it is explicitly not claimed
  (`docs/audit/2026-12-02-ni-pricebook-inventory-baseline.md:17-24`).
- **Inverse-price baseline rows:** `I02.9622.603` and `I02.9622.635` have
  list < sale in the baseline; treatment is an open decision, not something
  clean generation reproduces (`docs/audit/2026-12-03-stage3b-ni-artifacts-verification.md:90`).
- **Empty stock column:** the Sheet's `ATTR_LIMITE_INVENTARIO` is empty, so
  clean inventory emits no invented `<allocation>`; merge keeps baseline stock
  until the Sheet provides a value (`docs/audit/2026-12-02-ni-pricebook-inventory-baseline.md:85-91`).
- **Duplicate `ITEM_CODE`:** first row wins with a warning; the duplicate
  `LIST_PRICE` header is read first-occurrence-wins
  (`docs/audit/2026-12-02-stage3a-ni-clean-verification.md:76`,
  `docs/audit/2026-12-03-stage3b-ni-artifacts-verification.md:58`).

## Checklist

- [ ] Workbook selected is the canonical fixture or its current Sheet export
- [ ] Error findings reviewed before generating anyway
- [ ] Import order followed: master → sales → reindex
- [ ] Merge outputs imported (not `merge-decision.json`) when staging is used
- [ ] Deletion preview shows a refused guard or expected counts before any BM DELETE run

## Related documents

- [HN operations](hn.md)
- [Business rules and parity](../audit/2026-12-01-business-rules-and-parity.md)
- [Stage dashboard](../audit/2026-12-03-stage-dashboard.md)
- [Migration roadmap](../roadmap/2026-12-01-rust-migration-plan.md)
