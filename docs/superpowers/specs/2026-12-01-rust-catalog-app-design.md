# Native Rust catalog application — design

Status: **Approved by user on 2026-12-02**

Date: 2026-12-01

Feature: `odd/tasks/project-audit-rust-migration.md`

## Intent

Build a native desktop application that makes catalog generation safer and easier to validate across NI, GT, HN, and future countries. It must preserve current business behavior and XML outputs while replacing the coupled Python execution model with an explicit, testable Rust architecture.

Normal use requires only a local XLSX workbook. No Google credentials are needed.

## Goals

- Native Rust UI and business logic using **Slint + Material Design**.
- Country selection for NI, GT, and HN, with explicit extension points for new countries.
- One canonical four-tab XLSX contract and downloadable synthetic valid templates.
- Independent clean-generation and staging-merge flows for every country.
- Inspection before generation, with actionable findings and cancel/generate-anyway choices.
- Real processing state, technical failure reporting, and atomic output delivery.
- Merge preview with global, entity, and attribute approval/rejection.
- Structured catalog exploration and product-level XML value validation.
- Per-stage parity against current Python outputs.

## NI output contract

Each selected flow produces **exactly two importable XML files**, with the current structure and semantics:

| Flow | Importable outputs |
|---|---|
| Clean generation | `NI-cargaX-master.xml`, `NI-cargaX-sales.xml` |
| Staging merge | `NI-<fecha>-master.xml`, `NI-<fecha>-sales.xml` |

The table above defines the **catalog** contract. NI price books and inventory are **separate optional artifacts**, not additional catalog XML and not part of the two-file master/sales contract. Validation reports, run manifests, logs, and merge-decision reports are auxiliary non-XML artifacts and are not intended for Business Manager import. Running both flows creates separate bundles, never a combined catalog XML.

Approved NI extension:

- Clean NI price books/inventory include only products present in the Sheet.
- Merge starts from the user's current baseline and updates values for products covered by the Sheet.
- Merge adds Sheet products missing from the baseline.
- Baseline products not covered by the Sheet are preserved.
- Master and sales behavior remains unchanged.

Clean output matches the current clean generator. Approve-all merge output matches the current merge. Only a changed input snapshot or an explicit manual merge decision can intentionally change catalog business content.

## Non-goals

- Implementing the application as part of the current audit/documentation request.
- Business Manager import, reindexing, or deployment automation.
- Google Sheets API, OAuth, service-account, or Google-key integration in the normal workflow.
- A Python runtime or sidecar in the final product.
- A big-bang rewrite that discards working behavior before parity is proven.
- Making all country rules identical. Uniform input and architecture do not erase country-specific business policies.
- Replacing Vlocity as the official PhonePricingMatrix source.

## Anti-goals / failure conditions

- Output changes silently because of language, XLSX parser, formatting, or merge behavior.
- The UI reports success when output was not written completely.
- Validation warnings are hidden in a log or confused with fatal technical failures.
- Staging changes are merged without visible source and user decision.
- Country-specific logic leaks into shared helpers through more conditionals.
- Fake progress percentages, frozen UI, or non-atomic final artifacts.
- Deleting or moving current working assets during the audit.

## Approaches considered

### 1. Rust core with React/Tauri UI

Fast access to React/EinUI components, but rejected by the user in favor of a native all-Rust UI.

### 2. Rust shell with Python sidecar

Useful only as an emergency transition. It preserves two runtimes and the existing coupled logic, so it is not the target architecture.

### 3. Big-bang all-Rust rewrite

Technically clean on paper but high risk: current generators contain undocumented business rules and lack source fixtures. Rejected.

### 4. Staged all-Rust rewrite with native Slint UI — selected

Build explicit domain/application boundaries, keep Python as a reference oracle during migration, and promote each Rust slice only after its parity gate passes. Slint Material provides native components and dark/custom schemes without React or WebView.

## Approved decisions

