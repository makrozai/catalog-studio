# Stage 5 verification — HN clean bundle parity

Date: 2026-12-03
Plan: `docs/superpowers/plans/2026-12-03-stage5-hn-clean-bundle.md`
Branch: `feat/ni-sheet-staging-merge`
Scope: 5A, 5B, 5C, 5E executed; **5D deferred** (blocked on a fixture, see below).
Ledger: every execution-time ruling is transcribed under "Execution-time rulings" below (the SDD workspace was deleted at stage close, per plan).

## Exit gates (`docs/roadmap/2026-12-01-rust-migration-plan.md:121-142`)

| Gate line | Verdict | Evidence |
| --- | --- | --- |
| 5A — master/sales match the approved HN baseline, including all five shared options and HNL behavior | **this stage** | `hn_master_parity_tests` + `hn_sales_parity_tests` (canonical via `canonicalize`/`compare`, CRLF→LF through `as_repository_text`) and `hn_inspection_tests`; the shared options and HNL are inside the canonical equality, with the reference section cited in code comments (`hn_core_master_sales.py:1058-1084` for the five shared options, `hn_core_cabecera_master_sales.py:26` for HNL) |
| 5B — both pricebooks and inventory match baseline, including price selection, omitted SKUs, allocation, and warnings | **this stage** | `hn_pricebook_tests` (two canonical books + `the_price_selection_and_omitted_skus_follow_the_reference` covering POSPAGO/PLAN fallback, the split branch, and omission of unpriced SKUs per `hn_core_pricebook_inventory.py:32-57`), `hn_inventory_tests` (canonical inventory + fixed-allocation/shape assertions per `:87-97`), `hn_clean_bundle_contract_tests` (the flow's `PRICE_NOT_COVERED`/`INVENTORY_ALLOCATION_ABSENT` warnings on HN, the six-file bundle, the real manifest country/input, and run determinism — added by the post-review correction below) |
| 5C — IDs, fields, omissions, and provisional-source behavior match expected custom objects; Vlocity remains the official source | **this stage** | `hn_phonepricingmatrix_tests` (canonical + `sheet_generated_objects_are_marked_provisional` + NI/HN naming split); **no official-price claim is made for Sheet-generated objects**: every object carries the `PROVISIONAL` comment citing `hn_core_phone_pricing.py:1-9`, no parsed attribute contains an official/oficial claim, and the manifest note repeats the marking |
| 5D — deletion sets, dependency guard, and ordering match expected XML | **deferred: blocked** | no fixture exists; the required inputs are an "Old export + current sales" pair (`docs/audit/2026-12-01-business-rules-and-parity.md:179`) the user must supply, like GT |
| 5E — every country defaults to internal location `/`; optional external mode produces approved outputs with its URL/verification settings; network checks marked unavailable | **this stage** | `NI_RULES.image_external_url == None` + NI parity (internal `<internal-location base-path="/"/>` proven by the NI baseline), `HN_RULES.image_external_url == Some(<staging CDN>)` + HN master parity (external with the same URL in `http-url` and `https-url`, exactly the baseline `HN-cargaX-master.xml:5-8`), `image_check_url` carried in rules but **no test performs network calls** (the clean path only reads its presence to emit `IMAGE_VERIFICATION_UNAVAILABLE`, a Warning, per `hn_core_cabecera_master_sales.py:18`) |

## What shipped

| Task | Commit | Focus | Tests at close |
| --- | --- | --- | --- |
| 1 | `6bd3f92` | `rules.rs`: `Rules`/`NI_RULES`/`HN_RULES`/`rules_for` + moved constants; `&Rules` threaded through master/sales/pricebook/options/generate_clean | 222 |
| 2 | `e135efe` | `image_location` + `bundle_names` builders; artifact names and price-book ids from rules | 225 |
| 3 | `8685fb8` | `hn_inspection_tests.rs`: the HN source inspects clean (only Info `TAB_EXTRA`; no `hn.rs` change) | 226 |
| 4 | `222b0a8` | HN master parity 798 → 0 diffs (bounded writer): pandas duplicate-header mangling (`domain/src/product.rs`), the port of `hn_core_master_sales.py:96-230` image logic (`engine/images.rs`, `engine/mod.rs` — the directory was `ni/` then, renamed in the follow-up batch below), cache fixture promotion, `IMAGE_VERIFICATION_UNAVAILABLE`; plan file landed here | 239 |
| 5 | `52fd5c9` | `hn_sales_parity_tests.rs` passes first run (shared engine + Task 1 constants) | 240 |
| 6 | `d41dc26` | `hn_pricebook_tests.rs`: both books canonical + the price-selection/omission rule test; fixed the by-index sheet read, the POSPAGO/PLAN fallback, and duplicate priced rows | 243 |
| 7 | `aae7ff7` | `hn_inventory_tests.rs` + rules-threaded inventory (`inventory_records`/`build_inventory` take `&Rules`; four new fields keep NI byte-identical) | 245 |
| 8 | `e03c4a5` | `ni/phone_pricing.rs` + `hn_phonepricingmatrix_tests.rs`: canonical parity, per-object provisional marker, manifest note, NI never names the file | 249 |
| 9 | this commit | this report, full battery including `build --release`, push | 249 |

## Rules extraction: why `ni_rules` became `rules.rs`

HN needs the same generation constants NI uses, with different values, and the engine must not hardcode a country (`rules.rs` module doc). The shape:

- **`Rules`** — one struct of the values that truly differ per country (currency, catalog ids, price-book ids/suffixes, inventory profile, image settings, payment term, output prefix, phone-matrix file).
- **`NI_RULES` / `HN_RULES`** — two static instances; NI's values copied from `legacy/NI/ni_core_cabecera_master_sales.py:4-30`, HN's from `legacy/HN/hn_core_cabecera_master_sales.py:2-41` plus the master-script constants.
- **`rules_for(country)`** — the only lookup; unknown countries fall back to NI (only NI and HN generate; GT is gated by `source_available`).
- **Byte-identical tables stay shared**: attribute-prefix groups, `SKIP_ATTRIBUTES`, boolean ids — identical for both countries (`cabecera:43-51`, `hn_core_master_sales.py:638/:711`), so they remain module-level constants instead of per-country fields.
- **Public NI value pins stay**: `LIST_PRICEBOOK_ID`/`SALE_PRICEBOOK_ID`/`INVENTORY_LIST_ID` remain exported as NI value pins for the existing tests; production reads ids from `rules_for` (ledger Task 2).
- Builders that need country behavior take `&Rules`: `build_*`, `image_location`, `bundle_names`, `inventory_records`, `shared_options`, `effective_option_price`, `build_phone_pricing`.

## HN constants table

| Value | Rules field | Reference |
| --- | --- | --- |
| `HN` / `HN_master_catalog` / `HN_catalog_storefront` | `Country::Hn`, `master_catalog`, `sales_catalog` | `hn_core_cabecera_master_sales.py:2-4` |
| `CURRENCY = 'HNL'` | `currency` | `cabecera:26` |
| `PAYMENT_TERM = 18` | `payment_term` | `cabecera:28` |
| `PRECIO_FIJO_OPCION = None` (→ `""` sentinel) | `fixed_option_price` | `cabecera:32` |
| PRLN shared-option price `10.00` | `prln_price` | `hn_core_master_sales.py:1062` |
| `PREFIJO_SALIDA = 'HN-cargaX'` | `output_prefix` | `cabecera:41` |
| `PRICEBOOK_LIST/SALE = 'HNL_list_price'/'HNL_sale_price'` (ids **and** file suffixes) | `pricebook_list`, `pricebook_sale`, `pricebook_list_suffix`, `pricebook_sale_suffix` | `cabecera:35-36`; file `f'{PREFIJO_SALIDA}-pricebook-{id}.xml'` `hn_core_pricebook_inventory.py:77`, calls `:82-83` |
| `INVENTORY_LIST = 'HN_ecomm_inventory'` | `inventory_list` | `cabecera:37` |
| `INVENTARIO_ALLOCATION = 1000` (fixed, ignores the sheet column) | `inventory_allocation = Some("1000")` | `cabecera:39`; unconditional `str(INVENTARIO_ALLOCATION)` `pricebook:95` |
| Minimal inventory shape: `default-instock=false`, `description='HN Inventory List'`, no `use-bundle-inventory-only`/`on-order` header, no `ats`/`on-order`/`turnover` records | `inventory_default_instock`, `inventory_description`, `inventory_full_header`, `inventory_full_record` | `pricebook:87-97` |
| `IMAGE_BASE_PATH = '/'` | `image_base_path` | `cabecera:8` |
| `IMAGE_EXTERNAL_BASE_URL` (staging CDN) | `image_external_url = Some(...)` | `cabecera:13`; baseline `HN-cargaX-master.xml:5-8` |
| `IMAGE_CHECK_BASE_URL` (staging CDN `v1/`) — configuration only | `image_check_url = Some(...)` | `cabecera:19`; never called (5E) |
| `TIPO_FLUJO = 'PCELN'`, matrix file `{prefix}-phonepricingmatrix.xml` | `phone_pricing = Some("phonepricingmatrix")` (+ `TIPO_FLUJO` const in `phone_pricing.rs`) | `hn_core_phone_pricing.py:28`, `:85` |

## Image-settings ruling (5E)

The captured HN baseline master was produced by a run **with** the verification cache, so its per-color image groups reflect verified existence. Ruling: **the baseline is the truth for parity** — `fixtures/hn/HN-imagenes-cache.json` is a byte-identical promotion (65,365 B, SHA-256 `311D089E…58B8D85933`) of the cache from `salida_hn/verification-20261201-191345/`, the run that produced the baseline, so a fresh clone reproduces it (same class as Stage 4A's approved promotion).

Production and clean runs pass `None` for existence, which is the reference's own offline path (`cabecera:18`: with `None` the NI convention is emitted and no color groups are produced), and each HN clean run carries one `IMAGE_VERIFICATION_UNAVAILABLE` Warning instead of attempting network I/O. External vs. internal location follows the rules: HN emits `<external-location>` with the staging URL in both children (baseline-proven), NI emits `<internal-location base-path="/"/>` (NI baseline-proven). A future UI input for the cache is unowned — deferred table below.

## Execution-time rulings (from the SDD ledger)

**Task 1** — threading `&Rules` required passing `&rules::NI_RULES` at existing call sites plus two test-side wrappers (mechanical; no assertion moved — 222/222). `fixed_option_price` stayed `&'static str` with HN's `""` as the None-sentinel (the plan's type note anticipated it), keeping `effective_option_price` semantics byte-identical. `shared_options()` had hardcoded the PRLN price `"60.00"` while `Rules.prln_price` was dead — wired to the field, which is what makes HN's `10.00` reachable (NI still emits 60.00). HN's prefix lists/skip/boolean tables are byte-identical to NI's, so they stay shared; `ATRIBUTOS_LISTA` (dict in HN vs list in NI) was watched and Task 4's canonical parity confirmed membership equivalence.

**Task 2** — `build_inventory`'s list-id threading deferred to Task 7, where the HN inventory parity diff proves the gap. File names needed per-country suffixes (NI `"list"/"sale"`, HN the book id), so `Rules` gained `pricebook_*_suffix` instead of deriving from the BM id. `LIST_PRICEBOOK_ID` etc. stay as public NI value pins; production reads `rules_for`.

**Task 3** — verification task: the HN source inspects clean on the first run, no `hn.rs` change (`CANONICAL_TABS` matches the HN tab names; the three working tabs surface only as Info `TAB_EXTRA`, pinned strictly).

**Task 4** (bounded writer) — existence threads through `add_parent`, never `add_child` (BM rejects images on variants, `hn_core_master_sales.py:1033-1034`). Finding code `IMAGE_VERIFICATION_UNAVAILABLE` (flow `generate`); watch item: an allowed-clean-codes gate would need it. `ImageExistence::from_cache(HashMap)` instead of deriving Deserialize (application has no serde). Pandas-style mangled-name collision bump (`[A, A, A.1] → A, A.1, A.1.1`) implemented beyond the basic `.1/.2` rule (probe: HN dups are `LIST_PRICE`×2, `OFFER_PRICE`×2, `attr_conf_modalidad`×2 in PLANES; NI only `LIST_PRICE`×2). Fixture promotion of the verification cache (above). Scope: the cache reaches generation only as `Option<&ImageExistence>`; production passes `None` and HN runs get the unavailable warning; a future UI cache input is unowned. Notes: 25 pre-existing `ROW_DUPLICATE_ITEM` warnings in the HN sheet (data, unasserted); the writer's finding test was written after its implementation and proved load-bearing by revert-check.

**Task 5** — verification task: sales parity passed first run; no HN-specific sales changes beyond Task 1's constants.

**Task 6** — the parity diff exposed the artifact phase reading `workbook.sheets[0]/[1]` **by index** (an empty-sheet bug for HN, which carries three working tabs first); fixed with the shared `ni::sheet(name)` helper used by `generate_clean`. `price_pair`'s POSPAGO/PLAN branches violated both the reference (`precio = oferta or lista` fallback + positivity, `pricebook:37-46`) and audit line 110 — fixed with `single_pair`/`positive` (the audit's summary line 108 simplifies; the reference decides per Global Constraints). `priced_products` kept duplicate `ITEM_CODE`s (103 tables vs 79) — fixed with first-wins, the `dedup_by`/`sin_duplicados` rule.

