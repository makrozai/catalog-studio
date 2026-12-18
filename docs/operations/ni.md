# NI operations — generation, import, merge, and deletion

This is the end-to-end run configuration for Nicaragua (NI): which inputs the
repository contains, what the generate flow produces, the Business Manager
import order, the optional staging merge, the sales-deletion flow, and the
known data caveats. Every claim cites the repository file it came from.

GT is blocked and generates nothing; see `fixtures/gt/STATUS.md`.

## Quick path

1. Generate: open the app, country **NI**, pick the canonical workbook
   (`fixtures/ni/source/source.xlsx`), inspect findings, generate.
2. The app writes by itself into the configured output folder
   (**Configuraciones → Carpeta de salida**), structure
   `<ruta>\<YYYY-MM-DD>\NI\limpia\` — the
   two catalog XMLs (plus artifacts when enabled) and `manifest.json` land
   there; there is no export step. A same-day rerun asks first: **Reemplazar**
   rewrites the folder, **Generar nuevo** uses `fecha_1`, **Cancelar** writes
   nothing. Without a configured folder the run is refused with
   "Configura la carpeta de salida en Configuraciones".
3. Import in Business Manager: `NI-cargaX-master.xml` first, then
   `NI-cargaX-sales.xml`, then reindex (`legacy/NI/CONTEXT.md:131-134`).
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
instead (`legacy/NI/CONTEXT.md:30-36`); the app path above is local and credential-free.

## Generate flow (clean, no staging)

In the app: pick country **NI** (`rust/ui/generate.slint:59-75`), select the
workbook (`rust/ui/generate.slint:118-121`), run inspection, then confirm
generation (`rust/ui/generate.slint:192-195`). Optional artifacts are behind
the `include_artifacts` toggle (`rust/ui/generate.slint:176-178`).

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
confirm, and then the app writes the catalog files, the artifacts, and
`manifest.json` itself into `<ruta>\<YYYY-MM-DD>\NI\limpia\` under the
configured output folder, showing a centered result modal with the full path
(`rust/src/lib.rs:530-547`, `rust/crates/infrastructure/src/output_path.rs:110-132`).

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

From `legacy/NI/CONTEXT.md:131-134`:

1. `NI-cargaX-master.xml` → catalog `NI_master_catalog`
2. `NI-cargaX-sales.xml` → catalog `NI_catalog_storefront`
3. Reindex the site's search.

The repository records import **modes only for HN**
(`salida_hn/carga-2026-12-04/LEEME.txt:6-14`); no NI mode instruction exists
in-repo, so confirm REPLACE/MERGE settings with the operator procedure before
importing. The optional NI price books/inventory were historically loaded in
BM manually (`legacy/HN/CONTEXT.md:33`); the app generates them with the same IDs
(`NIO_list_price`, `NIO_sale_price`, `NI_ecomm_inventory`) documented in
`docs/audit/2026-12-02-ni-pricebook-inventory-baseline.md:11-13`.

## Merge flow (staging)

Inputs — four explicit catalog paths, no folder discovery or date inference
(`docs/audit/2026-12-03-stage4b-merge-review-ui-verification.md:43`):

- generated (clean): `NI-cargaX-master.xml`, `NI-cargaX-sales.xml`
- staging: `backup_25-11-26_master_NI.xml`, `backup_25-11-26_storefront_NI.xml`
- optional six artifact paths behind the "Incluir precios e inventario" toggle
  (`rust/ui/merge.slint:26-32`)
- no date field: the preview lines render the clean-style names from the
  country's `output_prefix` pushed as `output_prefix`
  (`rust/ui/merge.slint:33-36`), and the destination is the configured output
  root pushed as `output_root_ready`/`output_preview`
  (`rust/ui/merge.slint:37-49`), so there is no output-folder picker

Decision flow in the Merge view (`rust/ui/merge.slint:51-56`):
**preview** (`start-inspection` shows every change with pending/approved/
rejected counters) → **review** (filter by state) → **decide** (global, per
entity, or per attribute, with overrides) → **apply**. Apply refuses before
reading anything while any decision is unresolved (`rust/src/lib.rs:1268-1276`),
so no pending change is silently applied.

Outputs land under `<ruta>\<YYYY-MM-DD>\NI\merge\`, written atomically: the
two importable XMLs keep the clean-generation names
(`NI-cargaX-master.xml`, `NI-cargaX-sales.xml`, from the country rules'
`output_prefix`), merged artifacts when enabled with the same clean names,
`merge-decision.json` (the decision report, not a BM import), and
`manifest.json`. A same-day rerun asks first (**Reemplazar** /
**Generar nuevo** / **Cancelar**), and Replace rewrites only
`<fecha>\NI\merge` (`rust/crates/infrastructure/src/merge_emit.rs:10-44`,
`rust/src/lib.rs:1326-1343`,
`docs/audit/2026-12-04-stage4a-merge-engine-verification.md:11`).

The legacy equivalent is the six-path script
`legacy/NI/ni_staging_merge.py …` or the combined runner `legacy/NI/ni_generar.py`
(`README.md:80-92`). The legacy behavior it must reproduce — staging fills
what the Sheet does not generate; the Sheet wins everywhere else — is
documented in `legacy/NI/CONTEXT.md:138-147`.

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
  `legacy/HN/hn_eliminar_sales.py:57`).
- The shared rules - dependency guard, ordering, XSD order, and the DELETE
  import mode - live in [sales-deletion.md](sales-deletion.md) with their
  citations.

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
(`legacy/NI/CONTEXT.md:192`; `docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:17`).
The Generate view's optional image-cache field therefore changes nothing for
NI runs — it exists for countries that verify external image URLs (HN).

## Known data caveats

- **Provisional plan-option price:** plan options currently carry the
  temporary fixed `666.00 NIO` (`legacy/NI/CONTEXT.md:156`,
  `docs/audit/2026-12-01-business-rules-and-parity.md:52`).
- **Out-of-tree category paths:** three paths are reported and not assigned
  (`docs/audit/2026-12-01-baseline-verification.md:36`).
- **Products without category:** `I02.9622.368` and `I14.7413.045` inherit
  their staging assignments; `I02.9622.654` has neither and stays without
  category (not visible in the storefront)
  (`docs/audit/2026-12-01-baseline-verification.md:37`, `legacy/NI/CONTEXT.md:163`).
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
