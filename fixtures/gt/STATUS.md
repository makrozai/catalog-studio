# GT fixture status: discarded

**Decision (2026-12-03): the user discarded GT — "gt no lo hagas asi que
descartalo". No GT work will be attempted: no source files requested, no
mapping, no fixtures, no CI jobs.** The missing-input record below is
retained for history only.

No reproducible GT source fixture exists.

## Missing input

The user must provide the actual legacy GT source files used by the Colab/CSV workflow, or an explicitly approved canonical XLSX. The repository contains no local GT CSV/XLSX source and no baseline GT XML.

## Known source defect

`core_category_sales.py:4` references `FOLDER`, which is not defined in the tracked GT header flow. The legacy notebook context that supplied it has not been recovered.

## Required approval

Before creating `gt/source/`:

1. Inventory and hash the supplied source files.
2. Map every legacy input to the canonical four-tab workbook contract.
3. Present row/column differences and the `FOLDER` resolution to the user.
4. Capture, verify, compare, and obtain user acceptance.

Do not fabricate GT rows, categories, paths, or XML baselines.
