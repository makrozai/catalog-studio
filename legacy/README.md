# Legacy flows (isolated 2026-12-03)

This folder isolates everything that belongs to the **legacy Python/Colab
flow**, per the user decision of 2026-12-03: *"el legacy no lo toques …
áisalo todo en una carpeta"* — the legacy content is kept byte-identical
and untouched, only relocated here.

| Path | What it is |
| --- | --- |
| `README-project.md` | The repository's original README from the pre-migration Python era (GT/HN/NI scripts, "the Rust app is not implemented yet") — kept verbatim as the historical record. Its `docs/…` links pointed at the repository root where this file used to live; its `NI/…` and `HN/…` links resolve correctly from here. |
| `NI/` | The legacy NI Python flow (`ni_core_*.py`, `ni_generar.py`, `ni_staging_merge.py`, `CONTEXT.md`, guides) that the Rust engine mirrors; its scripts are the parity references cited throughout `docs/` and the Rust doc comments. |
| `HN/` | The legacy HN Python flow (`hn_core_*.py`, `hn_eliminar_sales.py`, the staging guide, BM screenshots); the parity references for the HN clean bundle, deletion, and PhonePricingMatrix. |
| `backup-ni/` | The original local NI Business Manager exports (`backup_25-11-26_*`) that `fixtures/ni/merge-baseline/` holds tracked copies of (untracked locally; moved here for tidiness). |

## What was NOT moved

- `STAGINGSTORE/` — active inputs: the Rust deletion and merge tests read
  `STAGINGSTORE/backup_storefront_HN.xml` and `back_master_HN.xml` directly.
- `salida_hn/` — untracked local run outputs; the provenance records in
  `fixtures/hn/*/manifest.json` point at it and stay valid.
- `spikes/` — the Stage 1 UI spike, already isolated in its own folder.

## Rules

- **No legacy file is modified.** Retirement of the legacy flow remains a
  separate, still-undecided user decision (roadmap lines 190/198).
- Every citation in `docs/`, `odd/`, and the Rust doc comments was updated
  from `NI/…` / `HN/…` to `legacy/NI/…` / `legacy/HN/…` in the same commit
  that performed the move (historical SDD ledgers under `.superpowers/`
  keep their original wording as period records).
- Commands that run the reference scripts use the new path, e.g.
  `python legacy/HN/hn_eliminar_sales.py <export> <sales> <prefix>`.
