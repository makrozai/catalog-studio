# NI/HN Baseline Fixture Freeze Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Create reproducible NI/HN source and output baselines, a development-only fixture capture tool, and safe repository ignore rules before Rust implementation begins.

**Architecture:** A small Python tool captures the current Google Sheets as both actual XLSX exports and formatted cell values, then hashes every fixture into a manifest. Existing XML baselines are copied, not moved or modified. The product application does not depend on this tool or Google credentials.

**Tech Stack:** Python 3.12, existing `gspread==6.2.1`, `google-auth`, `requests`, standard-library `unittest`, SHA-256 manifests.

**Specs:**
- `docs/superpowers/specs/2026-12-01-rust-catalog-app-design.md`
- `docs/roadmap/2026-12-01-rust-migration-plan.md` Stage 0
- `docs/audit/2026-12-01-business-rules-and-parity.md`
- `docs/audit/2026-12-01-baseline-verification.md`
- `docs/audit/2026-12-02-ni-pricebook-inventory-baseline.md`

## Global Constraints

- The user is the acceptance authority for fixtures, manifests, baselines, and intentional differences.
- Do not move, delete, or rewrite the original root XMLs or existing `salida_*`/backup artifacts.
- Do not import anything into Business Manager.
- Do not copy service-account credentials, `client_email`, or private keys into fixtures or manifests.
- NI clean output remains exactly two catalog XML files: `NI-cargaX-master.xml` and `NI-cargaX-sales.xml`.
- NI pricebooks/inventory remain separate optional artifacts; clean covers Sheet products only.
- Empty `ATTR_LIMITE_INVENTARIO` must never produce an invented stock value.
- Existing NI tests must remain green: `python -m unittest discover -s legacy/NI/tests -v`.
- Original Google Sheets must be captured in both XLSX form and the formatted-value form used by current `gspread.get_all_values()` behavior.

## External input required

GT has no local source CSV/XLSX or reproducible baseline. Task 7 is blocked until the user supplies the legacy GT source files or an approved canonical XLSX. Do not fabricate GT fixtures.

## Review Focus

1. **Drive XLSX export may not equal current formatted Sheet values.** Capture both forms and compare tab names plus every cell value; a mismatch is a blocker, not an ignored difference.
2. **Credentials may leak into tracked files.** Manifest tests and a final secret-marker scan must reject credential fields or credential files.
3. **Fixture drift after capture.** Every manifest must contain SHA-256 hashes and a verification command must fail when any byte changes.
4. **Ignore rules may expose credentials or hide fixtures.** Test `git check-ignore -v` for root scratch XML, fixture XML/JSON, generated output, and `service_account.json`.
5. **GT may be silently approximated.** Task 7 remains explicitly blocked until real input exists.

---

## File structure

### Create

- `tools/capture_sheet_fixture.py` — development-only XLSX/formatted-value exporter and manifest writer/verifier.
- `tests/tools/test_capture_sheet_fixture.py` — unit tests using mocked Google/HTTP responses.
- `fixtures/README.md` — fixture policy, GT blocked status, and acceptance instructions.
- `fixtures/ni/source/source.xlsx`, `formatted-values.json`, `manifest.json`
- `fixtures/ni/current-bm/` — copies of the five user-provided NI XMLs.
- `fixtures/ni/current-generated/` — copies of the verified NI raw/merged XMLs.
- `fixtures/hn/source/source.xlsx`, `formatted-values.json`, `manifest.json`
- `fixtures/hn/current-generated/` — copies of verified HN master/sales/pricebooks/inventory/PhonePricingMatrix.
- `fixtures/gt/STATUS.md` — explicit missing-input status until Task 7 can run.

### Modify

- `.gitignore` — replace broad JSON/XML credential rules with targeted rules and allow tracked fixtures.

---

## Task 1: Fixture capture tool

**Files:**
- Create: `tools/capture_sheet_fixture.py`
- Test: `tests/tools/test_capture_sheet_fixture.py`

