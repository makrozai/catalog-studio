# Stage 3C verification — production Slint shell and clean-result screen

**Date:** 2026-12-03 · **Branch:** `feat/ni-sheet-staging-merge`
**Plan:** `docs/superpowers/plans/2026-12-03-stage3c-ui-shell.md` (7 tasks, all complete)
**Scope:** the native desktop shell, the generate flow wired to the real state machine, and the clean-result screen. This closes roadmap Stage 3 work item 6.

## Toolchain

| Component | Version |
| --- | --- |
| rustc / cargo | 1.100.1, edition 2024 |
| slint | 1.19.1 |
| slint-build | 1.19.1 |
| rfd | 0.18.0 |
| Material Components | 1.1.0, vendored at `rust/assets/material/material-1.1.0/` |

The vendored Material copy is verified **byte-for-byte against the accepted Stage 1 spike** by `the_vendored_material_copy_matches_the_spike_byte_for_byte` (78 files), so the production shell cannot silently drift from what the user approved.

**`slint-viewer` and `slint-lsp` are not installed** (unchanged from the Stage 1 blocker record). Every `.slint` change was therefore verified with `cargo check` first — a Slint error appears at build time and was read, not retried — then with `cargo clippy`, the test suite, and a running-binary smoke test.

## Work item 6 — raw artifact manifest and clean result UI

The manifest half shipped in Stage 3B (`ArtifactManifest` with `outputs`, `artifacts`, `notes`). This stage adds the screen:

| Section on screen | Source |
| --- | --- |
| Country, flow, run id | `CleanBundle.manifest` |
| Catalog file names (always two) | `CleanBundle.files` |
| Optional artifact names (empty when disabled) | `CleanBundle.artifacts` |
| Error / warning / info counters | `ValidationReport::error_count`, `warning_count`, remainder |
| Stable finding codes | `ValidationReport::codes()` |
| Run notes, e.g. `inventory-allocation=absent-when-sheet-empty` | `CleanBundle.manifest.notes` |
| Creation time | `CleanBundle.manifest.created_at` |

`push_result` copies these values verbatim; nothing is recomputed or invented in the UI. A test pins that the stock-policy note is produced by the use case (`generate_clean.rs`), not hard-coded in `result.slint`.

The Generate screen shows the live inspection summary (`summary_tabs`, `summary_errors`, `summary_warnings`) straight from `InspectWorkbook`, replacing the spike's synthetic `4 pestañas · 174 productos · 3 advertencias` — a test asserts that synthetic wording is gone.

## Brand and accessibility

- **Palette:** `#fffaca`, `#eb99ff`, `#b342e8`, `#5e1d89`, `#250d3a`; `Palette.color_scheme = ColorScheme.dark` plus 23 `MaterialPalette.schemes.dark.*` roles mapped from `BrandColors` in `MainWindow.init`.
- **Typography:** Outfit (headings), Work Sans (body), JetBrains Mono (IDs), bundled with their OFL texts.
- **About:** AboutSlint widget plus the licence block (Slint GPLv3/commercial, Material MIT, OFL fonts, Makrozai mark). A test asserts every obligation string is present.
- **Motion:** `Motion.enabled` is set from `platform::animations_enabled()`, which reads Windows `SPI_GETCLIENTAREAANIMATION`; every `animate` block in the shell gates on it. Two unit tests cover the zero/missing and positive cases.
- **Contrast:** unchanged from Stage 1 — `#fffaca` 16.5:1, `#eb99ff` 8.8:1 on `#250d3a`, both above WCAG AA 4.5:1.

## Windows smoke evidence

Release binary `rust/target/release/catalog-studio.exe`, **16,822,784 bytes**.

| Check | Observed |
| --- | --- |
| Alive after 3 seconds, no startup panic | true (pids 4004, 13496, 9348 across runs) |
| Window accessible name | `Catalog Studio` |
| Navigate → Generate | true |
| Navigate → Result | true |
| About opens / closes | true / true |
| Navigate back → Generate | true |
| Terminated cleanly | true |
| Buttons exposed to UIA | 11 (Generate, Result, Merge, Catalog, Templates, Deletion, NI, GT, HN, Seleccionar XLSX, Acerca de) |
| Controls clipped outside the window | **none** |

Screenshots: `SPIKE-GENERATE.png`, `SPIKE-RESULT.png`, `SPIKE-ABOUT.png` in `.superpowers/sdd/2026-12-03-stage3c-ui-shell/`.

The automated pass does **not** open the native file picker (it is modal). Picker-cancel behaviour is covered by the Stage 1 smoke test and by the state-machine tests that pin `Cancel` as non-generating.

## Defect found and fixed during the smoke test

Adding the `Result` tab made six tabs, and the spike's 720 px window clipped **Deletion**. The control existed (UIA listed it) but overflowed the 816 px content viewport. A bounding-rectangle probe (`probe-buttons.ps1`) made this measurable instead of a visual guess: at 720 px and again at 880 px it reported clipped controls; at **960 × 720** it reports `clipped_controls=none`. Fixed in `d8feacd`.

## Deliberate scope limits

1. **Catalog and Merge views are not ported.** Their data sources belong to Stage 8 (catalog validation) and Stage 4 (merge). The navigation keeps the five approved tabs plus `Result`; `Templates` and `Deletion` are placeholders that name their owning stage.
2. **Generation runs synchronously** inside the confirm callback. The run takes well under a second on the fixture; the design's "background worker + typed UI events" is Stage 8 work.
3. **The result screen shows the last completed run only**; there is no run history.

## Quality gates

```text
cargo fmt --manifest-path rust/Cargo.toml --check
cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings
cargo test   --manifest-path rust/Cargo.toml --workspace
cargo build  --manifest-path rust/Cargo.toml --release
```

All four pass. **126 tests passing, 2 ignored** (the two ignored tests are Stage 2 maintenance tools).

## Open items

1. **Stage 4** — NI staging merge and the two-level merge review.
2. **Stage 8** — catalog validation view, background worker, packaging, and legacy governance.
3. **GT** — still blocked on real source files (`fixtures/gt/STATUS.md`).
4. **Placeholder tabs** (`Templates`, `Deletion`) need their owning stages before they show anything.