| Area | Decision |
|---|---|
| Application name | Catalog Studio |
| UI toolkit | Native Slint + Material Design 3 components |
| Theme | Dark mode using the user's brand palette and logo |
| Brand palette | `#fffaca`, `#eb99ff`, `#b342e8`, `#5e1d89`, `#250d3a` |
| Typography | Outfit headings, Work Sans UI/body, JetBrains Mono for IDs/XML |
| Input | One local canonical XLSX per country; no Google credentials |
| Templates | Downloadable per-country synthetic valid XLSX |
| Validation | Inspect first; cancel to correct/reupload or generate anyway with current behavior |
| Clean/merge | Separate options for every country |
| Merge review | Global, product/category, and attribute-level approval/rejection with overrides and counters |
| Migration | Staged rewrite with XML parity at every stage |
| Image settings | Per-run for every country: internal by default; optional external with URLs and explicit verification settings |
| NI pricebooks/inventory | Separate optional artifacts: clean covers Sheet products only; merge updates/adds Sheet-covered records and preserves baseline-only records |
| NI stock | Never invent stock in clean generation when the Sheet is empty; merge preserves baseline allocation until the Sheet provides a value |

## Architecture

### Workspace layout during migration

```text
rust/
  Cargo.toml
  src/                         # Slint desktop entry point only
  crates/
    domain/                    # Typed business model and invariants
    application/               # Use cases, state machines, progress/events
    countries/                 # ni, gt, hn configuration and local policies
    infrastructure/            # XLSX, XML, filesystem, image adapters
    parity/                    # Development-only baseline comparison tools
  assets/
    brand/                     # Logo and licenses
    fonts/                     # Outfit, Work Sans, JetBrains Mono + OFL files
    material/                  # Pinned Slint Material component release
    schemas/                   # Approved Demandware XSDs when available
  fixtures/                    # Controlled snapshots; visibility reviewed before commit
```

Existing Python remains in place as reference behavior until retirement is explicitly approved. There is no production dependency between the Rust workspace and Python.

### Domain model

Use typed, side-effect-free structures for:

- `Country`, `CountrySpec`, `RunSpec`, `ImageSettings`
- `Workbook`, `Worksheet`, `Row`, `CellValue`, `SourceLocation`
- `Product`, `Plan`, `Category`, `CategoryAssignment`, `ProductOption`
- `CatalogArtifact`, `PricebookArtifact`, `InventoryArtifact`, `CustomObjectArtifact`
- `ValidationFinding`, `Severity`, `ValidationReport`
- `StagingChange`, `ChangeKind`, `MergeDecision`, `MergeDecisionReport`
- `ArtifactManifest`, `ComparisonReport`, `AllowedDifference`

Every finding carries, when available: country, flow, sheet, row, column, entity ID, raw value, consequence, and remediation. User-facing text is separated from stable error codes.

### Application use cases

1. `InspectWorkbook`
2. `GenerateCountryTemplate`
3. `GenerateCleanCatalog`
4. `InspectStagingInputs`
5. `PreviewStagingMerge`
6. `ApplyMergeDecisions`
7. `CompareArtifacts`
8. `ExportArtifactBundle`
9. `ReadCatalogForValidation`

Use cases receive explicit inputs and return typed outputs/events. They do not read ambient globals, connect to Google, or write directly at module scope.

### Country adapters

A country adapter provides:

- Catalog IDs, currency, payment terms, image mode, shared-option constants, output descriptors.
- Required tabs, columns, value normalization, and validation rules.
- Product/category transformation policies.
- Additional artifact generators such as NI/HN pricebooks, inventory, HN PhonePricingMatrix, and sales deletion.
- Merge-policy configuration and country-specific rules.

Use small interfaces only for behavior that truly varies. Shared XML construction, merge traversal, validation reporting, and comparison logic stay in common modules. Do not create one crate per country or a large trait full of pass-through methods.

## Flow state machines

### Clean generation

```text
CountrySelected
  → WorkbookSelected
  → Inspecting
  → ValidationReady
      ├─ Cancel → WorkbookSelected (correct/reupload)
      └─ GenerateAnyway / ValidGenerate
          → Generating
          → Completed | Failed
```

Rules:

- Inspection does not create final XML.
- Findings are shown before generation, including workbook, product, category, price, and image issues.
- GenerateAnyway preserves current generation semantics.
- Cancellation during processing is allowed only at explicit safe boundaries.
- Final artifacts are written to a temporary run directory and moved atomically to the final bundle only after all required outputs are complete.