**Interfaces:**
- Produces: `export_xlsx(sheet_id: str, destination: Path, credentials_path: Path, http: requests.Session, token_provider: Callable[[], str]) -> None`
- Produces: `capture_formatted_values(sheet_id: str, credentials_path: Path) -> dict[str, list[list[str]]]`
- Produces: `write_manifest(destination: Path, country: str, sheet_id: str, formatted_values: dict[str, list[list[str]]], xlsx_path: Path) -> None`
- Produces: `verify_manifest(manifest_path: Path) -> None` — raises `FileNotFoundError`, `ValueError`, or `hashlib` verification failure on mismatch.
- Produces: `compare_xlsx_to_formatted_values(xlsx_path: Path, formatted_values: dict[str, list[list[str]]]) -> list[CellMismatch]` where `CellMismatch` carries sheet, row, column, xlsx value, and formatted value.
- Produces: `write_directory_manifest(directory: Path, manifest_path: Path, country: str, source_path: str, artifact_kind: str) -> None`
- Produces: `verify_directory_manifest(manifest_path: Path) -> None` with the same mismatch behavior as `verify_manifest`.

- [ ] **Step 1: Write failing unit tests**

```python
def test_export_calls_drive_export_with_xlsx_mime():
    # Assert URL contains /export, mimeType is the XLSX MIME type,
    # Authorization is Bearer <token>, and response bytes reach destination.

def test_capture_uses_default_formatted_values():
    # Mock gspread worksheet.get_all_values(); assert it is called with no
    # value_render_option override and returns the exact nested list.

def test_manifest_contains_hash_and_no_credentials():
    # Build a temp XLSX byte file, write manifest, assert schema,
    # country, sheet_id, SHA-256, expected tabs, and absence of
    # private_key/client_email/credentials_path values.

def test_verify_manifest_detects_changed_bytes():
    # Write manifest, mutate one byte, assert verify_manifest raises.
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `.venv/Scripts/python.exe -m unittest discover -s tests/tools -v`

Expected: FAIL with import/file-not-found errors for the new tool.

- [ ] **Step 3: Implement the exporter, formatted-value capture, and manifest functions**

Use Google OAuth default credentials with `https://www.googleapis.com/auth/drive.readonly` for `files/{id}/export`. Export MIME type: `application/vnd.openxmlformats-officedocument.spreadsheetml.sheet`. Use `gspread.service_account(filename=...)` and `worksheet.get_all_values()` without render-option overrides. Manifest schema: `fixture-manifest/v1`. Never serialize credential objects.

- [ ] **Step 4: Run tests to verify they pass**

Run: `.venv/Scripts/python.exe -m unittest discover -s tests/tools -v`

Expected: PASS, all four tests.

- [ ] **Step 5: Commit the tool and tests**

```bash
git add tools/capture_sheet_fixture.py tests/tools/test_capture_sheet_fixture.py
git commit -m "test: add Sheet fixture capture tool"
```

---

## Task 2: Capture NI source fixture

**Files:**
- Create: `fixtures/ni/source/source.xlsx`
- Create: `fixtures/ni/source/formatted-values.json`
- Create: `fixtures/ni/source/manifest.json`

**Interfaces:**
- Consumes: Task 1 functions.
- Produces: NI fixture manifest with sheet ID `1rWHw_0w1R182zzNgyis7ygY5xsGX9bwT1k-mLjALceY`.

- [ ] **Step 1: Export NI XLSX and formatted values**

Run:

```bash
.venv/Scripts/python.exe tools/capture_sheet_fixture.py capture \
  --country NI \
  --sheet-id 1rWHw_0w1R182zzNgyis7ygY5xsGX9bwT1k-mLjALceY \
  --output fixtures/ni/source
```

Expected: `source.xlsx`, `formatted-values.json`, and `manifest.json` created.

- [ ] **Step 2: Verify tabs and cell semantics**

Run:

```bash
.venv/Scripts/python.exe tools/capture_sheet_fixture.py verify fixtures/ni/source/manifest.json
```

Expected: PASS and exactly these tab names present: `BASE EQUIPOS_ACC_EQUIPOS HOGAR`, `PLANES POSTPAGO`, `price_master_claroni`, `CATEGORY_SALES`.

