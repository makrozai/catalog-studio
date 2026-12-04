# Staged Rust migration plan — 2026-12-01

## Strategy

Migrate one behavior-complete slice at a time. Keep the current Python implementation as the reference oracle until every country/artifact passes its parity gate. Do not delete, move, or “modernize” legacy code before the corresponding replacement is proven.

Every stage produces a small reviewable work unit with its tests and documentation. A stage is not complete because it compiles or produces XML; it must satisfy its observed exit gate.

## Stage 0 — Freeze the baseline and align the repository

**Goal:** make current behavior reproducible before rewriting it.

### Work

- Preserve the audit, business-rule inventory, design, and this plan.
- Capture one canonical XLSX snapshot per country and its run manifest.
- Map GT's legacy CSV inputs into the canonical workbook.
- Recover the legacy GT `FOLDER` context or document the approved correction.
- Capture raw/merged XML and HN additional artifacts from the same snapshots.
- Pair staging master/sales by snapshot ID.
- Review fixture confidentiality and visibility.
- Narrow `.gitignore`: target credentials and generated directories without ignoring every JSON/XML report or approved fixture.
- Add the root README and correct NI/HN documentation drift.

### Exit gate

- Every planned fixture has a source snapshot, run manifest, expected outputs, and named owner.
- Missing GT baseline/XSD/image-network constraints are recorded with no silent waiver.
- Existing NI tests remain green.
- No current source XML or business rule is intentionally changed.

## Stage 1 — Validate the native UI toolkit with a throwaway spike

**Goal:** prove the riskiest Slint/Material assumptions before committing to implementation.

### Work

- Pin compatible Slint 1.18+ and Material 1.1 versions.
- Render the dark brand scheme, logo, Outfit/Work Sans/JetBrains Mono.
- Build country selection and a local file picker.
- Display a validation dialog with cancel/generate-anyway actions.
- Render a virtualized catalog of at least 2,000 synthetic products and a product detail.
- Exercise entity/attribute merge controls and pending counters.
- Verify short transitions and reduced-motion behavior.
- Smoke-test a Windows native package.

### Exit gate

- The required workflows are usable with keyboard and visible focus.
- Catalog scrolling and detail inspection are responsive.
- Brand fonts/logo render without external paths or network.
- Packaging and component version compatibility are demonstrated.
- Spike remains labeled throwaway; no business logic is promoted implicitly.

## Stage 2 — Build the Rust foundation, inspection, and templates

**Goal:** create the production boundaries without generating catalog XML yet.

### Work

- Create the Rust workspace and typed domain/application models.
- Implement local XLSX reading and run manifests.
- Implement canonical tab/column detection and structured findings.
- Implement the inspection state machine and responsive progress events.
- Generate per-country synthetic valid XLSX templates with `rust_xlsxwriter`.
- Add canonical XML comparison infrastructure for later stages.
- Narrowly implement repository ignore/fixture conventions.

### Exit gate

- No Google credential or network is required for workbook inspection.
- Findings identify sheet/row/column/entity/raw value/consequence where available.
- Cancel never creates final output; GenerateAnyway follows the intended state machine.
- Each template opens in Excel/LibreOffice, passes inspection, and has a deterministic expected-output fixture.
- Domain and adapter tests pass.

## Stage 3 — Migrate NI clean generation

**Goal:** produce NI master and sales from the canonical workbook with no staging behavior.

### Work

- Port shared product/category transformations and NI category derivation.
- Preserve exact shared options, NIO currency, PRLN 60.00, and the separate 666.00 plan-option policy.
- Preserve duplicate handling, category paths, empty values, image conventions, and warning consequences.
- Implement NI price books and inventory as separate optional artifacts from Sheet-covered products only; do not include baseline-only products in clean generation.
- Never invent inventory allocation when Sheet stock is empty; record a structured finding and leave clean generation without an invented value.
- Implement raw artifact manifest and clean result UI.

### Exit gate

- Exactly two clean catalog XML files are produced: `NI-cargaX-master.xml` and `NI-cargaX-sales.xml`.
- NI price books/inventory, when enabled, contain only Sheet-covered products and match the approved NI auxiliary baseline/mapping; absent stock values are not invented.
- Raw master/sales match the approved NI baseline using the XML equivalence contract.
- Validation findings and output consequences match the baseline.
- No staging attribute appears through the clean path.
- Repeated runs produce identical canonical outputs.

## Stage 4 — Migrate NI staging merge and review UI

**Goal:** reproduce NI approve-all merge behavior and add traceable manual decisions.

### Work

- Port merge rules as an independent use case.
- Require an explicitly paired staging snapshot.
- Build global/entity/attribute approval and rejection with overrides and counters.
- Emit decision report and atomic merged bundle.
- Keep approve-all and manual-variant fixtures separate.

### Exit gate