### Staging merge

```text
CleanArtifactsSelected + StagingSnapshotSelected
  → InspectingStaging
  → MergePreview
      ├─ GlobalDecision
      ├─ EntityDecision
      └─ AttributeDecision
  → AllChangesResolved
  → ApplyingDecisions
  → Completed | Failed
```

Rules:

- Staging master and sales are selected as one identified snapshot, not independently by mtime.
- Every change displays source, entity, attribute, old value, proposed value, and current decision.
- Entity decisions apply to child attributes; attribute overrides are explicit.
- Global approve/reject actions update all visible or all changes according to a clearly labeled scope.
- Pending changes are never silently applied. Final confirmation exposes them and requires an explicit decision for the remainder.
- Approve-all reproduces current merge behavior. Manual decisions produce a deliberate variant and a decision report.
- The decision report is stored with the artifact manifest.

## UI structure

### Primary navigation

- **Generate:** country, workbook, inspection, processing, results.
- **Merge:** clean inputs, staging snapshot, review tree, decisions, results.
- **Catalog:** virtualized product/category list with search/filter and detail view.
- **Templates:** per-country synthetic valid XLSX download and schema guidance.
- **Sales deletion:** separate guarded workflow for old/current sales comparison, dependency validation, deletion preview, and export. Never a BM operation or master-product deletion.

### Generate screens

1. Country and operation selection.
2. File selection with name, size, hash, per-run image settings, and detected tabs.
3. Validation summary with counts and grouped findings by sheet/product/category/severity.
4. Finding detail with raw value, consequence, and suggested correction.
5. Confirmation with Cancel and GenerateAnyway actions.
6. Real stage-based processing with current operation and cancellable safe points.
7. Results with output files, technical status, remaining findings, manifest, and open-folder/export actions.

### Merge review

- Entity tree: products/categories → attributes.
- Old/proposed value comparison and change kind.
- Pending/approved/rejected counters and filters.
- Global/entity/attribute actions with override indicators.
- Final decision summary before writing.

### Catalog validation

- Virtualized list for large catalogs.
- Search/filter by SKU, name, brand, category, and validation state.
- Product detail grouped into basic data, attributes, options, images, prices, and categories.
- Structured values are primary; raw XML is an optional inspectable view, not the main validation experience.

## Visual system

### Brand tokens

| Role | Proposed token |
|---|---|
| Main background | `#250d3a` |
| Main text | `#fffaca` — 16.52:1 on background |
| Primary action | `#eb99ff` background with `#250d3a` text — 8.80:1 |
| Brand accent | `#b342e8` for logo, icons, large accents, non-text highlights |
| Subtle surface | `#5e1d89` and derived surface levels |
| Semantic states | Independent error/warning/success colors; do not overload brand colors |

`#b342e8` on the base has 4.06:1 and white on `#b342e8` has 4.32:1, so neither is used for normal-size text requiring 4.5:1.

Use `Recurso 14.svg` as the preferred vector logo source. Copy brand assets into the application only during implementation; do not depend on the author's absolute OneDrive path at runtime.

### Typography

- Outfit SemiBold 28–32px main titles; Outfit Medium 20–24px section titles.
- Work Sans Regular 16px body and 14px dense data; Work Sans Medium 14px controls.
- JetBrains Mono Regular 13–14px for technical IDs and XML.
- Bundle fonts and SIL OFL notices.

### Motion and accessibility

- Short 200–250ms state transitions and Material ripple/state layers.
- Motion explains navigation, expansion, confirmation, and progress; avoid decorative constant motion.
- Honor reduced-motion settings with a static final state.
- Visible keyboard focus, 4.5:1 normal-text contrast, keyboard-accessible decisions, and no color-only status meaning.

## Infrastructure choices

| Concern | Proposed choice | Reason |
|---|---|---|
| XLSX reading | `calamine` | Pure Rust Excel/OpenDocument reading |
| XLSX template writing | `rust_xlsxwriter` | Multiple worksheets, formatting, validation; write-only by design |
| XML | `quick-xml` | Streaming reader/writer and optional Serde support |
| UI | Slint 1.18+ and pinned Material 1.1 | Native components and light/dark custom schemes |
| Serialization | Serde-compatible typed reports/manifests | Stable decision, validation, and parity reports |
| Filesystem | Explicit run/manifest abstraction | Atomic bundles, test isolation, no hidden writes |
| Progress | Background worker + typed UI events | Responsive native UI without fake progress |