- [ ] **Step 3: Compare XLSX cells against formatted values**

Run the tool's `compare` subcommand for NI.

Expected: every compared cell matches or the command exits nonzero with sheet/row/column evidence. Any mismatch must be fixed or explicitly approved before continuing.

- [ ] **Step 4: Commit NI source fixture**

```bash
git add fixtures/ni/source
git commit -m "test: capture NI source fixture"
```

---

## Task 3: Capture HN source fixture

**Files:**
- Create: `fixtures/hn/source/source.xlsx`
- Create: `fixtures/hn/source/formatted-values.json`
- Create: `fixtures/hn/source/manifest.json`

**Interfaces:**
- Consumes: Task 1 functions.
- Produces: HN fixture manifest with sheet ID `1zk55tfuO-HfSpSIjx_X3RqR_IE5aD8VB0ieYykRb8DA`.

- [ ] **Step 1: Export HN XLSX and formatted values**

Run:

```bash
.venv/Scripts/python.exe tools/capture_sheet_fixture.py capture \
  --country HN \
  --sheet-id 1zk55tfuO-HfSpSIjx_X3RqR_IE5aD8VB0ieYykRb8DA \
  --output fixtures/hn/source
```

Expected: the same three files created.

- [ ] **Step 2: Verify tabs and cell semantics**

Run:

```bash
.venv/Scripts/python.exe tools/capture_sheet_fixture.py verify fixtures/hn/source/manifest.json
```

Expected: PASS and the same four canonical tab names present.

- [ ] **Step 3: Compare XLSX cells against formatted values**

Run the tool's `compare` subcommand for HN.

Expected: every compared cell matches or the command exits nonzero with sheet/row/column evidence.

- [ ] **Step 4: Commit HN source fixture**

```bash
git add fixtures/hn/source
git commit -m "test: capture HN source fixture"
```

---

## Task 4: Freeze current output baselines

**Files:**
- Create: `fixtures/ni/current-bm/` with copies of:
  - `ni-master-1-12-2026.xml`
  - `ni-catalog-1-12-2026.xml`
  - `ni-list-price-1-12-2026.xml`
  - `ni-sale-price-1-12-2026.xml`
  - `ni-inventory-1-12-2026.xml`
- Create: `fixtures/ni/current-generated/` with the four XMLs from `salida_ni/verification-20261201-191345/`
- Create: `fixtures/hn/current-generated/` with HN master/sales/two pricebooks/inventory/PhonePricingMatrix from `salida_hn/verification-20261201-191345/`
- Create: directory manifests for each baseline folder

**Interfaces:**
- Consumes: `write_directory_manifest(...)` and `verify_manifest(...)` from Task 1.
- Produces: immutable baseline directories whose original source files remain in place.

- [ ] **Step 1: Copy, never move, the baseline files**

Use explicit `Copy-Item` commands for the exact files above. Do not copy credentials, logs, caches, or `LEEME.txt`.

- [ ] **Step 2: Write directory manifests**

Each manifest records relative path, byte size, SHA-256, source path, and artifact kind (`bm-export`, `generated-clean`, `generated-merged`, `pricebook`, `inventory`, `custom-object`).

- [ ] **Step 3: Verify all baseline manifests**

Run:

```bash
.venv/Scripts/python.exe tools/capture_sheet_fixture.py verify fixtures/ni/current-bm/manifest.json
.venv/Scripts/python.exe tools/capture_sheet_fixture.py verify fixtures/ni/current-generated/manifest.json
.venv/Scripts/python.exe tools/capture_sheet_fixture.py verify fixtures/hn/current-generated/manifest.json
```

Expected: PASS for all three.

- [ ] **Step 4: Commit frozen output baselines**

```bash
git add fixtures/ni/current-bm fixtures/ni/current-generated fixtures/hn/current-generated
git commit -m "test: freeze NI and HN output baselines"
```

---

## Task 5: Fixture documentation and safe ignore rules