- Exactly two merged importable XML files are produced: `NI-<fecha>-master.xml` and `NI-<fecha>-sales.xml`; auxiliary reports are not BM imports.
- Approve-all merged master/sales match the approved current NI merge baseline.
- Merged price books/inventory update Sheet-covered values, add new Sheet products, preserve baseline-only records, and preserve baseline stock when the Sheet stock is empty.
- Entity and attribute decisions, overrides, and pending behavior match expected fixtures.
- No pending change is silently applied.
- Decision reports explain every output difference.
- Clean generation remains independent and unchanged.

## Stage 5 — Migrate HN in artifact-sized slices

### 5A — Master and sales

**Exit gate:** master/sales match the approved HN baseline, including all five shared options and HNL behavior.

### 5B — Pricebooks and inventory

**Exit gate:** both pricebooks and inventory match baseline, including price selection, omitted SKUs, allocation, and warnings.

### 5C — PhonePricingMatrix

**Exit gate:** IDs, fields, omissions, and provisional-source behavior match expected custom objects. Vlocity remains the official source; no official-price claim is made for Sheet-generated objects.

### 5D — Sales deletion

**Exit gate:** deletion sets, dependency guard, and ordering match expected XML. No deletion operation is executed in Business Manager.

### 5E — Per-run image settings

**Exit gate:** every country defaults to internal location `/`; optional external mode produces approved outputs with its URL/verification settings. Network-dependent checks are explicitly marked when unavailable.

## Stage 6 — Migrate GT through the canonical workbook

**Goal:** replace legacy Colab/CSV inputs without losing GT-specific output behavior.

### Work

- Implement the approved CSV-to-canonical-XLSX mapping.
- Preserve GT catalogs, category hierarchy/root fallback, option values, and output descriptors.
- Resolve the legacy `FOLDER` defect through an approved behavior decision rather than guessing.

### Exit gate

- The recovered or approved baseline exists and is reproducible.
- Master/sales match that baseline or a documented user-approved correction.
- No Colab, Drive mount, Google credential, or multi-CSV input is required.
- Input-mapping differences are reported explicitly.

## Stage 7 — Generalize merge and sales deletion to HN and GT

**Goal:** expose the same clean/merge workflow and guarded sales-deletion generation across all countries without assuming NI output is a baseline for other countries.

### Work

- Reuse the common merge traversal/review engine.
- Configure legacy/HN/GT merge policies and artifact coverage explicitly.
- Create expected approve-all and manual-decision baselines with business review.
- Apply the common sales-deletion engine to legacy/NI/GT after HN proves its baseline; require per-country old/current sales fixtures and dependency checks.
- Re-run every NI parity test to prevent shared-engine regressions.

### Exit gate

- legacy/HN/GT clean outputs remain unchanged.
- legacy/HN/GT merge previews and final decisions are traceable.
- Sales-deletion XML matches expected per-country fixtures, including guards and ordering; no BM deletion/import or master-product deletion occurs.
- New merge baselines are approved rather than presented as preservation of a pre-existing merge implementation.
- All NI merge parity tests remain green.

## Stage 8 — Complete catalog validation, packaging, and legacy governance

### Work

- Finish virtualized catalog search/filter/detail and optional raw XML view.
- Complete technical failure, findings, export, and open-folder workflows.
- Run visual, keyboard, contrast, reduced-motion, and packaging checks.
- Build and smoke-test the macOS package on macOS or a macOS CI runner, including the applicable signing/notarization path; do not assume cross-compilation from Windows.
- Add CI for Rust tests, parity fixtures, formatting, and documentation checks.
- Update operational documentation for each country and run configuration.
- Propose legacy retirement only after all relevant parity gates pass.

### Exit gate

- Every S1-S8 requirement has observed evidence.
- All country/artifact parity gates are green or explicitly incomplete.
- No unresolved output difference is hidden.
- The application works from a local XLSX without Google credentials.
- Legacy retirement is a separate user decision, not a side effect of the migration.

## Stage comparison dashboard

Record this for every stage:

| Field | Required evidence |
|---|---|
| Source fixture + manifest | Exact IDs, paths, hashes, and run configuration |
| Python reference | Commit and generation command/procedure |
| Rust candidate | Commit and test command |
| Functional result | Counts and structured findings |
| XML parity | Canonical diff and allowed differences |
| UI result | Workflow exercised and observed status |
| Regression result | Previously accepted slices re-run |
| Verdict | Accepted / partial / blocked with reason |

## Delivery rules

- Keep behavior changes separate from refactoring and documentation-only work.
- Do not bundle two country migrations into one unreviewable work unit.
- Re-run all previously accepted parity fixtures after changing shared code.
- Never relax a comparison just to make a stage pass.
- Report unavailable XSDs, network images, missing baselines, or unverified BM behavior explicitly.
- Push, PR, merge, deployment, Business Manager import, and legacy deletion remain separate human decisions.
