# Business rules and parity inventory — 2026-12-01

## Purpose

This document is the behavioral baseline for the staged all-Rust migration. It separates current behavior that must be preserved from new user-approved behavior that needs an explicit contract. It is not a new implementation specification by itself.

## Canonical workbook contract

HN and NI use the same four tab names. Their positions differ, so **tab name is the stable identifier**.

| Tab | NI position | HN position | Meaning |
|---|---:|---:|---|
| `BASE EQUIPOS_ACC_EQUIPOS HOGAR` | 0 | 3 | Equipment, accessories, prepaid/postpaid products |
| `PLANES POSTPAGO` | 1 | 4 | Plans and fixed plans |
| `price_master_claroni` | 2 | 5 | Phone/plan price relationship; name is inherited in HN |
| `CATEGORY_SALES` | 3 | 6 | Sales category tree |

Evidence: `legacy/NI/ni_core_cabecera_master_sales.py:63-66` and `legacy/HN/hn_core_cabecera_master_sales.py:70-75`.

Approved target behavior:

- NI, GT, and HN use one local XLSX with this canonical four-tab model.
- GT's current CSV inputs need an explicit mapping into that workbook.
- The app offers a downloadable template per country with synthetic valid data.
- Each template passes the inspection stage and documents country-specific columns/rules instead of pretending all policies are identical.

### Current value semantics

NI/HN call `gspread.get_all_values()`, convert rows to CSV text, and load them with `dtype=str`. gspread's default is formatted values as displayed in the UI. This intentionally avoids inferred numeric types such as `24.0` (`legacy/NI/ni_core_cabecera_master_sales.py:100-120`; `legacy/HN/hn_core_cabecera_master_sales.py:109-129`).

**Migration risk:** XLSX libraries can expose raw typed values, formulas, and cached results rather than Google-formatted strings. Field-level normalization and equivalence fixtures are mandatory. Blanket numeric normalization is not acceptable: `24` and `24.0` can be meaningful output differences.

### Shared current rules

- Duplicate `ITEM_CODE` values in equipment/plans keep the first row and emit a warning.
- Parent products carry images; variants do not.
- Custom attributes are generated through prefix-driven mapping and dedicated list/boolean transformations.
- Country behavior is currently configured through global constants, shared options, category rules, and prefix lists.
- Current warnings do not necessarily mean generation failure.

## Country policy inventory

### NI

| Concern | Current behavior |
|---|---|
| Catalogs | `NI_master_catalog`, `NI_catalog_storefront` |
| Currency / payment term | NIO / 18 |
| Clean outputs | `NI-cargaX-master.xml`, `NI-cargaX-sales.xml` |
| Merged outputs | dated master/sales after independent staging merge |
| Images | Internal catalog location `/`; no URL verification by default |
| Plan option price | Temporary fixed `666.00` for plan options |
| Prepaid shared option PRLN | `60.00 NIO` |
| Other shared options | Postpaid/plan/contract options are zero-priced; contract option is 18 months |
| Category derivation | Empty `CATEGORY_CODE` is derived from `CATEGORIA TELV2`, `SUBCATEGORIA TELV2`, `CATEGORIA TERCER NIVEL` |

Sources: `legacy/NI/ni_core_cabecera_master_sales.py:4-33,132-155`; `legacy/NI/ni_core_master_sales.py:804-823,1058-1088`.

#### NI category assignment

- Split category paths by newline and `/`.
- Require the complete derived path to exist in the category hierarchy.
- Record out-of-tree paths and do not assign them.
- Warn about products left without category.
- Use staging fallback only during the separate merge flow.

Source: `legacy/NI/ni_core_category_sales.py:350-376,379-431`.

#### NI staging merge rules

1. Products only in staging are not added or deleted; products only in the generated input remain.
2. For common products, staging replaces non-empty images, page attributes, and classification category.
3. Staging custom attributes with values are copied only when the generated product does not contain that attribute. If the generated attribute exists, even empty, the Sheet/generated value wins.
4. `online-flag` comes from the generated source.
5. For common sales categories, staging supplies display names, page attributes, and custom attributes; description comes from the generated source.
6. Staging-only categories are copied completely, with valid assignments for products present in the generated master.
7. Generated products without assignments can inherit staging assignments when those categories exist in the merged tree.
8. Brand categories are assigned by normalized product brand; a non-root brand parent must already be assigned to that product.
9. Category assignments are moved after categories/products to respect schema ordering.
10. The merge can emit a structured report of copied attributes, differences, fallbacks, and brand assignments.

