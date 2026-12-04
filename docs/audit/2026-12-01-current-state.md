# Current-state project audit — 2026-12-01

## Executive summary

The current repository produces working catalog artifacts, but its execution model is not a safe base for adding more countries or a desktop UI without first capturing behavior. The main constraints are module-scope side effects, source concatenation instead of imports, almost identical country generators, warning-only validation, missing source fixtures, and documentation drift.

The recommended migration is a staged all-Rust rewrite, not a big-bang replacement. Existing Python outputs must become reference artifacts. NI already proves that clean generation and staging merge can be separated; the convenience runner is the only component that couples them.

**Baseline commit:** `9ebb65f`  
**Feature specification:** `odd/tasks/project-audit-rust-migration.md`  
**Static analysis workbench:** `../../.archify/code-analysis-project-audit-20261201-171602/analysis/repo.analysis.html`

## Scope and evidence

### Covered

- GT/root, HN, and NI generation paths and outputs.
- NI clean generation, staging merge, and one-step orchestration.
- NI/HN duplication and country-specific behavior.
- Validation, error handling, tests, repository hygiene, and documentation.
- Existing XML artifacts that can become parity references.
- Current product decisions for the future native Rust application.

### Verification performed

- Archify analyzed **14 Python files** with **0 parse errors** and reported **6 findings**: 4 warnings and 2 informational findings. The three leading complexity findings are the same function in GT, HN, and NI.
- Existing unit tests: **27/27 passed**. All target NI merge and newest-backup selection; no generator or country parity suite exists.
- Exact diff: both NI/HN master files contain **1,100 lines and differ only in PRLN price** (`10.00` versus `60.00`).
- Read-only XML summaries of current NI/HN artifacts.
- HN DOCX guide extracted directly with ZIP/XML because `pandoc` is unavailable.

### Not verified

- No GT or HN generator was executed.
- No Business Manager import was performed.
- No XSD validation or dependency vulnerability scan was performed.
- No local XLSX/XLSM/XLS/CSV source fixture or GT baseline XML exists in the working assets.
- CodeGraph had no index; filesystem and static-analysis fallback were used.
- Historical document counts were not treated as current output truth.

## Current execution model

### GT/root — legacy Colab and CSV flow

```text
Google Colab Drive mount
  → three date/path-hardcoded CSV inputs
  → module-scope pandas loading
  → master generator → GT-carganueva23-master.xml
  → sales generator  → GT-carganueva19-sales.xml
```

Evidence:

- Catalog IDs and CDN: `core_cabecera_master_sales.py:2-6`.
- Colab mount and hardcoded folders: `core_cabecera_master_sales.py:18-26`.
- Master output: `core_master_sales.py:604-607`.
- Sales output: `core_category_sales.py:320-323`.
- Shared options: `core_master_sales.py:572-597`.

### HN — shared header plus concatenated generators

```text
Google Sheet (four named tabs at positions 3–6)
  → header executes connection + dataframe loading at module scope
  → master concatenation           → HN-cargaX-master.xml
  → sales concatenation            → HN-cargaX-sales.xml
  → pricebook/inventory concat     → two pricebooks + inventory
  → optional PhonePricingMatrix    → custom objects
  → separate deletion CLI          → sales deletion XML
```

Evidence:

- Country configuration: `legacy/HN/hn_core_cabecera_master_sales.py:2-41`.
- Sheet tabs: `legacy/HN/hn_core_cabecera_master_sales.py:64-75`.
- Module-scope connection/loading: `legacy/HN/hn_core_cabecera_master_sales.py:104-106,141-144`.
- Pricebook/inventory outputs: `legacy/HN/hn_core_pricebook_inventory.py:60-106`.
- PhonePricingMatrix: `legacy/HN/hn_core_phone_pricing.py:1-26,83-93`.
- Deletion CLI: `legacy/HN/hn_eliminar_sales.py:43-66`.

### NI — separable clean generation and merge, coupled convenience runner

**Clean flow**