**Task 7** — TDD deviation recorded honestly: the inventory implementation was written before its test (shape derived from the baseline and `pricebook:87-97`), so no file-missing RED; the parity assertions are the proof and are not tautological (NI's full shape provably cannot satisfy HN's minimal baseline). `inventory_records` gained the same first-wins dedup (the list carried the same 24 duplicate rows). Inventory threading landed as planned with four new Rules fields; call sites: `generate_clean`, `artifact_merge_tests`, `ni_inventory_tests` (test-side wrappers). HN's `inventory_allocation Some("1000")` seeds every priced record and ignores `ATTR_LIMITE_INVENTARIO` (mirrors `pricebook:95`); NI keeps the sheet-driven never-invent policy.

**Task 8** — the provisional marking is a per-object XML **comment** injected after serialization plus a manifest note, not an XmlNode change (canonicalize drops comments, `xml_canonical.rs:95`, so parity is unaffected). `num()` ports `_num` (`phone_pricing:31-41`) faithfully including the both-marks-strips-commas rule (`:37`) — a unit test first expected Spanish-format parsing and failed; the reference itself parses `1.733,99` as `1.73399`, so the test now documents the reference's behavior. `cargo_plan` mirrors `df_products_options` = planes deduped first-wins **then** filtered to `PLAN` rows (order matters); empty ids are skipped as the pandas NaN mapping. Emission is gated on `rules.phone_pricing` inside `Artifacts::Enabled`: NI stays at exactly 3 artifacts, HN gains the 4th.

