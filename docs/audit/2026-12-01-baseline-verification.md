# HN and NI baseline generation verification — 2026-12-01

## Result

Current HN and NI artifacts were generated successfully from their existing Google Sheets using the current Python implementation. No Business Manager import was performed and no application code was created or changed.

| Country | Verification output |
|---|---|
| HN | `salida_hn/verification-20261201-191345/` |
| NI | `salida_ni/verification-20261201-191345/` |

## NI verification

Generated through `legacy/NI/ni_generar.py` with the same staging pair used by the previous build:

- `legacy/backup-ni/backup_25-11-26_master_NI.xml`
- `legacy/backup-ni/backup_25-11-26_storefront_NI.xml`

All four new XML files are **byte-identical** to their corresponding files in `salida_ni/2026-12-01/`:

- `NI-cargaX-master.xml`
- `NI-cargaX-sales.xml`
- `NI-2026-12-01-master.xml`
- `NI-2026-12-01-sales.xml`

Verified values:

- Raw and merged master: **174 products**.
- `prepagoOptions/PRLN`: **60.00 NIO** in both raw and merged master.
- Raw sales: **24 categories / 331 assignments**.
- Merged sales: **31 categories / 461 assignments**.
- Existing NI suite: **27/27 tests passed**.

Current warnings preserved:

- Three out-of-tree category paths.
- Three products without category: `I02.9622.368`, `I02.9622.654`, `I14.7413.045`.

## HN verification

Generated from the current HN Sheet:

| Artifact | Result | Comparison with previous artifact |
|---|---:|---|
| Master | 155 products | Byte-identical |
| Sales | 29 categories / 228 assignments | Different only in 3 removed categories |
| List pricebook | 79 positive prices | Byte-identical |
| Sale pricebook | 79 positive prices | Byte-identical |
| Inventory | 79 records | Byte-identical; product IDs match sale pricebook |
| PhonePricingMatrix | 6 custom objects for 2 postpaid products | Byte-identical |

`prepagoOptions/PRLN` is **10.00 HNL**.

The previous sales artifact contained 32 categories. The current Sheet removed:

- `claro-hogar-doble`
- `claro-hogar-triple`
- `internet-fijo-inalambrico`

All **228 category assignments are identical**. After removing only those three categories from the previous sales tree, both sales XML trees are semantically identical; no other difference was found.

Current warnings preserved:

- 25 duplicate equipment rows discarded, keeping the first row.
- `I02.7033.373` and `I02.9625.104` have no usable price and therefore no price/stock records.
- HN image verification used the current external staging URL and cache behavior.

PhonePricingMatrix remains provisional and does not replace Vlocity as the official source.

## Limitations

- The generators still read Google Sheets through the existing service account. A canonical local XLSX snapshot was not captured in this run, so the verification is an output baseline, not yet a fully reproducible local fixture.
- No GT generation was run.
- No XSD validation, Business Manager import, reindexing, or storefront validation was performed.
- No dependency installation was required for this verification.

## Next baseline step

Export/pin the corresponding HN and NI workbooks as local XLSX and record run manifests so these outputs can be reproduced later without Google credentials. The user remains the approval authority for these baselines and any intentional differences.