Versions are pinned only after the implementation spike proves compatibility. Do not track a moving Material/main branch.

## Security and data handling

- Treat workbooks, XML, HTML attributes, URLs, and staging data as untrusted input.
- No shell execution or source concatenation.
- Validate output paths and keep writes inside the selected run directory.
- Do not log credentials or embed Google secrets; normal operation needs none.
- Review fixture contents before version control. `.gitignore` must protect credentials without hiding all JSON/XML reports and approved fixtures.
- Network image verification is a separate explicit per-run capability, not an invisible requirement of local XLSX processing.

## Testing and acceptance

### Test levels

- Unit tests for normalization, country policies, validation, merge decisions, and state transitions.
- Fixture tests for each artifact type and run manifest.
- Python/Rust differential tests until all country slices are migrated.
- Canonical XML tree comparison with exact field values and explicit allowed differences.
- Template round-trip: generated XLSX → inspect → valid confirmation → deterministic reference XML.
- UI workflow tests for cancel/generate-anyway, merge overrides, pending decisions, and failure states.
- Native packaging smoke tests and visual/accessibility checks.

### Per-slice promotion gate

A Rust slice is accepted only when:

1. Its source fixture and run manifest are pinned.
2. All targeted unit/integration tests pass.
3. Canonical output matches the approved baseline or documented intentional decisions.
4. Structured findings and output consequences match.
5. Two runs produce the same canonical result.
6. Differences are reviewed and the parity report is recorded.

Python remains the reference implementation for slices that have not passed.

## Builder decisions still open

These are deliberately not presented as user approvals:

- **Resolved:** Windows and macOS are initial delivery targets. Development/validation starts on Windows; macOS gets its own build, signing/notarization, and runtime evidence on macOS or a macOS CI runner. Linux is not an initial target.
- UI copy/localization policy.
- Exact Demandware XSD sources and versions.
- Fixture storage/sanitization and which real business snapshots may be committed.
- **Resolved:** if URL image verification is enabled but unavailable, report it as unverified; never claim successful image validation.
- Final legacy retirement and repository reorganization after parity.
- Slint/Material compatible dependency versions and native packaging details.
- Expected approve-all merge baselines for HN and GT, which have no current merge implementation.
- NI price-selection mapping by product type and explicit treatment of the two inverse-price baseline cases; these must be approved during the NI pricebook slice.

## Builder-check decisions resolved

A fresh builder review identified decisions that materially affected planning. All are now resolved:

1. **Resolved:** the user is the acceptance authority for reference snapshots, run manifests, baselines, and intentional parity differences. The implementation agent prepares evidence; the user approves it.
2. **Resolved:** use the Slint Royalty-free Desktop, Mobile and Web Applications License 2.0, with an accessible About screen containing AboutSlint and the required notices. No embedded-system use or paid GUI Test Framework is assumed.
3. **Resolved:** accepted vertical slices can be released independently after their parity gates pass. The first slice is NI clean, followed by NI merge and the subsequent country/artifact slices.
4. **Resolved:** include PhonePricingMatrix as an optional provisional operation and sales-deletion XML as a separate guarded operation. Generalize sales-deletion generation (categories and assignments) to legacy/NI/GT/HN with per-country fixtures and dependency checks. It is outside clean bundles, requires explicit confirmation, never imports into BM, and does not imply master-product deletion.
5. **Resolved in principle:** no Development/Staging/Production presets, environment selection, or editable environment configuration. Clean generation and merge are environment-agnostic; merge inputs are simply the files the user selects.
6. **Resolved:** every country supports per-run image configuration, not environment presets. Default is `<internal-location base-path="/"/>` like NI. Optional external mode requests the HTTP/HTTPS base URL and explicitly chosen verification settings. External link generation can be offline; network access is required only when URL existence verification is enabled.

## Design approval requested

Approve this architecture and the staged parity strategy before any Rust project scaffolding, dependency installation, UI prototype, or production implementation.
