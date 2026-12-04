# Stage dashboard — evidence per migration stage (2026-12-03)

One row per stage with the fields the roadmap requires
(`docs/roadmap/2026-12-01-rust-migration-plan.md:200-214`). Every value is
pulled from the stage's audit/plan document or a git commit — the citation
lives in the cell. Stage 6 (GT) was discarded by user decision (2026-12-03); no GT fixtures or outputs exist
anywhere in this repository.

Branch: `feat/ni-sheet-staging-merge`.

## Dashboard

| Stage | Source fixture + manifest | Python reference | Rust candidate | Functional result | XML parity | UI result | Regression result | Verdict |
|---|---|---|---|---|---|---|---|---|
| **0 — Freeze baselines** | `fixtures/{ni,hn}/source/` + `manifest.json`, `fixtures/ni/current-bm/`, `fixtures/{ni,hn}/current-generated/` — 5 manifests verifying, 0 tracked credentials (`odd/tasks/project-audit-rust-migration.md:59`) | Regeneration run `salida_{hn,ni}/verification-20261201-191345/` (`docs/audit/2026-12-01-baseline-verification.md:5-11`) | none — precedes the Rust workspace (plan `docs/superpowers/plans/2026-12-02-stage0-ni-hn-fixtures.md`) | NI 174 products, raw 24 categories/331 assignments, merged 31/461; HN 155 products, 29/228, 79 prices per book, 79 inventory, 6 phone-pricing objects (`docs/audit/2026-12-01-baseline-verification.md:26-50`) | NI outputs byte-identical to the previous build; HN identical except 3 removed categories, all 228 assignments identical (`docs/audit/2026-12-01-baseline-verification.md:19-60`) | n/a — no application yet | NI suite 27/27; fixture tool 12/12 (`docs/audit/2026-12-01-baseline-verification.md:32`, `odd/tasks/project-audit-rust-migration.md:59`) | **Accepted** — user "si aceptado iniciemos" (`odd/tasks/project-audit-rust-migration.md:179-181`), commit `eeadd74`; GT explicitly blocked (`fixtures/gt/STATUS.md`) |
| **1 — Slint/Material spike** | throwaway workspace `spikes/slint-material-20261202/`, synthetic data (no production fixture) | n/a | spike only, commits `6f94414..c2b87ef`; never promoted (`odd/tasks/project-audit-rust-migration.md:185`) | 21/21 spike tests; slint 1.19.1 + Material 1.1.0 + rfd 0.18.0 pinned (`spikes/slint-material-20261202/SPIKE-REPORT.md:13-17,48`) | n/a — no XML produced | Windows smoke pass: navigation, picker cancel, keyboard catalog/detail, focus traversal; 16,708,608 B binary alive 3 s (`odd/tasks/project-audit-rust-migration.md:185`) | `fmt`, `clippy -D warnings`, release build all PASS (`spikes/slint-material-20261202/SPIKE-REPORT.md:44-49`) | **Accepted** — user "si aceptado" (`odd/tasks/project-audit-rust-migration.md:187-189`), commit `7f0318e` |
| **2 — Rust foundation** | `fixtures/ni/source/formatted-values.json` read cell-by-cell (`docs/audit/2026-12-02-stage2-verification.md:68`) | gspread formatted-value semantics (`docs/audit/2026-12-01-business-rules-and-parity.md:29`) | commits `ceabd72..724ac47`, plan `fd05629` | inspection findings, state machine, atomic run dirs, NI+HN templates; 27 tests (`docs/audit/2026-12-02-stage2-verification.md:34-64`) | canonical `canonicalize`/`compare` verified against the real NI baseline (`docs/audit/2026-12-02-stage2-verification.md:72`) | none by design (`docs/audit/2026-12-02-stage2-verification.md:80`) | 27 passed / 2 ignored; all four gates exit 0 (`docs/audit/2026-12-02-stage2-verification.md:52-64,84-91`) | **Accepted** — 5/5 exit gates PASS (`docs/audit/2026-12-02-stage2-verification.md:21-64`), commit `4bed6f9` |
| **3 — NI clean generation (3A/3B/3C)** | `fixtures/ni/source/source.xlsx` + `manifest.json`; baselines `fixtures/ni/current-generated/`; BM refs `fixtures/ni/current-bm/` (`docs/audit/2026-12-02-stage3a-ni-clean-verification.md:4,24-28`, `docs/audit/2026-12-03-stage3b-ni-artifacts-verification.md:30-34`) | `legacy/NI/ni_core_*.py` behaviors, rule-by-rule (`docs/audit/2026-12-02-stage3a-ni-clean-verification.md:70-84`) | 3A `c582d9f`,`d2bc707`,`f25d716`; 3B `1d2932e`,`2bfa492`; 3C `42c5048..d8feacd` | clean findings allowlist pinned; artifacts: 32 priced products → 32 inventory records, 68 `PRICE_NOT_COVERED` (`docs/audit/2026-12-03-stage3b-ni-artifacts-verification.md:44-54`); result screen from the manifest (`docs/audit/2026-12-03-stage3c-ui-shell-verification.md:21-35`) | master + sales canonically identical to baseline (`docs/audit/2026-12-02-stage3a-ni-clean-verification.md:24-31`); pricebooks structure/mapping only — value parity explicitly **not claimed** (`docs/audit/2026-12-03-stage3b-ni-artifacts-verification.md:25-40`) | shell smoke: 11 UIA buttons, 0 clipped controls, brand/motion/contrast checks (`docs/audit/2026-12-03-stage3c-ui-shell-verification.md:41-69`) | 126 passed / 2 ignored at 3C close (`docs/audit/2026-12-03-stage3c-ui-shell-verification.md:86`) | **Accepted** — 3A/3C PASS; 3B PASS with the documented non-claims (`docs/audit/2026-12-03-stage3b-ni-artifacts-verification.md:25`) |
| **4 — NI merge + review (4A/4B)** | promoted inputs `fixtures/ni/merge-baseline/` (2.7 MB master, 66 KB storefront, `reporte-staging.json`) + sha256 `manifest.json` (`docs/audit/2026-12-04-stage4a-merge-engine-verification.md:27-33`) | `legacy/NI/ni_staging_merge.py` rules (`docs/audit/2026-12-01-business-rules-and-parity.md:69-82`); the 4 inputs reproduce the approved outputs hash-identical before planning (`docs/audit/2026-12-04-stage4a-merge-engine-verification.md:35-40`) | 4A `0a5ddbe..508dcb2` (+ doc `238cd83`); 4B `8eb493e,6b76967,cce90a4,477f587,11d4d2b,e671305,3c8dfdd,5e18fbb` (`docs/audit/2026-12-03-stage4b-merge-review-ui-verification.md:81`) | six change counters partition every record; decision report value-identical to `reporte-staging.json` (`docs/audit/2026-12-04-stage4a-merge-engine-verification.md:16`); 4B review model, guards, state machine (`docs/audit/2026-12-03-stage4b-merge-review-ui-verification.md:15-17`) | approve-all canonically identical to `NI-2026-12-01-*`; manual all-approved reproduces approve-all byte-for-byte (`docs/audit/2026-12-03-stage4b-merge-review-ui-verification.md:12-13`) | merge review view + wiring smoke (`docs/audit/2026-12-03-stage4b-merge-review-ui-verification.md:79`) | 216 passed / 0 failed / 2 ignored (`docs/audit/2026-12-03-stage4b-merge-review-ui-verification.md:75`) | **Accepted** — all 7 Stage 4 gate lines met (`docs/audit/2026-12-04-stage4a-merge-engine-verification.md:9-17`, `docs/audit/2026-12-03-stage4b-merge-review-ui-verification.md:10-18`) |
| **5 — HN clean bundle (5A-5E)** | `fixtures/hn/source/` + `manifest.json`; baselines `fixtures/hn/current-generated/`; image cache `fixtures/hn/HN-imagenes-cache.json` promoted with hash (`docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:65`) | `legacy/HN/hn_core_*.py` constants and rules, per-field table (`docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:44-61`) | `6bd3f92..e03c4a5` + report corrections `16228a4`,`b715f27` (`docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:21-31`) | six-file HN bundle with the exact pinned finding multiset; rules-driven names/ids (`docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:130-133`) | canonical parity for master, sales, both price books, inventory, and PhonePricingMatrix (`docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:13-17`) | no UI change in-stage; the cache input arrived in the follow-up (`7a64bc7`) | 253 passed / 0 failed / 2 ignored after the review correction (`docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:121`) | **Accepted** — 5A/5B/5C/5E met; 5D deferred-blocked, block confirmed real (`docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:116`) |
| **5 — follow-up batch ("todos continua")** | no new fixtures; inputs unchanged (`docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:123-138`) | n/a | `2e62448`,`ac0d8ee`,`a7fd130`,`7a64bc7`,`3a7dbd4`, close `18a351e` | HN-policy wording fix, exact HN finding gate, `UNRESOLVED` guard proven before any read, image-cache input, `ni/`→`engine/` rename (`docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:127-138`) | fixtures untouched; NI pins stay green; pure refactor keeps the count (`docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:130-137`) | image-cache field in the Generate view (`docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:136`) | 261 passed / 0 failed / 2 ignored, `build --release` 0 (`docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:140`) | **Accepted**; 5D still blocked (`docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md:138`), close commit `18a351e` |
| **6 — GT migration** | **none** — "No reproducible GT source fixture exists." (`fixtures/gt/STATUS.md:3`); no `gt/source/`, no baseline XML | legacy Colab/CSV flow with the undefined `FOLDER` (`core_category_sales.py:4`, `fixtures/gt/STATUS.md:11`) | none — the engine reports `COUNTRY_BLOCKED`/`UNSUPPORTED_COUNTRY` instead of fabricating (`docs/audit/2026-12-02-stage2-verification.md:48`, `docs/audit/2026-12-02-stage3a-ni-clean-verification.md:53`) | not run — required inputs absent | not run — no baseline to compare | not run | not run (no GT jobs anywhere, incl. CI) | **Discarded** - user decision 2026-12-03; record below retained |
| **7 — generalize merge + deletion to HN/NI (this batch)** | `fixtures/hn/deletion/manifest.json` (old export + current sales with hashes), `fixtures/hn/merge-baseline/manifest.json`; NI pair per spec S2 (`odd/tasks/ni-hn-functional.md`) | `legacy/HN/hn_eliminar_sales.py` captured run: 361 assignments / 359 categories (`fixtures/hn/deletion/manifest.json:7-10`); NI has **no** legacy script → engine-proven (`odd/tasks/ni-hn-functional.md` S2) | deletion engine `ffcbf99`; HN merge `56b47b8` | 6 deletion tests (HN canonical parity, guard, ordering, NI independent expectations, missing catalog-id, file name); HN merge 155 products / 388 categories / 228 assignments + manual variant (`fixtures/hn/merge-baseline/manifest.json:12-19`) | HN deletion canonically identical to the captured baseline; NI by independent set difference + ordering (`rust/tests/sales_deletion_tests.rs:107,290`); HN merge baselines **approved by the user 2026-12-03** (`fixtures/hn/merge-baseline/manifest.json:10`) | Deletion view preview + Catalog view + export/open-folder (`9d35f03`) | workspace 287 passed / 0 failed / 3 ignored at T3 close (`odd/tasks/ni-hn-functional.md` L5) | **Partial** - HN/NI deletion done; HN merge baselines approved; GT excluded by user decision (L1, `odd/tasks/ni-hn-functional.md:45`) |
| **8 — CI, docs, packaging (this batch)** | n/a (process surface) | n/a | `.github/workflows/ci.yml` (this batch), ops docs `docs/operations/{ni,hn}.md` (this batch) | CI: apt link libraries → docs-link check → `cargo fmt --check` → `clippy -D warnings` → `test --workspace`, on push/PR to `main` and `feat/ni-sheet-staging-merge` (`.github/workflows/ci.yml`) | parity fixtures run inside `cargo test --workspace` (workflow `test` step) | Deletion/Catalog views, export and open-folder shipped (`9d35f03`, `odd/tasks/ni-hn-functional.md` L5) | gates re-run for this batch — see "Gate evidence for this batch" below | **Partial** — CI + operational docs + this dashboard done; remaining: macOS packaging (roadmap line 187), visual/keyboard/packaging checks beyond the recorded smokes (line 186), legacy retirement as a user decision (line 190), GT (discarded 2026-12-03) |

