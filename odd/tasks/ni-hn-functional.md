# Feature: NI + HN functional completeness (deletion, merge, CI, UI, docs)

Objective: make the NI and HN flows fully functional with what the repository already contains — HN/NI sales deletion, HN merge, CI, the missing UI views, operational docs, and the evidence dashboard. **GT generates nothing** (no more information exists).
Branch: `feat/ni-sheet-staging-merge` (push to `makrozai/catalog-studio`, Conventional Commits, no AI attribution, never force-push).
Test runner: plain `cargo` from the repo root: `cargo fmt --manifest-path rust/Cargo.toml --check`, `cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings`, `cargo test --manifest-path rust/Cargo.toml --workspace`, `cargo build --manifest-path rust/Cargo.toml --release` at close.
Constraints inherited: no network in app/tests; no new crates / no Cargo.toml changes; `NI/`, `HN/`, `STAGINGSTORE/`, existing fixtures read-only; NI behavior must not move (all NI suites stay green); Rust edition 2024 (`gen` reserved); parity via `canonicalize`/`compare` + `as_repository_text`, never byte equality for fixtures.

## Specs

S1 — HN sales deletion (roadmap 5D + Stage 7 line 169). Audit fixture row verbatim: "HN deletion | Old export + current sales | Expected deletion XML | Set differences, dependency guard, ordering" (`docs/audit/2026-12-01-business-rules-and-parity.md:179`). Rules from `HN/hn_eliminar_sales.py:18-66` (audit `:127-134`): output = categories and assignments present in the old export but absent from the current sales; **dependency guard**: refuse (error, no output) when a current category hangs from a category selected for deletion (`:48-50`); **ordering**: categories children-before-parents by descending depth then id (`:54`), and `<category>` elements before `<category-assignment>` per the XSD (`:56-59`); output file `{output_prefix}-sales-ELIMINAR.xml`.
Captured baseline (reference run, this session): command `python HN/hn_eliminar_sales.py STAGINGSTORE/backup_storefront_HN.xml fixtures/hn/current-generated/HN-cargaX-sales.xml <scratch>/HN-cargaX` → exit 0, "361 asignaciones y 359 categorias a eliminar". Inputs and output with SHA-256:
- old export `STAGINGSTORE/backup_storefront_HN.xml` — 303139 B — `08aa0de8054ee3c577a47fe8f81d63cc06b261815de8c1889de6a07199e8856d`
- current sales `fixtures/hn/current-generated/HN-cargaX-sales.xml` — 47355 B — `34aa2818ce8e52c21a08bfc63d947009737c5654fe4b59d1f66ff1cef7b6ab46`
- expected `HN-cargaX-sales-ELIMINAR.xml` — 42744 B — `69128fc93c9b90272428010513bf70f863d3d4a13c66ae9418c0120393af5fc4`
Acceptance: the fixture is promoted to `fixtures/hn/deletion/` with a `manifest.json` in the `fixture-directory-manifest/v1` style (inputs, reference command, counts, hashes); canonical parity of the generated deletion XML against it; a guard test proving refusal with no output when a current category hangs from a doomed one; ordering asserted (depth-desc categories, categories before assignments); NI suites untouched.

S2 — NI sales deletion (Stage 7 line 169: "Apply the common sales-deletion engine to NI/GT after HN proves its baseline; require per-country old/current sales fixtures and dependency checks" — GT excluded by the user). The same engine over the NI pair: old export `fixtures/ni/merge-baseline/backup_25-11-26_storefront_NI.xml`, current sales `fixtures/ni/current-generated/NI-cargaX-sales.xml`. **No legacy NI deletion script exists** (`NI/` has no `*eliminar*`), so NI's expectations are derived independently inside the tests: the expected set difference is computed from the two inputs by the test itself, plus the same guard and ordering assertions. Document this as engine-proven, not reference-proven.

S3 — HN merge (Stage 7 lines 160-178, GT excluded). Reuse the common merge traversal/review engine for HN: inputs = generated clean (`fixtures/hn/current-generated/HN-cargaX-{master,sales}.xml`) + staging snapshot `STAGINGSTORE/back_master_HN.xml` (1745080 B, 2026-11-13) and `STAGINGSTORE/backup_storefront_HN.xml`. Configure HN merge policies and artifact coverage explicitly (price book ids `HNL_list_price`/`HNL_sale_price`, inventory `HN_ecomm_inventory`, the artifacts toggle), record the real country (`Hn`) in the manifest, and name outputs `HN-<fecha>-master.xml` / `HN-<fecha>-sales.xml` mirroring NI's `NI-<fecha>-*`. Produce the approve-all baseline and a scripted manual-decision baseline and **present them for business approval** (exit gate: "New merge baselines are approved rather than presented as preservation of a pre-existing merge implementation"). Every NI merge parity test stays green; `Country::Ni` hardcodes in the merge path become per-country configuration without changing NI's bytes.