```text
Google Sheet (four named tabs at positions 0–3)
  → header + master  → NI-cargaX-master.xml
  → header + sales   → NI-cargaX-sales.xml
```

**Independent merge flow**

```text
raw master + raw sales + staging master + staging sales
  → legacy/NI/ni_staging_merge.py
  → merged master + merged sales + optional JSON report
```

**Convenience orchestration**

```text
legacy/NI/ni_generar.py
  → selects backups
  → runs both clean generators through source concatenation/stdin
  → unconditionally merges
  → writes dated artifacts, log, report, and LEEME
```

Evidence:

- Sheet tabs: `legacy/NI/ni_core_cabecera_master_sales.py:57,63-66`.
- Raw master output: `legacy/NI/ni_core_master_sales.py:1090-1096`.
- Raw sales output: `legacy/NI/ni_core_category_sales.py:415-427`.
- Independent merge CLI: `legacy/NI/ni_staging_merge.py:330-340,366-374`.
- One-step runner: `legacy/NI/ni_generar.py:40-55,77-117`.

The business flows are already separable. The runner has no raw-only or merge-only mode and documentation currently calls the combined flow “recommended” and raw XML “only evidence” (`legacy/NI/CONTEXT.md:98-118,158-172`). That conflicts with the newly approved requirement to expose clean generation and merge as independent options.

## Source inventory

| File | Lines | Current responsibility |
|---|---:|---|
| `core_cabecera_master_sales.py` | 82 | GT constants, Colab mount, CSV loading |
| `core_master_sales.py` | 607 | GT master products/options/XML |
| `core_category_sales.py` | 323 | GT categories/assignments/XML |
| `legacy/HN/hn_core_cabecera_master_sales.py` | 200 | HN country config, Sheet connection, data preparation |
| `legacy/HN/hn_core_master_sales.py` | 1,100 | HN master products/options/XML and embedded HTML template |
| `legacy/HN/hn_core_category_sales.py` | 421 | HN categories/assignments/XML |
| `legacy/HN/hn_core_pricebook_inventory.py` | 106 | HN pricebooks and inventory |
| `legacy/HN/hn_core_phone_pricing.py` | 93 | Provisional PhonePricingMatrix custom objects |
| `legacy/HN/hn_eliminar_sales.py` | 66 | Standalone HN sales deletion generator |
| `legacy/NI/ni_core_cabecera_master_sales.py` | 214 | NI country config, Sheet connection, category derivation |
| `legacy/NI/ni_core_master_sales.py` | 1,100 | NI master products/options/XML and embedded HTML template |
| `legacy/NI/ni_core_category_sales.py` | 432 | NI categories/assignments/full-path validation |
| `legacy/NI/ni_staging_merge.py` | 374 | Import-safe XML merge functions and standalone CLI |
| `legacy/NI/ni_generar.py` | 121 | One-step raw generation + merge + reports |
| `legacy/NI/tests/test_ni_staging_merge.py` | 445 | 27 NI merge/backup-selection tests |

## Findings

### High — GT sales has a static undefined-input defect

`core_category_sales.py:4` reads `FOLDER + "[today_vf]category_sales.csv"`, but `FOLDER` is not defined in that module or the GT header. The header defines only `FOLDER_CARGA_23_03` and `FOLDER_NUEVA_CARGA` (`core_cabecera_master_sales.py:21-26`).

A normal header+sales concatenation therefore lacks `FOLDER`, unless an undocumented notebook global supplies it. This is a source-confirmed defect candidate, not a runtime-reproduced failure because GT was not executed.

### High — behavior is not protected by source fixtures or golden tests

Only 27 tests exist, all for NI merge/backup selection. There are no deterministic GT/HN generators, NI raw-generator, runner-failure, image-network, price, or Sheet-to-XML golden tests. No XSD files or CI configuration were found.

No local workbook/CSV fixture exists for any country, and no GT baseline XML was found. A rewrite cannot claim behavior preservation until controlled snapshots are captured.

Current reference artifacts include:

| Artifact | Observed summary |
|---|---|
| NI raw/final master | 174 products, 5 shared product options |
| NI raw sales | 24 categories, 331 assignments |
| NI merged sales | 31 categories, 461 assignments |
| HN master | 155 products, 5 shared product options |
| HN sales | 32 categories, 228 assignments |
| HN list/sale pricebooks | 79 price tables each |
| HN inventory | 79 records |
| HN PhonePricingMatrix | 6 custom objects |

These are output references, not complete reproducible fixtures: the source workbook and environment settings that produced them still need to be pinned.

### High — validation can produce successful-looking incomplete runs

- The latest NI build reports three products without categories while both generators exit 0 and the runner continues (`salida_ni/2026-12-01/generador.log:1-10`; `legacy/NI/ni_generar.py:97-117`).
- HN invalid numeric text becomes `0.0`; missing/invalid prices are excluded from pricebooks and inventory with a warning (`legacy/HN/hn_core_pricebook_inventory.py:19-29,49-57,105-106`).
- Missing `OFFER_PRICE` in NI plan options can omit an option after printing a warning (`legacy/NI/ni_core_master_sales.py:804-811`).
- Duplicate `ITEM_CODE` values keep the first row and warn (`legacy/NI/ni_core_cabecera_master_sales.py:123-129`; equivalent HN logic).
- A renamed tab falls back to position. If tabs were also reordered, the wrong tab can be read without a fatal error (`legacy/NI/CONTEXT.md:206-210`).

The approved UI behavior preserves generation semantics: inspect first, show all findings, and let the user cancel or generate anyway. This requires a structured validation report independent of exit code.

### High — execution is coupled through side effects and shared globals

NI/HN headers connect to Google and load all tabs at module scope. Generators build and write XML at module scope. They do not form normal importable packages; the runner literally concatenates source files and executes them through stdin (`legacy/NI/ni_generar.py:40-48`).

Consequences:

- Importing a module can trigger network or file writes.
- Functions depend on ambient globals rather than explicit inputs.
- A notebook kernel can silently reuse stale data (`legacy/NI/CONTEXT.md:176-178`).
- Progress is captured until subprocess completion rather than streamed (`legacy/NI/ni_generar.py:47-52`).
- Deterministic validation and isolated unit tests are difficult.

### High — staging inputs and outputs lack snapshot/atomicity guarantees

- Master and sales backups are selected independently by filesystem mtime, so they can come from different staging snapshots (`legacy/NI/ni_generar.py:32-37,87-89`).
- Output is written directly into a date directory, which can contain stale or partial artifacts after failed reruns (`legacy/NI/ni_generar.py:78-80,93-112`).
- Merge parsing and output writes have no structured exception/report boundary (`legacy/NI/ni_staging_merge.py:330-340`; `legacy/NI/ni_generar.py:107-112`).
- The new all-country merge-review requirement needs an explicit decision model; current NI merge applies policy automatically.

### Medium — duplication is extreme and measurable

- NI/HN master files are identical except for PRLN price.
- Category files differ mainly in NI full-path validation and warnings.
- `add_custom_attributes` has **cyclomatic complexity 49** in all three countries (`legacy/HN/hn_core_master_sales.py:633`; `legacy/NI/ni_core_master_sales.py:633`; `core_master_sales.py:227`).
- Each NI/HN master embeds a large HTML/CSS datasheet template around lines 351-628 instead of loading a maintainable asset.
- Country-specific behavior is mixed with generic transformation logic through prefix lists and ambient globals.

The correct response is not “make everything generic.” It is to separate shared XML/domain transformations from declarative country configuration and explicit local policies.

### Medium — documentation contradicts source and current specs