Sources: `legacy/NI/ni_staging_merge.py:111-178,214-340`.

**Approved future extension:** NI, GT, and HN all expose clean and merge flows. Merge review supports global/entity/attribute approval and rejection. Approving everything must reproduce the current merge result. Manual decisions require a traceable decision report and are a deliberate output variant.

**Approved NI extension:** generate NI price books and inventory from Sheet-covered products only. Merge with the current baseline updates Sheet-covered values, adds new Sheet products, and preserves baseline products not covered by the Sheet. Master/sales behavior is unchanged. Stock policy: clean generation does not invent stock when `ATTR_LIMITE_INVENTARIO` is empty; merge preserves baseline allocation until the Sheet provides a stock value and updates it when present.

### HN

| Concern | Current behavior |
|---|---|
| Catalogs | `HN_master_catalog`, `HN_catalog_storefront` |
| Currency / payment term | HNL / 18 |
| Outputs | Master, sales, two pricebooks, inventory; optional PhonePricingMatrix; separate deletion XML |
| Pricebooks | `HNL_list_price`, `HNL_sale_price` |
| Inventory | `HN_ecomm_inventory`, 1,000 units per priced SKU |
| Plan option price | `OFFER_PRICE` from the price matrix |
| Prepaid shared option PRLN | `10.00 HNL` |
| Development images | External staging URL plus URL existence verification/cache |
| Staging/prod images | Guide instructs `IMAGE_EXTERNAL_BASE_URL = None`, producing internal location |

Sources: `legacy/HN/hn_core_cabecera_master_sales.py:2-41`; `legacy/HN/hn_core_phone_pricing.py:1-26`; HN DOCX guide sections 3-7.

#### HN pricebook and inventory rules

- Only SKU/`ITEM_CODE` records receive prices; parent products do not.
- PREPAGO/accessories/fixed plan: if `LIST_PRICE > OFFER_PRICE > 0`, list=LIST and sale=OFFER; otherwise both use OFFER, or LIST when OFFER is zero.
- POSPAGO: list=sale=`OFFER_PRICE` of the equipment.
- PLAN: list=sale=`LIST_PRICE` for the monthly charge.
- Only positive usable prices produce pricebook records.
- Only priced SKUs receive inventory records.
- Invalid numeric strings currently become zero and can therefore disappear from prices/stock with a warning.

Source: `legacy/HN/hn_core_pricebook_inventory.py:19-57,60-106`.

#### HN PhonePricingMatrix

- Generated only for postpaid SKUs with matrix rows for the active payment term and known plans.
- Duplicate SKU/plan rows keep the first.
- ID: `<SKU>-<tmcode>-<TERM>-PCELN`.
- Fields map SKU, plan, term, flow, list/offer/prima prices, financing, total equipment, and final plan price.
- Rows without offer price are omitted with a warning.
- Sheet-generated objects are provisional. Vlocity is the preferred official source; `FINAL_PLAN_PRICE` is explicitly marked as an assumption in code.

Source: `legacy/HN/hn_core_phone_pricing.py:28-50,53-93` and HN DOCX guide section 10.

#### HN sales deletion

- Compare a staging storefront export against the current sales XML.
- Emit assignments/categories present only in the old export.
- Refuse deletion if current categories depend on categories selected for deletion.
- Delete children before parents and place categories before assignments for schema ordering.

Source: `legacy/HN/hn_eliminar_sales.py:18-66`.

### GT

| Concern | Current behavior |
|---|---|
| Catalogs | `GT-claro-master`, `GT-claro-sales` |
| Input | Colab Drive plus date/path-hardcoded CSV files |
| Outputs | `GT-carganueva23-master.xml`, `GT-carganueva19-sales.xml` |
| Prepaid shared option PRLN | 10.00 |
| Contract options | 24 and 18 months, zero-priced |
| Category model | Hardcoded hierarchy plus root fallback for unknown categories |

Sources: `core_cabecera_master_sales.py:2-26`; `core_master_sales.py:572-607`; `core_category_sales.py:180-202,229-250`.

GT has no local source fixture or baseline XML in the current working assets. Its sales generator also references an undefined `FOLDER` (`core_category_sales.py:4`). A legacy runtime value must be recovered/documented before claiming parity; do not silently invent a new path or behavior.