**Files:**
- Create: `fixtures/README.md`
- Create: `fixtures/gt/STATUS.md`
- Modify: `.gitignore`

**Interfaces:**
- Consumes: Tasks 2–4 outputs.
- Produces: documented fixture policy and ignore behavior used by all later tasks.

- [ ] **Step 1: Write fixture documentation**

Document NI/HN source and output directories, manifest verification commands, user acceptance authority, and the exact GT missing-input requirement.

- [ ] **Step 2: Replace broad JSON/XML ignore rules**

Replace global `*.json` and `*.xml` rules with targeted credential and generated-output rules:

```gitignore
# Credentials
service_account.json
**/service_account.json
*credentials*.json
secrets/

# Local scratch inputs
/*.xml

# Generated/local output
salida_hn/
salida_ni/
backup/
legacy/backup-ni/
STAGINGSTORE/
.archify/
.playwright-mcp/
```

Do not ignore `fixtures/**/*.xml` or `fixtures/**/*.json`.

- [ ] **Step 3: Verify ignore behavior**

Run:

```bash
git check-ignore -v ni-master-1-12-2026.xml
git check-ignore -v fixtures/ni/current-bm/ni-master-1-12-2026.xml
git check-ignore -v service_account.json
git status --short
```

Expected: root XML and credential are ignored; fixture XML is not ignored; status contains only intended changes.

- [ ] **Step 4: Commit fixture docs and ignore rules**

```bash
git add .gitignore fixtures/README.md fixtures/gt/STATUS.md
git commit -m "chore: track fixtures without exposing credentials"
```

---

## Task 6: Stage 0 acceptance

**Files:**
- No new files.
- Consumes: Tasks 1–5.

- [ ] **Step 1: Run all tests**

Run:

```bash
.venv/Scripts/python.exe -m unittest discover -s tests/tools -v
.venv/Scripts/python.exe -m unittest discover -s legacy/NI/tests -v
```

Expected: new fixture tests PASS and existing NI suite remains `27/27 OK`.

- [ ] **Step 2: Verify every fixture**

Run verification for all `fixtures/*/manifest.json`.

Expected: all PASS.

- [ ] **Step 3: Scan for credential leakage**

Run a bounded tracked-file scan for `BEGIN PRIVATE KEY`, `private_key`, `client_email`, and `service_account`.

Expected: only documentation placeholders remain; no credential file is tracked.

- [ ] **Step 4: Present evidence for user acceptance**

Provide the manifest list, verification output, test results, ignore-rule evidence, and explicitly state that GT remains blocked.

- [ ] **Step 5: Wait for user acceptance**

Do not begin Stage 2 Rust production code until the user approves the frozen fixtures.

---

## Task 7: GT source acquisition — blocked

**Files:**
- Create after input arrives: `fixtures/gt/legacy-source/*`
- Create after mapping approval: `fixtures/gt/source/source.xlsx`, `formatted-values.json`, `manifest.json`
- Modify: `fixtures/gt/STATUS.md`

**Interfaces:**
- External input: user-supplied legacy GT CSVs or approved canonical XLSX.
- Produces: GT fixture and a user-approved CSV-to-canonical-XLSX mapping.

- [ ] **Step 1: Wait for the user to provide GT source files**

Expected: files land in a user-approved local path. Do not search Google Drive or invent a path.

- [ ] **Step 2: Inventory and hash the provided files**

Record filenames, byte sizes, SHA-256, and expected canonical tabs/columns.

- [ ] **Step 3: Create and approve the mapping**

Map each legacy CSV to the canonical four-tab workbook. Present row/column differences to the user before writing the XLSX.

- [ ] **Step 4: Capture and verify GT fixture**

Run the same capture/verify/compare flow as NI/HN, then obtain user approval.

- [ ] **Step 5: Commit GT fixture**

```bash
git add fixtures/gt
git commit -m "test: capture GT source fixture"
```

---

## Completion gate

Stage 0 is complete only when Tasks 1–6 have observed PASS evidence, the user accepts the NI/HN fixtures, and Task 7 either completes with an approved GT fixture or remains explicitly blocked with no fabricated substitute.