| Topic | Documentation | Source evidence |
|---|---|---|
| NI flow | Combined runner is “recommended”; raw XML is only evidence | New approved spec requires clean and merge as independent options; `legacy/NI/ni_generar.py:77-117` |
| HN images | `legacy/HN/CONTEXT.md:29` says internal like NI | Current development header points to staging external URL: `legacy/HN/hn_core_cabecera_master_sales.py:10-21` |
| HN PhonePricingMatrix | `legacy/HN/CONTEXT.md:52-59` says this repo does not generate it | Generator exists: `legacy/HN/hn_core_phone_pricing.py:1-26,83-93` |
| HN Sheet reference | `legacy/HN/CONTEXT.md:26` shows an obsolete/placeholder-like ID | Actual ID: `legacy/HN/hn_core_cabecera_master_sales.py:65` |
| NI prices | Existing ODD spec mentions only the 666 plan test price | PRLN is now 60 NIO; plan test price remains 666: `legacy/NI/ni_core_master_sales.py:804-823,1058-1063`; `legacy/NI/ni_core_cabecera_master_sales.py:28-30` |
| Historical HN counts | DOCX guide describes 201 products, 325 assignments, 110 prices/records | Current artifacts contain 155 products, 228 assignments, and 79 prices/records; these are different snapshots, not proof of a code regression |

The DOCX guide is more precise than `legacy/HN/CONTEXT.md` about development versus staging image configuration and optional PhonePricingMatrix generation. Documentation should distinguish environment-specific instructions from immutable business rules.

### Medium — ignore rules mix credential protection with project assets

`.gitignore:9-13` ignores every JSON and XML file. This protects service-account JSON but also excludes:

- merge reports and image caches;
- staging backups and golden XML fixtures;
- future JSON configuration and frontend/package manifests;
- structured validation reports.

Only `salida_hn/` is wholly ignored. `salida_ni` logs/readmes remain visible (`legacy/NI/CONTEXT.md:125`). Ignore rules should target credentials and generated directories explicitly, with narrow fixture exceptions.

### Medium — repository hygiene and delivery controls are incomplete

- `backup/`, `legacy/backup-ni/`, `STAGINGSTORE/`, `salida_hn/`, and `salida_ni/` contain working artifacts with inconsistent visibility.
- No root README, CI configuration, formatter/linter configuration, pre-commit hooks, or XSD suite was found.
- `requirements.txt` pins flat package versions but has no hashes; no vulnerability scan was run.
- A path-only secret-marker scan found `legacy/NI/CONTEXT.md` because it documents `private_key`/`client_email`; the displayed private key is a placeholder. This was not a full binary/secret-history audit.
- The earlier staging merge copied `Prueba1…Prueba14` and `generic_attr_service_price_10=10.00` from staging. This is different from PRLN and demonstrates why validation must surface source content, not only schema errors.

## What is worth preserving

- Import-safe XML-root merge functions and the independent NI merge CLI (`legacy/NI/ni_staging_merge.py:111-153,214-374`).
- HN deletion's guarded standalone CLI (`legacy/HN/hn_eliminar_sales.py:18-66`).
- The four shared tab names across HN/NI; names, not positions, should define the canonical workbook contract.
- Current XML output structure and country-specific catalog/currency/option rules.
- Existing NI merge tests as a small but useful behavioral base.
- The HN DOCX operational guide after updating its environment/snapshot qualifiers.

## Required migration evidence before rewriting

1. A local canonical XLSX snapshot per country, including GT's CSV-to-workbook mapping.
2. Run manifests: catalog IDs, currency, payment terms, image mode, option constants, and staging snapshot IDs.
3. Raw and merged baseline XML plus pricebook/inventory/custom-object outputs where applicable.
4. A deterministic comparison contract: XML parse/schema checks, canonical serialization, and explicit handling of allowed differences.
5. Validation reports that distinguish fatal file/schema failures, product/category findings, warnings, and generate-anyway decisions.
6. Paired staging master/sales files from one snapshot and explicit staging selection in the UI.

## Audit conclusion

The project has valuable and portable business rules, but they are embedded in scripts rather than expressed as a testable domain model. The safest modernization path is to document and freeze those rules, build a Rust domain/application core around explicit inputs and outputs, and migrate one vertical slice at a time. NI clean generation and NI merge should be the first separate parity slices; HN's additional artifact types and GT's legacy input/defects require their own controlled follow-up stages.