## GT record (Stage 6) - discarded by user decision (2026-12-03), verbatim source retained

From `fixtures/gt/STATUS.md`:

> No reproducible GT source fixture exists.

> The user must provide the actual legacy GT source files used by the
> Colab/CSV workflow, or an explicitly approved canonical XLSX. The repository
> contains no local GT CSV/XLSX source and no baseline GT XML.

> `core_category_sales.py:4` references `FOLDER`, which is not defined in the
> tracked GT header flow. The legacy notebook context that supplied it has
> not been recovered.

> Do not fabricate GT rows, categories, paths, or XML baselines.

**Decision (2026-12-03): the user discarded GT - no GT work will be
attempted.** The record above is retained for history. Nothing GT-shaped is
generated, tested, or CI'd anywhere in this repository.

## Reading notes (allowed differences and caveats)

- **Parity is canonical, never byte** for fixtures: comparisons use
  `canonicalize`/`compare` with `as_repository_text` (CRLF→LF); byte
  equality is used only for our own determinism
  (`docs/audit/2026-12-04-stage4a-merge-engine-verification.md:42`).
- **Stage 3B:** value parity against `ni-*-1-12-2026.xml` is explicitly not
  claimed (different snapshot); the Rust artifacts omit
  `<allocation-timestamp>` by design — the only known element-set deviation
  (`docs/audit/2026-12-03-stage3b-ni-artifacts-verification.md:30-40`).
