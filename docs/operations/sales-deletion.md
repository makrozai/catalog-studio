# Sales deletion (shared rules)

The sales-deletion flow produces `{output_prefix}-sales-ELIMINAR.xml`: the
categories and assignments present in an **old storefront export** but absent
from the **current sales** document. It is imported in Business Manager with
mode **DELETE** (`Catalogs > Import`). One engine serves both countries
(`rust/crates/application/src/engine/deletion.rs`), ported from the HN
reference (`legacy/HN/hn_eliminar_sales.py:18-66`, rules at
`docs/audit/2026-12-01-business-rules-and-parity.md:127-134`).

## Rules

- **Set difference:** deletions = (categories and assignments in the old
  export) − (current sales). Nothing present in the current sales is ever
  emitted (`legacy/HN/hn_eliminar_sales.py:47,52`).
- **Dependency guard:** if a *current* category hangs from a category
  selected for deletion, the run refuses with an error and produces no
  document at all (`legacy/HN/hn_eliminar_sales.py:48-50`;
  `rust/crates/application/src/engine/deletion.rs:166-189`).
- **Ordering:** categories children-before-parents (descending depth in the
  old export's parent graph, then id ascending), and `<category>` elements
  before `<category-assignment>` per the XSD
  (`legacy/HN/hn_eliminar_sales.py:54-59`;
  `rust/crates/application/src/engine/deletion.rs:191-227`).
- **Output:** `{output_prefix}-sales-ELIMINAR.xml`
  (`legacy/HN/hn_eliminar_sales.py:57`); the catalog id comes from the old
  export document.

## Inputs per country

| Country | Old export | Current sales | Provenance |
| --- | --- | --- | --- |
| HN | `STAGINGSTORE/backup_storefront_HN.xml` (SFCC export, 2026-11-13) | `fixtures/hn/current-generated/HN-cargaX-sales.xml` | Reference run captured: 361 assignments / 359 categories, input hashes in `fixtures/hn/deletion/manifest.json` — **reference-proven** |
| NI | `fixtures/ni/merge-baseline/backup_25-11-26_storefront_NI.xml` | `fixtures/ni/current-generated/NI-cargaX-sales.xml` | No legacy NI deletion script exists; expectations are computed independently inside `rust/tests/sales_deletion_tests.rs` — **engine-proven** |

## In the app

The Deletion view runs the engine as a **preview**: pick the two files and
the country, and it shows the category/assignment counts plus the output file
name; a guard refusal surfaces through the error code and no document is
written (`rust/src/lib.rs:1092-1151`, `rust/ui/deletion.slint`).

## Reference command

```text
python legacy/HN/hn_eliminar_sales.py <export_storefront.xml> <sales_vigente.xml> <prefix>
```