**Pre-flight** — two plan gaps fixed before Task 1 (Task 2's missing `rules.rs` in Modify; Task 1's missing `options.rs`/`attributes.rs`/`option_tests.rs`).

## Deferred, blocked, and known pre-existing items

| Item | State |
| --- | --- |
| 5D — sales deletion sets/guard/ordering | **Blocked**: needs an "Old export + current sales" pair (`business-rules-and-parity.md:179`) from the user; no fixture exists |
| UI input for the image-verification cache | Unowned: production passes `None` (offline convention) until a cache input exists |
| `ni/` module naming | Debt: the directory hosts the shared engine plus HN-only generators (`phone_pricing.rs` kept beside the shared engine — a `hn/` directory is not warranted for one file); rename deferred |
| `IMAGE_VERIFICATION_UNAVAILABLE` vs `ALLOWED_CLEAN_CODES` | Watch: HN-only today; an allowed-codes gate would need it |
| 25 × `ROW_DUPLICATE_ITEM` warnings on the HN sheet | Pre-existing data, unasserted, unrelated to this stage |
| Stage 4B deferred minors (`merge_manual_tests` guard-order pin; rejected-brand re-proposal) | Carried from Stage 4B's report, unchanged here |
| Verifier advisories from the Stage 5 review (deferred, none blocking): (a) `product.rs`, `ni/images.rs`, `ni/mod.rs` changed outside the plan's per-task Files lists — the work is ledgered under the Task 4/6 rulings; (b) HN runs carry NI-policy wording — the `inventory-allocation=absent-when-sheet-empty` manifest note and the `INVENTORY_ALLOCATION_ABSENT` remediation describe NI's sheet-driven policy on a country that always seeds 1000; (c) `ni_master_parity_tests.rs`'s `None`-arg edit is the one mechanical NI-test edit no ledger ruling names | Deferred with this report; each is a candidate for a follow-up task |