S4 — CI (Stage 8 line 188: "Add CI for Rust tests, parity fixtures, formatting, and documentation checks"). Create `.github/workflows/ci.yml`: on push/PR to `feat/ni-sheet-staging-merge` and `main` — `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, on `ubuntu-latest` with stable Rust and the system libraries the Slint/winit binary needs at link time. The parity fixtures run inside the test suite. No GT jobs.

S5 — Missing UI views and workflows (Stage 8 lines 184-186), NI+HN only:
- **Deletion view**: the `Deletion` navigation entry exists (`main.slint:198-210`) but has no view. Add one that picks the old export and the current sales (rfd, following the merge-inputs pattern), runs the S1/S2 engine for the selected country, and shows the resulting counts/output name; failures surface through the existing `error_code` pattern.
- **Catalog view**: the `Catalog` entry (`main.slint:162-174`) has no view. Add a minimal functional one: load a master XML, list products with a search/filter box, show one product's detail, and a raw-XML toggle for the selected product.
- **Open-folder/export workflow**: after a successful run, an action that reveals the output folder (local only, no network), completing the Result view's flow.
- Pin the wiring with `ui_shell_tests`-style source assertions (the established pattern); keep `the_generator_is_invoked_from_exactly_one_callback` green.

S6 — Operational documentation (Stage 8 line 189): `docs/operations/ni.md` and `docs/operations/hn.md` covering per-country run configuration end to end — inputs, generated files, BM import order (from `salida_hn/carga-2026-12-04/LEEME.txt`), the deletion flow (old export + current sales + `*-sales-ELIMINAR.xml` in DELETE mode), merge inputs and decision flow, image-cache option, and known data caveats — all from evidence already in the repository.

S7 — Evidence dashboard (roadmap lines 200-214): `docs/audit/2026-12-03-stage-dashboard.md` with the required fields (source fixture + manifest, Python reference, Rust candidate, functional result, XML parity, UI result, regression result, verdict) for Stages 0-5 and this batch; GT recorded as blocked with the reason from `fixtures/gt/STATUS.md`.

S8 — Close: full battery including `build --release`, feature-doc updates, push, RDD assess. **Out of scope:** anything GT (user), macOS packaging (impossible from this Windows host, roadmap line 187), legacy retirement (user decision), PR creation (delivery decision, reported at close).

## Tasks

- T1 [S1+S2] delegated writer — the common sales-deletion engine + HN parity + NI independent expectations (one unit: one engine, two countries, code+tests together). **DONE** — commit `ffcbf99` (6 tests: HN canonical parity vs the captured baseline, guard, ordering, NI independent expectations, missing catalog-id, file-name; workspace 267 passed / 0 failed / 2 ignored).
- T2 [S3] delegated writer — HN merge generalization + baselines presented for approval.
- T3 [S5] delegated writer — Deletion view + Catalog view + open-folder workflow.
- T4 [S4+S6+S7] delegated writer — CI + operational docs + evidence dashboard (non-code surface).
- T5 [S8] inline — battery, RDD assess, push, close.

## Log

L1 (user, verbatim): "ejecuta todo, lo de GT no generes nada porque no tenemos mas informacion. solo que sea funcional NI y HN que ya hacemos trabajos con eso"
L2: batch grounded before Task 1: the5D inputs were found in the repository (`STAGINGSTORE/backup_storefront_HN.xml` = the SFCC export the reference docstring requires), Python 3.12.10 runs the stdlib-only reference, the guard did not fire on the real pair (exit 0), and the expected baseline was captured with the hashes recorded in S1. NI's pair also exists; no legacy NI deletion script exists (recorded in S2). The UI already carries `Deletion`/`Catalog` nav entries with no views behind them (S5).
L3 (T1, S1-S2): writer executed with RED (E0432 — module absent) → GREEN 6/6, parent spot check re-ran `sales_deletion_tests` 6/6, surfaces verified against the declaration. The fixture `fixtures/hn/deletion/` (expected XML + manifest with input hashes and the reference command) was promoted by the parent before the writer started. Gates reported and spot-checked: fmt=0, clippy=0, workspace 267 passed / 0 failed / 2 ignored; NI suites green (merge_parity + ni_master + ni_sales preserved). S2 documented as engine-proven (no legacy NI script) with the expectation computed independently inside the test. Commit `ffcbf99`.