Approved target: GT uses the common generation/validation/merge engine with a coherent GT country adapter (catalog IDs, GTQ, shared options, category rules, canonical workbook, and outputs). The legacy `FOLDER` defect is evidence of current debt, not behavior to copy.

## Validation semantics to preserve and structure

The new application inserts an inspection stage but **does not silently tighten generation rules**. After the user selects “generate anyway,” output must follow current behavior unless an approved merge decision changes it.

| Current situation | Current behavior | Required UI representation |
|---|---|---|
| Missing tab | Positional fallback with warning; possible wrong-tab risk | Explicit workbook finding with expected/actual tabs and fallback decision |
| Duplicate `ITEM_CODE` | First row retained | Sheet, row, item code, retained/discarded rows |
| Out-of-tree category | Not assigned; warning | Product, full path, missing segment/parent, staging fallback eligibility |
| Product without category | Product remains without assignment | Product and storefront consequence |
| Missing/invalid price | Option/SKU omitted or left without price/stock | Product/plan/field, raw value, output consequence |
| Missing images | Available images are referenced; warning | Product/color/view, URL/cache/environment consequence |
| Staging-only attribute | Copied by NI merge when absent | Merge diff with source, old/new value, review action |
| Staging test data | Currently copied if policy allows | Content finding before merge approval; never silently renamed as schema error |

Fatal technical errors (unreadable workbook, XML parse failure, unwritable output) need a separate failure channel from data findings.

## Golden fixture matrix

| Slice | Required source fixture | Required baseline | Comparisons |
|---|---|---|---|
| NI clean | Canonical XLSX + run manifest | Raw master/sales from the same snapshot | Full XML tree, values, options, products, categories, assignments, warnings |
| NI merge approve-all | Clean XML + paired staging snapshot | Current merged master/sales/report | Merge result, all copied fields, assignments, report parity |
| NI merge manual | Same + scripted user decisions | Approved expected variant | Entity/attribute decisions, overrides, pending state, decision report |
| HN clean | Canonical XLSX + run manifest | Master/sales/two pricebooks/inventory | Full XML trees, all 5 shared options, prices and stock |
| HN pricing matrix | Matrix fixture + explicit provisional flag | Expected custom objects | IDs, fields, omission warnings, official-source caveat |
| HN deletion | Old export + current sales | Expected deletion XML | Set differences, dependency guard, ordering |
| GT clean | Canonical XLSX mapped from legacy CSVs + recovered `FOLDER` context | Approved legacy master/sales baseline | Full XML tree and explicit approved input-mapping differences |
| Country template | Synthetic valid rows per schema | Downloadable XLSX + reference outputs | Template opens, passes inspection, generates deterministic reference artifacts |

Fixtures must include the run manifest that produced each baseline. Artifact bytes alone are insufficient when image mode, currency, payment term, or staging selection can change output.

## XML equivalence contract

A comparison passes only when all applicable checks pass:

1. **Parse and namespace:** XML is well-formed and uses the expected Demandware namespace.
2. **Schema:** validate against the matching import XSD when the correct schema/version is available. Absence of an XSD is reported, not treated as a pass.
3. **Canonical tree comparison:** compare elements, attributes, text, repeated nodes, and schema-significant child order. XML attribute order alone is not semantic.
4. **Exact field values:** do not trim meaningful content or normalize `24`/`24.0`, currency, IDs, booleans, or empty elements without an approved rule.
5. **Entity-level comparison:** key products, categories, assignments, price tables, inventory records, options, and custom objects by their stable IDs to produce actionable differences.
6. **Allowed differences:** only explicit metadata such as output filename/date or a user-approved merge decision. Every allowed difference is listed; nothing is ignored silently.
7. **Warnings:** compare structured findings and output consequences, not only product counts.
8. **Reproducibility:** run the same fixture twice and require the same canonical result.

A byte-for-byte check can be added after canonical serialization, but it must not weaken semantic equivalence to accommodate formatting changes.

## Current parity blockers

- No local source workbook/CSV fixtures.
- No GT baseline XML or recovered legacy `FOLDER` context.
- No run manifest for every existing artifact.
- No current Demandware XSD suite in the repository.
- No approve-all staging fixture for legacy/HN/GT yet.
- Image verification can depend on network/cache and environment.
- Historical document counts and current artifacts come from different snapshots.

These blockers must be resolved as dedicated migration stages before claiming that Rust output is equivalent.