## Verification (exact commands and results)

Run from the repository root:

```text
cargo fmt  --manifest-path rust/Cargo.toml --check                     → exit 0
cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings → exit 0
cargo test  --manifest-path rust/Cargo.toml --workspace                 → exit 0 — 249 passed, 0 failed, 2 ignored
cargo build --manifest-path rust/Cargo.toml --release                   → exit 0
```

The 2 ignored tests are the pre-existing template-roundtrip manual helpers. Every NI suite is green unchanged — the differential proof for "NI must not move": six NI test files received only mechanical edits across Tasks 1-9 (threading `&rules::NI_RULES`/`None` arguments, test-side wrappers, import paths) with every assertion byte-identical, as diff-verified and ledgered; no NI assertion was removed or changed and no NI test failed. Parity compares canonical forms (`canonicalize`/`compare`) with baselines read through `as_repository_text` (CRLF→LF); byte equality is never used for fixtures. No test performs network calls.

## Post-verification correction (independent review of `5e18fbb..d11f96b`)

An independent verifier reviewed the whole stage against this report, the plan, and the ledger. Gate verdicts: **5A/5C/5E met, 5D deferred-blocked (block confirmed real), 5B met with one sub-item unmet.** Two blockers were corrected in one wave:

1. **Documentation (this file)**: the sentence "no NI test was edited" was false — six NI test files were edited mechanically (above). Corrected to the diff-verified truth.
2. **Spec sub-item (5B warnings)**: the plan's gate evidence claims warning assertions for HN, but none existed. Added `hn_clean_bundle_contract_tests` (`PRICE_NOT_COVERED` + `INVENTORY_ALLOCATION_ABSENT` on the enabled HN run, the six-file bundle set, the real manifest country/input, byte-identical repeat runs) and the verifier's second returned probe, `a_mangled_name_collision_bumps_the_suffix_like_pandas`, pinning the Task 4 mangled-name ruling.

