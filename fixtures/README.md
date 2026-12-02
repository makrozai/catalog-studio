# Controlled fixtures

These fixtures freeze the source and output behavior used before the Rust migration. The user is the acceptance authority for every baseline and intentional difference.

## Layout

| Path | Purpose |
|---|---|
| `ni/source/` | NI canonical formatted-value XLSX, original Drive export, formatted JSON, manifest, and original comparison |
| `ni/current-bm/` | Five user-provided NI master/sales/pricebook/inventory XMLs |
| `ni/current-generated/` | Verified NI clean and merged XML baselines |
| `hn/source/` | HN canonical formatted-value XLSX, original Drive export, formatted JSON, manifest, and original comparison |
| `hn/current-generated/` | Verified HN clean catalog, pricebooks, inventory, and PhonePricingMatrix baselines |
| `gt/STATUS.md` | Explicit missing-input status; no GT fixture has been fabricated |

## Source semantics

- `source.xlsx` is the canonical execution fixture generated from `formatted-values.json`, matching the current `gspread.get_all_values()` behavior.
- `source-original.xlsx` is the actual Google Drive XLSX export. It preserves raw typed/formula values and is retained for future raw-input compatibility tests.
- `original-vs-formatted.json` records representation and value differences between those two inputs. Those differences are not silently normalized.

## Verification

From the repository root:

```bash
.venv/Scripts/python.exe tools/capture_sheet_fixture.py verify fixtures/ni/source/manifest.json
.venv/Scripts/python.exe tools/capture_sheet_fixture.py compare fixtures/ni/source/manifest.json
.venv/Scripts/python.exe tools/capture_sheet_fixture.py verify fixtures/ni/current-bm/manifest.json
.venv/Scripts/python.exe tools/capture_sheet_fixture.py verify fixtures/ni/current-generated/manifest.json

.venv/Scripts/python.exe tools/capture_sheet_fixture.py verify fixtures/hn/source/manifest.json
.venv/Scripts/python.exe tools/capture_sheet_fixture.py compare fixtures/hn/source/manifest.json
.venv/Scripts/python.exe tools/capture_sheet_fixture.py verify fixtures/hn/current-generated/manifest.json
```

Any hash mismatch, canonical cell mismatch, missing file, or unexpected manifest schema must stop acceptance.

## Credentials

The capture tool is development-only. It may read `~/.config/gspread/service_account.json` when capturing a new source fixture, but credentials and credential contents must never be copied into `fixtures/` or any manifest.

## GT blocked input

No GT CSV/XLSX source has been supplied. See `gt/STATUS.md`. Do not create a GT fixture from guessed paths, Colab globals, or unrelated CSVs.

## Acceptance

Before Rust Stage 2 begins, the user must approve:

1. NI/HN manifests and canonical source fixtures.
2. The NI/HN output baseline directories.
3. The documented original-vs-formatted differences.
4. The explicit GT blocked status or a subsequently supplied GT source and mapping.
