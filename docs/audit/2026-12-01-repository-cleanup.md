# Non-destructive repository cleanup proposal — 2026-12-01

## Principles

- Do not delete, move, or rewrite current working assets during the audit.
- Preserve source behavior and the ability to reproduce reference outputs.
- Separate source, documentation, controlled fixtures, local staging exports, and generated artifacts.
- Protect credentials with specific rules instead of ignoring every JSON/XML file.
- Apply changes in reviewable steps with tests after each structural change.

## Current hygiene problems

- `*.json` and `*.xml` are globally ignored, which mixes credential protection with reports, backups, fixtures, and future configuration.
- Generated and reference artifacts are spread across `backup/`, `legacy/backup-ni/`, `STAGINGSTORE/`, `salida_hn/`, and `salida_ni/` with inconsistent tracking.
- There is no root README, CI configuration, fixture manifest convention, or consistent artifact ownership.
- Existing documentation mixes immutable business rules, environment-specific instructions, and historical snapshot counts.

## Target classification

| Class | Examples | Version-control policy |
|---|---|---|
| Product source | `core_*.py`, `legacy/HN/*.py`, `legacy/NI/*.py`, future `rust/` | Track |
| Operational docs | `README.md`, `legacy/NI/CONTEXT.md`, `legacy/HN/CONTEXT.md`, `docs/` | Track and review against source |
| Controlled fixtures | Approved XLSX/XML/staging pairs and run manifests | Track selectively after confidentiality/size review |
| Generated outputs | `salida_hn/`, `salida_ni/`, validation reports, temporary run directories | Ignore by directory; never use as source |
| Local staging exports | `backup/`, `legacy/backup-ni/`, `STAGINGSTORE/` | Ignore by default; promote approved snapshots to fixtures explicitly |
| Credentials | `service_account.json`, credential variants, `secrets/` | Always ignore and never copy into fixtures |
| Tool state | `.venv/`, `__pycache__/`, `.playwright-mcp/`, `.archify/` caches | Ignore; retain only intentional analysis deliverables when requested |

## Proposed ignore strategy

Replace global `*.json` and `*.xml` rules with specific credential and generated-directory rules. Exact patterns should be reviewed before application; this is not an instruction to expose current ignored files.

```gitignore
# Python
.venv/
venv/
__pycache__/
*.pyc

# Credentials
service_account.json
**/service_account.json
*credentials*.json
secrets/

# Generated output and tool state
salida_hn/
salida_ni/
.archify/
.playwright-mcp/
.run/

# Local staging exports (approved fixtures live elsewhere)
backup/
legacy/backup-ni/
STAGINGSTORE/
```

Do not add a global JSON/XML ignore again. Do not force-add files that were previously ignored without reviewing their contents and purpose.

## Documentation ownership

| Area | Owner document | Update trigger |
|---|---|---|
| Project entry point | `README.md` | New flow, country, command, or repository structure |
| NI behavior | `legacy/NI/CONTEXT.md` | Input, output, option price, merge, image, or warning changes |
| HN behavior | `legacy/HN/CONTEXT.md` | Any artifact, environment, pricing, or import-order change |
| HN operational guide | `legacy/HN/Guia_carga_HN_staging.docx` | BM procedure or staging/Vlocity policy changes |
| Behavioral baseline | `docs/audit/2026-12-01-business-rules-and-parity.md` | Any approved business-rule or parity change |
| Target design | `docs/superpowers/specs/2026-12-01-rust-catalog-app-design.md` | Approved architecture/product decision |
| Delivery plan | `docs/roadmap/2026-12-01-rust-migration-plan.md` | Stage completion, new evidence, or gate changes |
| Active work | `odd/tasks/project-audit-rust-migration.md` | Requirement/task/log transition |

Historical counts must always name their snapshot. Environment instructions must not be presented as country-invariant business rules.

## Safe application sequence

1. Inventory every file and classify it using the table above.
2. Review ignored files before changing ignore rules; never expose credentials accidentally.
3. Create the fixture manifest convention and record snapshot hashes/environment.
4. Update documentation references before moving any document.
5. Apply ignore changes in a standalone commit and inspect `git status --ignored`.
6. Only then consider moving generated/reference assets, one directory at a time, with explicit approval.
7. Run tests and regenerate reference outputs to prove no behavior changed.
8. Add CI checks only after the required fixtures are available and reproducible.

## Future Rust-era structure

Use the workspace proposed in `docs/superpowers/specs/2026-12-01-rust-catalog-app-design.md`. Do not move legacy Python into an archive until every replacement slice has passed parity and the user approves retirement.

## Non-goals of this proposal

- No blanket deletion of duplicate scripts.
- No repository rewrite or history cleanup.
- No forced normalization of current XML.
- No automatic migration of ignored artifacts into Git.
- No Business Manager import, deployment, or legacy retirement.