- **Stage 5:** 5D (HN sales deletion) was deferred-blocked at the stage gate
  and stayed blocked until this batch supplied the "old export + current
  sales" pair — the captured baseline now exists in
  `fixtures/hn/deletion/`.
- **Manual-variant fixtures (Stage 4B):** manual expectations are pinned as
  test assertions rather than multi-megabyte XML files, by recorded decision
  (`docs/audit/2026-12-03-stage4b-merge-review-ui-verification.md:20-22`).

## Decisions and pending items

1. **HN merge baselines** — **APPROVED** by the user on 2026-12-03 as
   captured, including both observed outcomes (359 staging-only categories
   with zero new assignments; `allocation`→`ats` mirroring for the 79 HN
   inventory records); `fixtures/hn/merge-baseline/manifest.json` records it
   (`odd/tasks/ni-hn-functional.md` T2, L10).
2. **GT** — **DISCARDED** by the user on 2026-12-03 ("descartalo"): no GT
   work will be attempted (`fixtures/gt/STATUS.md`).
3. **CI review advisories** — **APPLIED** on 2026-12-04: least-privilege
   `permissions`, SHA-pinned actions, toolchain pinned to 1.100.1, `--locked`
   gates, `timeout-minutes`, per-ref concurrency, and a hardened docs gate
   (anchors validated, inline-code stripped, zero-link runs refused) plus the
   operations-doc fixes (LEEME citation named, deletion rules deduplicated
   into `docs/operations/sales-deletion.md`, duplicate caveat removed).
4. **Legacy isolation** — **DONE** on 2026-12-04: `NI/`, `HN/`, and
   `backup-ni/` moved byte-identical into `legacy/` with a README; every
   citation updated; legacy content untouched (`legacy/README.md`).
5. **macOS packaging/signing** - cannot be produced from this Windows host
   (roadmap line 187).
6. **Legacy retirement** - separate user decision after parity gates
   (roadmap lines 190, 198); the user confirmed on 2026-12-04 that the
   legacy must not be touched.

## Gate evidence for this batch

Run from the repository root on 2026-12-03 (docs-only changes; no Rust file
touched by this task):

```text
cargo fmt    --manifest-path rust/Cargo.toml --check                         → exit 0
cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings    → exit 0
cargo test   --manifest-path rust/Cargo.toml --workspace                     → exit 0 — 287 passed, 0 failed, 3 ignored
```

The documentation-link check embedded in `.github/workflows/ci.yml` (stdlib
Python 3, `docs/**/*.md`, relative links only) was executed locally from the
workflow's own embedded source on 2026-12-03:

```text
checked 11 relative link(s) under docs; 0 broken   → exit 0
```

The first GitHub Actions run remains the real validation of the workflow
file.
