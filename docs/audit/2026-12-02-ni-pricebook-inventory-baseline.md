# NI pricebook and inventory baseline — 2026-12-02

## Result

The five user-provided root XML files are useful as **current Business Manager format/state references** for NI. They establish the expected IDs, namespace, parent relationship, record shape, and current coverage. They are not sufficient as clean-generation fixtures by themselves because they contain baseline-only products and inconsistent pricing/stock states.

| File | Artifact | Identifier | Summary |
|---|---|---|---|
| `ni-master-1-12-2026.xml` | Master catalog | `NI_master_catalog` | 176 products, 5 shared product options |
| `ni-catalog-1-12-2026.xml` | Sales catalog | `NI_catalog_storefront` | 27 categories, 344 assignments |
| `ni-list-price-1-12-2026.xml` | List pricebook | `NIO_list_price` | 286 unique price tables |
| `ni-sale-price-1-12-2026.xml` | Sale pricebook | `NIO_sale_price`, parent `NIO_list_price` | 103 unique price tables |
| `ni-inventory-1-12-2026.xml` | Inventory | `NI_ecomm_inventory` | 222 records |

All five XML files are currently local/ignored input artifacts. Review confidentiality, snapshot date, and version-control visibility before promoting any of them to a committed fixture.

## Snapshot relationship

The provided master contains every product in the current generated raw master plus two additional products:

- `I.0004.091A`
- `I.9622.549`

Those additional products match known staging-only products from the NI merge. The provided master is therefore a different snapshot from the current Sheet-generated raw master and must not be treated as its byte baseline.

## Pricebook coverage

Compared with the provided master:

| Artifact | Products covered by provided master |
|---|---:|
| List pricebook | 64 / 176 |
| Sale pricebook | 64 / 176 |
| Inventory | 11 / 176 |

Additional records not in the provided master:

- List: 222 product IDs.
- Sale: 39 product IDs.
- Inventory: 211 product IDs.

These are baseline-only/legacy records that the approved clean-generation rule must not create. The approved merge rule must preserve them unless a later user decision explicitly changes that policy.

## Pricing observations

For the 103 product IDs present in both provided pricebooks:

- 45 have list price equal to sale price.
- 56 have list price greater than sale price.
- 2 have list price lower than sale price:

| Product | List | Sale |
|---|---:|---:|
| `I02.9622.603` | 12,923.99 | 56,423.99 |
| `I02.9622.635` | 0.99 | 17,603.99 |

These two cases require explicit handling: either they are data defects or approved business exceptions. Do not silently apply the HN price rule to NI.

## Inventory observations

`NI_ecomm_inventory` uses `NI_ecomm_inventory`, `default-instock=true`, `perpetual=false` for 220 records and `perpetual=true` for 2. Allocation values are not uniform:

- `1000`: 195 records.
- `100`: 13 records.
- `0`: 6 records.
- `10000`: 4 records.
- `9999`: 1 record.
- `2000`: 1 record.
- No explicit allocation text: 2 records.

Observed allocation distribution: `{1000: 195, 100: 13, 0: 6, 10000: 4, 9999: 1, 2000: 1, missing: 2}`.

The Sheet's `ATTR_LIMITE_INVENTARIO` column is currently empty in the NI source inspected on 2026-12-02. A stock-source policy is required before inventory generation can claim parity.

## Approved behavior

- Clean NI pricebooks/inventory include only Sheet-covered products.
- Merge updates Sheet-covered price values in the baseline.
- Merge adds Sheet products missing from the baseline.
- Baseline-only products are preserved in merge.
- Master and sales remain unchanged and retain their exact two-file catalog contract.

## Resolved stock policy

Approved on 2026-12-02:

- Clean generation does not fabricate stock when `ATTR_LIMITE_INVENTARIO` is absent. The product does not receive an invented inventory allocation.
- Merge preserves the baseline allocation when the Sheet stock value is absent.
- Merge updates the baseline allocation only when the Sheet provides a stock value.

This policy is mandatory for NI inventory parity and must be represented in validation findings and the run manifest.
