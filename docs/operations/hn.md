# HN operations — generation, import, merge, and deletion

This is the end-to-end run configuration for Claro Honduras (HN): repository
inputs, the generate flow and its findings, the six-file Business Manager
import order from the shipment LEEME, the staging merge, the sales-deletion
flow, the optional image cache, and the known data caveats. Every claim cites
the repository file it came from.

GT is blocked and generates nothing; see `fixtures/gt/STATUS.md`.

## Quick path

1. Generate: app country **HN**, canonical workbook
   `fixtures/hn/source/source.xlsx`, optional image cache, artifacts on for a
   full shipment. The app then writes the bundle by itself into
   `<ruta>\<YYYY-MM-DD>\HN\limpia\` under the configured output folder
   (**Configuraciones → Carpeta de salida**); there is no export step, and a
   same-day rerun asks before overwriting (Reemplazar / Generar nuevo /
   Cancelar).
2. Import in Business Manager **in this order**
   (`salida_hn/carga-2026-12-04/LEEME.txt:6-14`): master (REPLACE) → sales
   (MERGE) → list price book (MERGE) → sale price book (MERGE, after the
   list) → inventory (MERGE) → phone pricing matrix (MERGE).
3. Rebuild the search index: Merchant Tools > Search > Search Indexes →
   Product Index + Suggestion Index → Rebuild
   (`salida_hn/carga-2026-12-04/LEEME.txt:14`).
4. Check the expected counts against the LEEME's "Resultado esperado" and the
   pending-data notes below.

## Inputs (exact repository paths)

| Input | Path | Purpose |
|---|---|---|
| Canonical HN workbook | `fixtures/hn/source/source.xlsx` (+ `manifest.json`) | Local XLSX the app reads (`fixtures/README.md:12,18`) |
| Approved clean baselines | `fixtures/hn/current-generated/` — `HN-cargaX-{master,sales}.xml`, both price books, inventory, phone pricing matrix (+ `manifest.json`) | Parity targets for every HN artifact group (`fixtures/README.md:13`) |
| Staging snapshot (merge) | `fixtures/hn/merge-baseline/back_master_HN.xml`, `fixtures/hn/merge-baseline/backup_storefront_HN.xml` | Promoted copies of the local `STAGINGSTORE/` pair with hashes (`fixtures/hn/merge-baseline/manifest.json:21-42`; `STAGINGSTORE/` itself is untracked, `README.md:43`) |
| Merge baselines (pending approval) | `fixtures/hn/merge-baseline/HN-2026-12-01-{master,sales}.xml`, `manual/`, `reporte-staging.json` | New engine-produced merge outputs presented for business approval (`fixtures/hn/merge-baseline/manifest.json:7-19`) |
| Deletion pair | old export `STAGINGSTORE/backup_storefront_HN.xml` (hash recorded) + current sales `fixtures/hn/current-generated/HN-cargaX-sales.xml` | Inputs of the captured deletion run (`fixtures/hn/deletion/manifest.json:12-22`) |
| Image verification cache | `fixtures/hn/HN-imagenes-cache.json` | Byte-identical promotion of the cache used by the baseline run (`docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:65`) |

## Generate flow (clean, no staging)

Legacy commands (run from an output folder; XMLs land in the current
directory) are in `legacy/HN/CONTEXT.md:9-14`. In the app: pick country **HN**,
select the workbook, optionally pick the image cache, inspect, generate
(`rust/ui/generate.slint:59-195`).

Files produced (six-file bundle; names pinned in
`rust/crates/countries/src/rules.rs:329-334` and the bundle-contract test
`rust/tests/hn_clean_bundle_contract_tests.rs:18`):

| File | Role |
|---|---|
| `HN-cargaX-master.xml` | Master catalog |
| `HN-cargaX-sales.xml` | Sales catalog |
| `HN-cargaX-pricebook-HNL_list_price.xml` | List price book |
| `HN-cargaX-pricebook-HNL_sale_price.xml` | Sale price book |
| `HN-cargaX-inventory.xml` | Inventory list `HN_ecomm_inventory` |
| `HN-cargaX-phonepricingmatrix.xml` | Optional/provisional custom objects (artifacts enabled) |

After you confirm, the app writes catalog files + artifacts +
`manifest.json` itself into `<ruta>\<YYYY-MM-DD>\HN\limpia\` under the
configured output folder, showing a centered result modal with the full path
(`rust/src/lib.rs:530-547`).

### What the findings mean

- Structural inspection findings (missing tab/column/header, empty sheet,
  extra tabs) behave as in NI — see
  [ni.md](ni.md#what-the-findings-mean).
- HN generation findings observed on the real sheet: 25 ×
  `ROW_DUPLICATE_ITEM` (duplicate equipment rows, first kept — pre-existing
  sheet data), 1 × `IMAGE_VERIFICATION_UNAVAILABLE` (no image cache
  supplied), `PRICE_NOT_COVERED` (SKU with no usable price), and
  `INVENTORY_ALLOCATION_ABSENT` — pinned as the exact HN finding multiset in
  `docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:130-133`.
- Warnings do not block generation (`docs/audit/2026-12-01-business-rules-and-parity.md:39`).

## Business Manager import order (HN)

From `salida_hn/carga-2026-12-04/LEEME.txt:6-14` — site "Claro Honduras",
`Import & Export > Upload`, **in this order**:

| # | File | BM location | Mode |
|---|---|---|---|
| 1 | `HN-cargaX-master.xml` | Catalogs > Import | REPLACE (do **not** tick "Delete all catalog content") |
| 2 | `HN-cargaX-sales.xml` | Catalogs > Import | MERGE |
| 3 | `HN-cargaX-pricebook-HNL_list_price.xml` | Price Books > Import | MERGE |
| 4 | `HN-cargaX-pricebook-HNL_sale_price.xml` | Price Books > Import | MERGE (after #3) |
| 5 | `HN-cargaX-inventory.xml` | Inventory Lists > Import | MERGE |
| 6 | `HN-cargaX-phonepricingmatrix.xml` | Custom Objects > own upload | MERGE |
| 7 | Rebuild | Merchant Tools > Search > Search Indexes | Product Index + Suggestion Index → Rebuild |

Expected result of that shipment (`salida_hn/carga-2026-12-04/LEEME.txt:16-22`):
master 189 products (the "Finished (N data errors)" products belong to
another catalog of the instance and are **not** updated — normal), sales
29 categories / 297 assignments, 104 prices per price book, 104 inventory
records, 51 phone-pricing objects.

Import caveats from the LEEME (`salida_hn/carga-2026-12-04/LEEME.txt:33-38`): MERGE does not delete previous
assignments — phones that moved PREPAGO → POSPAGO can remain in the site's
prepago category until those assignments are removed — and `I.7033.344` keeps
showing old assignments/attributes until its catalog-ownership conflict is
resolved. The catalog-ownership product list is in `legacy/HN/CONTEXT.md:65-69`.
Deleting catalog content is a separate operation: `legacy/HN/CONTEXT.md:82-83` records
`HN-cargaX-master-ELIMINAR.xml` with DELETE mode for products Replace does not
remove.

## Merge flow (staging)

Same engine and view as NI ([ni.md](ni.md#merge-flow-staging)); HN is
configured explicitly rather than inheriting NI behavior:

- Inputs: generated `HN-cargaX-{master,sales}.xml` + staging
  `back_master_HN.xml` / `backup_storefront_HN.xml`
  (`fixtures/hn/merge-baseline/manifest.json:4,21-42`).
- Artifact policies: price books `HNL_list_price` / `HNL_sale_price`,
  inventory `HN_ecomm_inventory`; artifact files behind the same toggle
  (feature spec S3, `odd/tasks/ni-hn-functional.md`).
- Outputs keep the clean-generation names, derived from `rules.output_prefix`
  (`bundle_names`): `HN-cargaX-master.xml` / `HN-cargaX-sales.xml`, plus
  `HN-cargaX-pricebook-HNL_list_price.xml`,
  `HN-cargaX-pricebook-HNL_sale_price.xml` and `HN-cargaX-inventory.xml` when
  artifacts are enabled, under `<ruta>\<YYYY-MM-DD>\HN\merge\` with
  `merge-decision.json` and `manifest.json`; a same-day rerun asks first
  (**Reemplazar** / **Generar nuevo** / **Cancelar**)
  (`rust/crates/application/src/merge_bundle.rs:294-315`,
  `rust/crates/infrastructure/src/merge_emit.rs:10-44`,
  `rust/src/lib.rs:1326-1343`).
- Flow: preview → review → decide → apply; unresolved decisions are refused
  before any read (`rust/src/lib.rs:1268-1276`).

**Two engine outcomes await business approval** (no legacy HN merge script
exists, so these are new baselines, not preserved behavior —
`fixtures/hn/merge-baseline/manifest.json:10`):

1. The merged HN sales adds **359 staging-only categories with zero new
   assignments** (`fixtures/hn/merge-baseline/manifest.json:12-19`,
   `odd/tasks/ni-hn-functional.md` line T2).
2. The artifact stock policy mirrors `allocation` into `ats` for the **79 HN
   inventory records** (`odd/tasks/ni-hn-functional.md` line T2).

## Sales-deletion flow

Purpose: emit the categories/assignments present in an old SFCC storefront
export but absent from the current sales document.

- Reference command (`fixtures/hn/deletion/manifest.json:7-10`):
  `python legacy/HN/hn_eliminar_sales.py <old_export> <current_sales> <prefix>` →
  `<prefix>-sales-ELIMINAR.xml` (`legacy/HN/hn_eliminar_sales.py:4-8`).
- Captured baseline run: 361 assignments and 359 categories to delete, output
  `HN-cargaX-sales-ELIMINAR.xml` with input hashes recorded in
  `fixtures/hn/deletion/manifest.json`.
- The shared rules - dependency guard, ordering, XSD order, and the DELETE
  import mode - live in [sales-deletion.md](sales-deletion.md) with their
  citations.
- In the app, the Deletion view runs the same engine as a **preview** —
  counts plus the output file name, no file written
  (`rust/src/lib.rs:1092-1151`); parity against the captured baseline is
  asserted canonically (`rust/tests/sales_deletion_tests.rs:107`).

## Optional image cache

HN development runs reference images on the external staging CDN and verify
which files exist (`legacy/HN/CONTEXT.md:43-47`). The cache records verified
per-color image groups:

- **App:** pick a cache file in the Generate view (`rust/ui/generate.slint:133-136`).
  No cache → offline default and one `IMAGE_VERIFICATION_UNAVAILABLE` warning;
  a supplied cache adds the verified groups and clears it; an unreadable file
  falls back to `None` with an `image-cache=unreadable-fallback-none` note
  (`rust/src/lib.rs:686-703`,
  `docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:136`).
  `fixtures/hn/HN-imagenes-cache.json` is the promoted baseline cache.
- **Legacy Python:** cache file `HN-imagenes-cache.json`; delete it to force
  re-verification (`legacy/HN/CONTEXT.md:43-45`).
- For staging/production the guide sets `IMAGE_EXTERNAL_BASE_URL = None`,
  emitting `<internal-location base-path="/"/>`
  (`legacy/HN/CONTEXT.md:47`).

## Known data caveats

Pending sheet items for the 2026-12-04 shipment — warnings that do not break
the import (`salida_hn/carga-2026-12-04/LEEME.txt:24-31`):

- **7 postpaid phones without plans** (`PLAN_CODE` missing from the
  `PLANES POSTPAGO` tab): `I01.4441.357`, `I01.4441.358`, `I01.7033.205`,
  `I01.7033.263`, `I01.7070.153`, `I01.9622.271`, `I01.9622.327`.
- **10 postpaid without offerable rows** (the PDP shows the prima price and an
  empty plan selector): the 7 above plus `I01.2965.586`, `I01.2965.604`,
  `I01.2965.693`.
- **2 SKUs without price in the Sheet** (no price, no stock):
  `I02.7033.373`, `I02.9625.104`.
- **1 color without a 1000×1000 image:** `I01.9625.094` (Negro).

Other standing caveats:

- **PhonePricingMatrix is provisional** — sheet-generated objects are marked
  provisional; Vlocity remains the official source and `FINAL_PLAN_PRICE` is
  an assumption to validate with integration (`legacy/HN/CONTEXT.md:56-63`,
  `docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:15`).
- **Catalog-ownership products** (`I.7033.221`, `I02.7033.221`,
  `I.7033.344`, `I02.7033.345`, `I.0748.025`, `I22.0748.025`,
  `I02.2965.606`, …) are not updated by master import
  (`legacy/HN/CONTEXT.md:65-69`, `salida_hn/carga-2026-12-04/LEEME.txt:17-19`).
- **Inventory allocation** is a fixed 1000 per priced SKU in HN (the sheet
  column is ignored) — `legacy/HN/hn_core_pricebook_inventory.py:93-95`, pinned as
  `inventory_allocation = Some("1000")` in
  `docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:56`.
- **PRLN shared option** is 10.00 HNL (`docs/audit/2026-12-01-baseline-verification.md:52`).

## Checklist

- [ ] Image cache picked (or offline warning accepted)
- [ ] Six files imported in the LEEME order, then the search index rebuilt
- [ ] Expected counts from the LEEME checked against BM's result messages
- [ ] MERGE-mode leftover assignments handled through the deletion flow
- [ ] Merge baselines approved by the business owner before use
- [ ] PhonePricingMatrix treated as provisional until Vlocity is reconciled

## Related documents

- [NI operations](ni.md)
- [Business rules and parity](../audit/2026-12-01-business-rules-and-parity.md)
- [Stage 5 verification](../audit/2026-12-03-stage5-hn-clean-bundle-verification.md)
- [Stage dashboard](../audit/2026-12-03-stage-dashboard.md)
- [Migration roadmap](../roadmap/2026-12-01-rust-migration-plan.md)