The verifier's advisories are recorded in the deferred table above. Final battery after the correction: `fmt` 0, `clippy` 0, `test --workspace` 253 passed / 0 failed / 2 ignored, `build --release` 0.

## Post-stage follow-up batch (user: "todos continua")

Every deferred item that has its inputs was executed in one batch after the stage closed; 5D stays blocked.

| Deferred item | Outcome |
| --- | --- |
| (a) Files changed outside the plan's Files lists | Recorded: the Task 4 row above now names `domain/src/product.rs`, `engine/images.rs`, `engine/mod.rs` (the directory was `ni/` then, renamed below) |
| (b) HN runs carried NI-policy wording | **Fixed** (`2e62448`): the `inventory-allocation=absent-when-sheet-empty` note and the `INVENTORY_ALLOCATION_ABSENT` finding gate on `rules.inventory_allocation.is_none()` — NI unchanged (its `ni_artifact_tests:94-97` pin stays green), HN clean |
| (c) `ni_master_parity_tests`' `None`-arg edit unnamed | **Recorded**: explanatory comment at the edit site |
| `IMAGE_VERIFICATION_UNAVAILABLE` had no HN allowed-codes gate | **Closed** (`2e62448`): `hn_clean_bundle_contract_tests` pins the exact HN finding multiset (`ROW_DUPLICATE_ITEM`×25 + `IMAGE_VERIFICATION_UNAVAILABLE`×1 + `PRICE_NOT_COVERED`×1, no other codes) |
| 25 × `ROW_DUPLICATE_ITEM` unasserted | **Pinned** (`2e62448`) in the same gate, documented as pre-existing sheet data; fixtures untouched |
| Stage 4B minor: guard-before-read unpinned | **Pinned** (`a7fd130`): `merge_manual_reads_nothing_while_any_decision_is_pending` — a counting `XmlReader` spy proves the `UNRESOLVED` guard fires before the first read |
| Stage 4B minor: rejected brand assignment re-proposed in step 5 | **Reproduced and fixed** (`ac0d8ee`): with real fixtures, rejecting a brand key made `merge_sales_decided` ask the identical key twice (8+ keys: `apple`, `honor`, `motorola`, `samsung`…) because rejected keys never enter the applied set and step 5 (`ni/merge.rs:476`) re-reaches them; an asked-set in `agregar` stops the re-proposal (output-neutral; preview identity tests unchanged) |
| UI cache input unowned | **Shipped** (`7a64bc7`): optional `selected_image_cache` field + `select-image-cache()` in the generate view → `catalog_infrastructure::read_image_cache` (existing `serde_json` dependency, no Cargo.toml change) → `run_with(..., Option<&ImageExistence>)`. Empty field = byte-identical offline default; unreadable file = `None` + an `image-cache=unreadable-fallback-none` note; a supplied cache carries the verified groups and clears `IMAGE_VERIFICATION_UNAVAILABLE` (5E coherence) |
| `ni/` module naming debt | **Renamed** (`3a7dbd4`): `crates/application/src/ni/` → `engine/` — 14 files moved with `git mv`, all paths updated; test count unchanged (261), proving a pure refactor |
| 5D sales deletion | **Still blocked**: requires the "Old export + current sales" pair (`business-rules-and-parity.md:179`) from the user; no fixture fabricated |

Batch battery: `fmt` 0, `clippy` 0, `test --workspace` **261 passed / 0 failed / 2 ignored**, `build --release` 0. The batch's commits are `2e62448`, `ac0d8ee`, `a7fd130`, `7a64bc7`, `3a7dbd4`, plus this document's closing commit.
