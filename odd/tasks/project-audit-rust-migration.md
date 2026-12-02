# Project audit and Rust migration

Objective: audit and document the current project, align specs with observed behavior, and design a staged all-Rust, multi-country desktop application without losing current XML behavior.
Branch: feat/ni-sheet-staging-merge | Baseline: 9ebb65f | Delivery: ask-on-risk | Verification: source-backed structural review, documentation readback, and per-stage Python/Rust XML parity gates.
Work-unit evidence: f7fba22 holds the complete T1-T8 audit, business-rule inventory, native design, roadmap, cleanup proposal, baseline report, and requirement verification.

## Specs

S1. Perform a complete project audit and documentation pass: "ok ahora necesito que hagas una auditoria completa de este proyecto. porque tenemos creo mucha logica regada y desperdicieda tambien no esta limpio el repositorio. quiero que documentes todo completamente.estemos alineado con specs."

S2. Produce an improvement plan for project organization, documentation, and future work: "y en base a tu auditoria a que hacer un plan de mejora del proyecto, orden, doc, trabajo, a futuro incluiremos mas paises asi que debemos estar adaptados a eso."

S3. Target an application that supports the existing countries and their required outputs: "el objetivo, crear una interfaz en rust, como un app en donde primero eligamos el pais que queremos trabajar, ni gt hn, por ahora pon los paises que ya trabajamos."

Approved GT approach: "con respecto a GT copiemos la misma logica que tenemos para los demas paises pero con configuracion que sea coherente para GT". Use the common generation/validation/merge engine with a GT country adapter and coherent GT catalog, currency, option, category, and output configuration; do not copy the broken legacy FOLDER behavior.

S4. Provide local document input, processing visibility, useful validation, output delivery, and a catalog validation UI: "nos permita primero introducir el sheet el enlace o si es posible en documento que seria mejor, y que genere los xml necesarios. que me diga en la interfaz la informacion encesaria como errores que tiene el sheet que datos faltan, que se vea que carga el archivo correcto y que se esta procesando. al finalizar que entregue los xml y que me diga si hay algunos errores que sucedan. tambien quisiera ver en ui el xml que genero pero ordenado tipo el producto con sus valores, ver el catalogo para validar mas que todo la data."

Approved validation gate: "deberia generar todo como ahora, sin embargo debemos agregar una etapa intermedia en la cual motremos al usuario los errores que existen, falta de informacion capas a ciertos productos o categorias, data faltante o mal puesta en el excel y darle la opcion de cancelar el proceso de generado para que lo vuelva a subir corregido o generar de todas formas". Inspection does not generate XML; the user can cancel to correct/reupload or explicitly continue with current output behavior.

Explicit NI output contract: each selected flow produces exactly two importable XML files with current structure/semantics. Clean generation returns `NI-cargaX-master.xml` and `NI-cargaX-sales.xml`; merge returns `NI-<fecha>-master.xml` and `NI-<fecha>-sales.xml`. Running both creates two separate bundles, not a four-XML delivery. Validation/run/merge-decision reports are auxiliary non-XML artifacts and are not BM imports. No NI pricebook or inventory XML is added.

S5. Research an existing UI library/design system and visual direction: "quiero que en ui uses un design system como este https://ui.eindev.ir/ o parecido." and "me gustaria una elegante limpia minimalista y sobre todo moderna con animaciones que se vea fluido"; later clarified as "a ui primero busca una libreria o design system que podamos usar similar o mejor para el tipo de interfaz que quiero. asi no reaces todo."

Approved native UI and branding: "prefiero nativo, hagamoslo asi nativo usemos material design si es posible. componentes modernos. y utilicemos mi logo en el app y mi paleta de colores de mi marca \"C:\\Users\\marco\\OneDrive\\Pictures\\makrozai - marca\" tiene que ser modo noche. esa es la ruta entrevistame si es necesario". Use native Slint + Material Design, dark mode, the user's logo, and the verified brand palette #fffaca, #eb99ff, #b342e8, #5e1d89, #250d3a.

Approved typography: Outfit for headings/brand, Work Sans for UI/body/tables, and JetBrains Mono only for technical IDs and XML. Initial scale: Outfit SemiBold 28-32px main titles, Outfit Medium 20-24px section titles, Work Sans Regular 16px body, Work Sans Medium 14px buttons/labels, Work Sans Regular 14px dense tables, JetBrains Mono Regular 13-14px technical content. Bundle the fonts and their SIL OFL licenses with the app.

S6. Keep raw generation and staging merge as separate flows for every country: "en ni hiciste primero la carga normal de xml en un sheet y luego hiciste el merge con la data de staging que te mande, estos son flujos aparte. y quiero que se queden aparte si es posible"; expanded to "para todos los paises, una opcion para generar limpio y en base a eso otra opcion para subir data de staging y que haga el merge con la data de staging. en la ui debe notificar que fusionara tipo para aprobar o denegar merges manualmente o todo".

Provide clean generation for NI/GT/HN and a separate staging-upload/merge flow. Before writing merged XML, show what will be merged and support manual/global approval or rejection. Approving all changes must preserve current merge output behavior; manual decisions are an intentional user-controlled variant and must be represented in the output/report contract.

Approved review granularity: "ambos". Support entity-level review (product/category) with old/new values and nested attribute-level review. Entity actions apply to child attributes, with explicit per-attribute overrides, global actions, and pending/approved/rejected counters. Final confirmation must expose any unresolved changes rather than silently applying them.

S7. Use Rust for the whole new application, including UI, and verify each migration stage without changing current business behavior: "todo rust es mejor" and "quiero que cada etapa evalues y compares para que quede funcional correctamente. ya que el producto actual funciona y las salidas de xml deben sercomo estan ahora. al logica de negocio no se debe perder."

S8. Simplify normal input to a local workbook without Google credentials, and retain the approved separated/staged comparison approach: "para el nuevo proyecto solo sera importante subir el archivo sheet no? dem anera local, ya no generar keys de google o cosas asi. esto para simplificar el proceso., lo que recomiendas de separado comparacion etc todo si esta bien como dices"

S9. Extend NI with separate pricebook/inventory artifacts while preserving the two-file catalog contract: "solo debemos generar segun el sheet, y solo en el caso del merge incluir los nuevos que se encuentren. si aprobado" and "actualizar sus valores con el sheet". Clean NI pricebooks/inventory cover only Sheet products; merge updates existing values, adds new Sheet products, and preserves baseline-only products. Master and sales remain unchanged.

Approved GT unification and downloadable templates: "si unifiquemos, deberia ser igual que en hn y ni, que creo que usan ambos el mismo formato gt deberia hacer lo mismo. mantengamos uniformidad y tambien desde el app permitamos descargar una plantilla con data falsa pero ok para poder tomarlo de ejemplo y hacer que mi cliente la llene". GT adopts the same canonical four-tab XLSX format used by HN/NI; verified shared tab names are BASE EQUIPOS_ACC_EQUIPOS HOGAR, PLANES POSTPAGO, price_master_claroni, CATEGORY_SALES. Offer a downloadable per-country template containing synthetic valid data that passes inspection and demonstrates the canonical format; preserve documented country-specific columns/rules.

Assumptions explicitly marked by the parent (not user requirements): the audit/documentation/plan is authorized now, but application implementation is not; repository cleanup is documented rather than executed; no country, file-format, severity-policy, packaging, or UI toolkit decision is final unless recorded as approved.

## Tasks

T1 | S1-S8 | initial delegated explorer + inline validation | DONE | Mapped all country flows, exact NI/HN diffs, current business rules, validation/docs/test gaps, working assets, output baselines, and missing fixtures; material claims were checked against source or bounded read-only summaries.
T2 | S1-S6 | inline | DONE | Delivered docs/audit/2026-12-01-current-state.md and docs/audit/2026-12-01-business-rules-and-parity.md; both were read back structurally and include evidence, parity rules, and blind spots.
T3 | S4-S5,S7 | inline primary-source research | DONE | User selected native Slint + Material Design with dark branded UI; official component/theme sources and brand assets were inspected. A future implementation spike must still verify catalog virtualization, file selection, animations, packaging, and version compatibility.
T4 | S2-S8 | inline interview | DONE | Approved native Slint Material, dark brand theme, typography, local unified XLSX/templates, validation gate, clean/merge flows for all countries, and two-level merge review. Platform packaging is a builder assumption to validate later, not a user promise.
T5 | S1-S8 | inline | DONE | Delivered docs/superpowers/specs/2026-12-01-rust-catalog-app-design.md and docs/roadmap/2026-12-01-rust-migration-plan.md after builder check and all six follow-up decisions; final user approval remains a separate gate.
T6 | S1-S2,S6-S8 | inline | DONE | Added root README, aligned NI/HN/current historical docs, delivered docs/audit/2026-12-01-repository-cleanup.md, and updated the NI historical spec with the PRLN 60 baseline; no assets deleted or moved.
T7 | S1-S8 | inline verification | DONE | docs/audit/2026-12-01-delivery-verification.md records a verdict per S#, 27/27 tests, baseline comparisons, 9 Markdown files with 0 broken links, and all pending checks. Design is ready to present for user approval.
T8 | S7 | inline baseline generation | DONE | Generated HN/NI verification outputs; NI four XML files are byte-identical to the previous build, HN all artifacts except sales are byte-identical, and HN sales differs only by three removed categories with identical 228 assignments. Report: docs/audit/2026-12-01-baseline-verification.md; NI tests 27/27 passed.
T9 | S9 | inline | DONE | Delivered docs/audit/2026-12-02-ni-pricebook-inventory-baseline.md, updated design/roadmap/business rules, and recorded approved stock behavior: no invented clean stock, merge preserves baseline allocation until Sheet provides a value.
T10 | Stage 0 | inline planning | DONE | Wrote and self-reviewed docs/superpowers/plans/2026-12-02-stage0-ni-hn-fixtures.md with fixture capture, manifests, ignore rules, acceptance, and blocked GT acquisition.
T11 | Stage 1 | inline planning | DONE | Wrote and self-reviewed docs/superpowers/plans/2026-12-02-stage1-slint-material-spike.md with pinned toolchain/template/assets, state/catalog/merge tests, motion, and Windows acceptance.
T12 | S1-S9 | user review gate | DONE | User approved native inline execution from the beginning of the plans; no subagent implementation path selected.
T13 | Stage 0 | inline execution | DONE | Tasks 1-6 verified and accepted by user: 12/12 fixture-tool tests, 27/27 existing NI tests, 5 valid manifests, 0 tracked credential files. Task 7 GT remains explicitly blocked with no fabricated substitute, as recorded in fixtures/gt/STATUS.md.
T14 | Stage 1 | inline execution | DONE | Executed all 7 spike tasks with TDD, SDD ledger and per-task commits (6f94414..c2b87ef): 21/21 tests plus cargo check, fmt, clippy -D warnings and release build green; Windows process smoke test and UI Automation checks pass; SPIKE-REPORT.md written with versions, commands, screenshots, licenses and blockers.
T15 | Stage 1 | user review gate | DONE | User accepted spikes/slint-material-20261202/SPIKE-REPORT.md verbatim ("si aceptado"). Stage 2 production work is now open; the Slint license already decided at L12 (Royalty-free 2.0 with an accessible AboutSlint screen) is satisfied by the spike About panel.
T16 | Stage 2 | inline planning | DONE | Wrote and self-reviewed docs/superpowers/plans/2026-12-02-stage2-rust-foundation.md: 7 TDD tasks covering the rust/ workspace, calamine reading pinned to the accepted fixture headers, country specs, inspection state machine, run directories, NI/HN templates, and canonical XML comparison.
T17 | Stage 2 | inline execution | DONE | Executed all 7 Stage 2 tasks inline with TDD and per-task commits (ceabd72..724ac47): 27 passing tests plus 2 ignored maintenance tests, fmt/clippy -D warnings/release green, zero-mismatch cell-by-cell parity of the NI fixture against gspread formatted values, NI/HN templates verified opening in Excel without repair, and docs/audit/2026-12-02-stage2-verification.md recording every exit-gate verdict.
T18 | Stage 3 | planning | DONE | Wrote and self-reviewed docs/superpowers/plans/2026-12-02-stage3a-ni-clean-catalog.md (9 TDD tasks) after a read-only explorer mapped the NI Python pipeline. Stage 3 was split: this plan covers roadmap work items 1-3 and exit-gate lines 1, 3, 4, 5, 6; Stage 3B (NI price books/inventory plus the clean-result UI) covers work items 4-6 and exit-gate line 2.
T19 | Stage 3A | user review gate | DONE | User approved the Stage 3A plan verbatim ("si ejecuta").
T20 | Stage 3A | inline execution | DONE | All 9 tasks executed inline with RED/GREEN and per-task commits ceabd72..dcd5e42. NI master and sales are canonically identical to the approved baselines (174 products, 14,056 custom attributes); 85 tests pass with fmt, clippy -D warnings and release build green; exit-gate verdicts recorded in docs/audit/2026-12-02-stage3a-ni-clean-verification.md.
T21 | Stage 3B | planning | PENDING | NI price books/inventory plus the clean-result UI (roadmap Stage 3 work items 4-6 and exit-gate line 2); not started.
T22 | Stage 4 | planning | PENDING | NI staging merge and the two-level merge review; not started.

## Log

L1 (2026-12-01, original audit request verbatim): "ok ahora necesito que hagas una auditoria completa de este proyecto. porque tenemos creo mucha logica regada y desperdicieda tambien no esta limpio el repositorio. quiero que documentes todo completamente.estemos alineado con specs. y en base a tu auditoria a que hacer un plan de mejora del proyecto, orden, doc, trabajo, a futuro incluiremos mas paises asi que debemos estar adaptados a eso. el objetivo, crear una interfaz en rust, como un app en donde primero eligamos el pais que queremos trabajar, ni gt hn, por ahora pon los paises que ya trabajamos. y nos permita primero introducir el sheet el enlace o si es posible en documento que seria mejor, y que genere los xml necesarios. que me diga en la interfaz la informacion encesaria como errores que tiene el sheet que datos faltan, que se vea que carga el archivo correcto y que se esta procesando. al finalizar que entregue los xml y que me diga si hay algunos errores que sucedan. tambien quisiera ver en ui el xml que genero pero ordenado tipo el producto con sus valores, ver el catalogo para validar mas que todo la data. quiero que en ui uses un design system como este https://ui.eindev.ir/ o parecido. si es posible entrevistame, en el caso de la ui es un ejemploi pero me gustaria una elegante limpia minimalista y sobre todo moderna con animaciones que se vea fluido"

L2 (2026-12-01, flow correction verbatim): "algo importante, en ni hiciste primero la carga normal de xml en un sheet y luego hiciste el merge con la data de staging que te mande, estos son flujos aparte. y quiero que se queden aparte si es posible"

L3 (2026-12-01, research/checkpoint request verbatim): "investiga y recomiendame cual es lo mejor, creo que lo mas limpio seria reescribir todo. antes que nada recuerda hacer commit de lo actual para tenerlo guardado"

L4 (2026-12-01, all-Rust/local-workbook decision verbatim): "todo rust es mejor, sin embargo a ui primero busca una libreria o design system que podamos usar similar o mejor para el tipo de interfaz que quiero. asi no reaces todo. quiero que cada etapa evalues y compares para que quede funcional correctamente. ya que el producto actual funciona y las salidas de xml deben sercomo estan ahora. al logica de negocio no se debe perder. pregunta: para el nuevo proyecto solo sera importante subir el archivo sheet no? dem anera local, ya no generar keys de google o cosas asi. esto para simplificar el proceso., lo que recomiendas de separado comparacion etc todo si esta bien como dices"

Evidence: checkpoint commit 9ebb65f preserves the pre-audit source/docs state; generated backups/output artifacts were not committed. Initial architecture exploration found independent NI raw/merge capabilities coupled only by the convenience runner, warning-only validation with successful exits, duplicated NI/HN generator structure, only 27 NI merge/runner-selection tests, stale documentation, and a suspected undefined GT FOLDER variable. These claims require parent spot checks before the final audit.

Decision: the user selected all Rust including UI after evaluating the earlier Rust-core/React alternative. Local XLSX is the normal input and requires no Google keys; exact workbook value/format parity remains a migration risk to test, not an assumption of equivalence.

L5 (2026-12-01, validation-gate decision verbatim): "deberia generar todo como ahora, sin embargo debemos agregar una etapa intermedia en la cual motremos al usuario los errores que existen, falta de informacion capas a ciertos productos o categorias, data faltante o mal puesta en el excel y darle la opcion de cancelar el proceso de generado para que lo vuelva a subir corregido o generar de todas formas"

Decision: add a non-generating inspection/confirmation stage before XML generation. Show workbook, product, category, missing-data, and malformed-data findings; offer cancel-to-correct/reupload and generate-anyway actions. Generation after confirmation preserves current output behavior.

Evidence limitation: the delegated business-rule deep-dive and Rust UI research both returned provider monthly-usage-limit errors. No findings from those failed runs are claimed; the parent continues with bounded direct source reads and official documentation.

UI research evidence (proposal, not yet user-approved): Dioxus + Dioxus Components is the closest all-Rust fit to the shadcn/EinUI direction. Official sources document Rust RSX with HTML/CSS/Tailwind, first-party shadcn/Radix-style primitives, accessible components (sidebar, tabs, dialogs, toast, progress, skeleton), VirtualList for large catalogs, native file dialogs through rfd, and MIT/Apache licensing. Dioxus Motion provides spring/tween animations. Desktop uses Wry/Tao WebView on Windows/macOS/Linux; this is not a native non-WebView renderer. Slint + Material is the fallback if native non-WebView UI is preferred: it has Material components, animated properties and virtualized ListView, but its visual component model is farther from EinUI and its proprietary/GPL licensing options require explicit review. egui and iced offer no comparably complete ready-made design system for this brief. Sources: https://github.com/DioxusLabs/dioxus, https://github.com/DioxusLabs/dioxus-components, https://dioxuslabs.github.io/dioxus-components/, https://slint.dev/, https://material.slint.dev/, https://slint.dev/pricing.html.

L6 (2026-12-01, native UI/branding decision verbatim): "prefiero nativo, hagamoslo asi nativo usemos material design si es posible. componentes modernos. y utilicemos mi logo en el app y mi paleta de colores de mi marca \"C:\\Users\\marco\\OneDrive\\Pictures\\makrozai - marca\" tiene que ser modo noche. esa es la ruta entrevistame si es necesario"

Decision: native Slint + Material Design, not Dioxus/WebView. Slint Material 1.1 requires Slint 1.18+ and provides MaterialSchemes light/dark plus a configurable MaterialPalette. Brand assets were inspected read-only. Palette from the supplied image: #fffaca, #eb99ff, #b342e8, #5e1d89, #250d3a. Preferred vector logo candidate: Recurso 14.svg (#b342e8 on transparency); 6.png is the corresponding raster-on-dark alternative.

Accessibility evidence: on #250d3a, #fffaca has 16.52:1 contrast and #eb99ff has 8.80:1. #b342e8 on #250d3a is 4.06:1, and white on #b342e8 is 4.32:1, so those combinations must not be used for normal-size text requiring 4.5:1. Proposed primary action: #eb99ff background with #250d3a text (8.80:1). #5e1d89 is a subtle surface/accent, not body text on the base. Error/warning/success semantics remain separate from brand colors.

L7 (2026-12-01, typography approval verbatim): "si". Context: the user approved the immediately preceding proposal of Outfit for headings, Work Sans for UI/body, and JetBrains Mono only for IDs/XML, including the proposed scale and bundled OFL licenses.

L8 (2026-12-01, GT workbook unification and template decision verbatim): "si unifiquemos, deberia ser igual que en hn y ni, que creo que usan ambos el mismo formato gt deberia hacer lo mismo. mantengamos uniformidad y tambien desde el app permitamos descargar una plantilla con data falsa pero ok para poder tomarlo de ejemplo y hacer que mi cliente la llene"

Decision: unify GT into the same canonical four-tab XLSX input model as HN/NI. Verified the four tab names match; HN uses positions 3-6 and NI 0-3, so tab name—not position—is the contract. The app will offer a downloadable per-country synthetic valid template. The full column-level schema and genuine country-specific rules remain audit work, not assumptions of complete schema identity.

L9 (2026-12-01, staging merge scope/review decision verbatim): "para todos los paises, una opcion para generar limpio y en base a eso otra opcion para subir data de staging y que haga el merge con la data de staging. en la ui debe notificar que fusionara tipo para aprobar o denegar merges manualmente o todo"

Decision: clean generation and staging merge are explicit separate options for NI, GT, and HN. The merge UI presents a preview and supports individual/global approval or rejection before writing final XML. Approve-all must reproduce current merge behavior; manual selections need a traceable decision report and intentional output variant.

L10 (2026-12-01, merge review granularity decision verbatim): "ambos". Context: the user approved review at both entity level (product/category) and nested attribute level. Entity actions apply to children with per-attribute overrides, global actions, and visible pending/approved/rejected counters.

Audit evidence: NI/HN master files are both 1,100 lines and differ only in PRLN price; category files differ only in NI full-path validation/warnings and small normalization. Archify analyzed 14 Python files with no parse errors and six findings; add_custom_attributes has cyclomatic complexity 49 in GT/HN/NI. Existing tests: 27/27 passing, all NI merge/backup selection. No local XLSX/XLSM/XLS/CSV fixtures or GT baseline XML were found. Current output summaries: NI raw/final master 174 products, raw sales 24 categories/331 assignments, merged sales 31/461; HN master 155 products, sales 32/228, each pricebook 79, inventory 79, PhonePricingMatrix 6. HN DOCX guide was extracted read-only with ZIP/XML because pandoc is unavailable; its historical counts represent another snapshot and must not be treated as current baseline.

Builder check (fresh gentle-ai-explore, completed): five user decisions remain before design approval: authoritative fixture/parity approval ownership, Slint licensing/distribution, release granularity, HN auxiliary-operation scope/ownership, and supported/editable environment presets. No builder implementation should start until these are resolved and the design is approved.

L11 (2026-12-01, parity acceptance-owner decision verbatim): "yo". Context: after clarifying that reference fixtures include input, settings, and expected XML, the user confirmed they have final authority to approve reference snapshots, baselines, and intentional differences. The agent prepares evidence and comparisons; the user approves them.

L12 (2026-12-01, license approval and platform question verbatim): "aprobado. el planm incluye tener un app para windows solamente o podemos exportarlo tambien para mac?"

Decision: use Slint Royalty-free 2.0 with an accessible AboutSlint screen/notices. Initial delivery targets are Windows and macOS. Validation starts on Windows; macOS requires its own build, signing/notarization, and runtime evidence on macOS or a macOS CI runner. Linux is not an initial target.

L13 (2026-12-01, vertical releases and baseline-test authorization verbatim): "ok si haz las pruebas tu, actualmente ya sabes el enlace de hn y ni que hicimos las cargas anteriormente, usalas para comprobar y generar los xml correctos"

Decision: independent vertical-slice releases are approved after their parity gates. The user authorized current-baseline generation/testing using the existing HN and NI Sheets. This does not authorize Rust scaffolding or BM import; HN auxiliary-product scope and environment presets remain design questions.

Baseline verification evidence: HN outputs in salida_hn/verification-20261201-191345 and NI outputs in salida_ni/verification-20261201-191345. NI raw/merged XML are byte-identical to salida_ni/2026-12-01. HN master, both pricebooks, inventory, and PhonePricingMatrix are byte-identical to previous artifacts. HN sales only removes claro-hogar-doble, claro-hogar-triple, and internet-fijo-inalambrico from the previous tree; all 228 assignments and all other content are identical. PRLN verified at 60.00 NIO for NI and 10.00 HNL for HN. Full evidence: docs/audit/2026-12-01-baseline-verification.md.

L14 (2026-12-01, HN auxiliary approval and deletion-scope question verbatim): "si, en cuanto a eliminacion se puede hacer tambien para todos los paises?"

Decision: include optional provisional PhonePricingMatrix and separate guarded sales-deletion generation in the initial app. Generalize sales deletion (categories and assignments) to NI/GT/HN with per-country fixtures and dependency checks. It remains outside clean bundles, requires explicit confirmation, never imports/deletes in BM, and does not include master-product deletion.

L15 (2026-12-01, environment-agnostic requirement verbatim): "no, el app solo debe generar los xml limpios y cuando quiera mergear se mergeara con los archivos que yo le pase, esos archivos son independientes a develop staging o produccion, ya que el formato en cualquiera no cambiara, para todos esos deberia ser igual. el app debe ser agnostico a eso"

Decision: remove environment presets, environment selection, and editable environment configuration from the target design. Clean generation and merge are environment-agnostic; merge uses only the files selected by the user. Remaining compatibility decision: HN's current development external-image URL versus staging/prod internal location needs one explicit canonical choice to achieve that agnosticism.

L16 (2026-12-01, per-run image-configuration decision verbatim): "podemos agregar esa configuracion a todos? que por default este internal como ni, pero external si lo prefiero como en caso de hn y pedir los datos necesarios para que funcione external"

Decision: all countries support per-run image configuration, not environment presets. Internal catalog location `/` is the default. Optional external mode requests HTTP/HTTPS base URL and explicit verification settings. External link generation can be offline; network is needed only for enabled URL existence verification. All six builder-check decisions are now resolved; final design approval is still required before implementation.

Delivery verification: docs/audit/2026-12-01-delivery-verification.md records S1-S8 verdicts and all remaining limitations. Nine Markdown files were checked with zero broken links. git diff --check found no whitespace errors. Local analysis, backup, and output directories are ignored without deletion. Final user design approval is the next gate; no Rust implementation has started.

Native assessment: f7fba22 assessed medium/under_budget with review_due=false; no native review required. The worktree was clean after that commit. Final user design approval is still pending and is not represented as granted by task checkboxes.

L17 (2026-12-01, NI output-contract clarification request verbatim): "tengo preguntas, para ni ahora el script solo crea dos xml el master y el sales, segun tu plan, se crearian 4? entonces los xml se modificaran o seguiran siendo igual solo que abra mas? porque debemos entregar siempre esos dos en ese formato actual, porque cambiarlos?"

Decision: clarify and lock the NI output contract. Each selected flow returns exactly two importable XML files with current structure and semantics. Clean and merge are alternative bundles; four files only exist locally when both raw and merged evidence is retained, never as a four-file BM import delivery. Auxiliary reports are not importable XML.

L18 (2026-12-02, NI auxiliary XML inputs verbatim): "en la raiz del proyecto te inclui 5 xml que corresponden de ni a ver si te sirven"

Evidence: user provided ni-master-1-12-2026.xml, ni-catalog-1-12-2026.xml, ni-list-price-1-12-2026.xml, ni-sale-price-1-12-2026.xml, and ni-inventory-1-12-2026.xml. They establish NI IDs/coverage/current BM state: NIO_list_price (286 rows), NIO_sale_price parent NIO_list_price (103 rows), NI_ecomm_inventory (222 records), master 176 products, sales 27 categories/344 assignments. Coverage vs provided master: list 64/176, sale 64/176, inventory 11/176; baseline-only records must be preserved in merge. Two inverse-price cases require explicit handling. Report: docs/audit/2026-12-02-ni-pricebook-inventory-baseline.md.

L19 (2026-12-02, NI pricebook/inventory policy verbatim): "solo debemos generar segun el sheet, y solo en el caso del merge incluir los nuevos que se encuentren. si aprobado" and "actualizar sus valores con el sheet"

Decision: clean NI pricebooks/inventory cover only Sheet-covered products. Merge updates existing Sheet-covered values, adds new Sheet products, and preserves baseline-only products. Master and sales remain unchanged. The current Sheet has no ATTR_LIMITE_INVENTARIO values, so the inventory source policy for missing stock remains the next focused decision.

L20 (2026-12-02, stock policy approval verbatim): "si corecto". Context: approved the proposed rule that clean generation does not invent inventory when ATTR_LIMITE_INVENTARIO is absent, while merge preserves the baseline allocation until the Sheet provides a value and updates it when present.

L21 (2026-12-02, final design approval verbatim): "ok si aprobado". Context: approved docs/superpowers/specs/2026-12-01-rust-catalog-app-design.md and docs/roadmap/2026-12-01-rust-migration-plan.md as the implementation basis. This authorizes Stage 0 baseline/fixture work and the throwaway Slint/Material spike after planning; it does not authorize BM import, deployment, legacy deletion, or skipping parity gates.

L22 (2026-12-02, planning progress): Installed the official `obra/superpowers/writing-plans` skill for OpenCode, used it after design approval, and produced two self-reviewed plans: Stage 0 NI/HN fixtures and Stage 1 native Slint/Material spike. No implementation code has started.

L23 (2026-12-02, execution-method approval verbatim): "si el native entonces ejecuta el plan desde el principio"

Decision: use inline/native execution for both approved plans, starting with Stage 0 and then Stage 1. Implement task-by-task with TDD, verification-before-completion, a persistent SDD ledger, and one whole-branch fresh review at the end.

L24 (2026-12-02, Stage 0 execution evidence): Tasks 1-6 completed inline from docs/superpowers/plans/2026-12-02-stage0-ni-hn-fixtures.md. Fixture tool tests 12/12 PASS; existing NI tests 27/27 PASS; NI/HN source and output fixtures frozen with 5 manifests verifying; root scratch XML ignored while fixture XML/JSON tracked; no credential file tracked. Rulings recorded in the SDD ledger for raw-vs-formatted XLSX, mixed artifact kinds, broad ignore rules, and baseline XML whitespace. GT Task 7 remains blocked on user-supplied source.

L25 (2026-12-02, application naming decision verbatim): "eñ 2 esta érfectp". Context: selected option 2, **Catalog Studio**, from the three proposed application/repository names.

L26 (2026-12-02, GT architecture decision verbatim): "con respecto a GT copiemos la misma logica que tenemos para los demas paises pero con configuracion que sea coherente para GT. preguntame si es necesario"

Decision: the application is named Catalog Studio. New GitHub repository: `makrozai/catalog-studio`, created privately with `gh`. GT uses the common generation/validation/merge engine with a coherent GT country adapter; the broken legacy FOLDER behavior is not copied.

L27 (2026-12-02, repository history correction verbatim): "usa gh y conserva el historial actual"

Decision: the new repository must contain the current branch history, not only an isolated initial commit. A runtime security policy rejected force push, so the implementation creates a temporary merge commit whose parents are the current local HEAD and the remote bootstrap commit, with the current local tree, then pushes it as a fast-forward to `refs/heads/main`. Verification requires `gh` to confirm remote HEAD and checks that current history is an ancestor and the trees match.

L28 (2026-12-02, Stage 0 acceptance and Stage 1 start verbatim): "si aceptado iniciemos"

Decision: user accepts the frozen NI/HN fixtures. GT remains explicitly blocked with no fabricated source. Start the Stage 1 native Slint/Material spike now, using its own SDD workspace and executing-plans task loop.

Next: execute Stage 1 Tasks 1-7 continuously; stop only for a genuine security/irreversible/external blocker or final user acceptance of SPIKE-REPORT.md.

L29 (2026-12-02, Stage 1 spike execution complete): Tasks 1-7 executed and closed in .superpowers/sdd/2026-12-02-stage1-slint-material-spike/progress.md with per-task commits 6f94414..c2b87ef. Evidence: 21/21 tests, cargo fmt --check, clippy --all-targets -D warnings and release build all green; release binary 16,708,608 bytes stayed alive 3s with no startup panic; UI Automation verified window name, Catalog/Merge/Generate navigation, About open/close, native .xlsx picker cancel leaving state at idle, catalog keyboard search plus detail-panel selection, and Tab focus traversal with a visible Material state layer. Defects found and fixed during the spike: default blue Material palette replaced by the brand palette in MainWindow.init (Slint globals cannot declare init, MaterialScheme fields are camelCase), window title set to Catalog Studio, content clipping at 720px fixed with an outer ScrollView, and the About screen given a visible license block. Report: spikes/slint-material-20261202/SPIKE-REPORT.md. Open for the acceptance gate: Slint GPLv3 vs commercial license decision, GT still blocked on real source files, validation summary still synthetic, catalog rows expose no UIA roles.

L30 (2026-12-02, Stage 1 acceptance verbatim): "si aceptado"

Decision: SPIKE-REPORT.md is accepted, so the Stage 1 gate closes and Stage 2 production work is authorized. The spike workspace stays throwaway and is not promoted; the production rust/ workspace is created fresh under the approved design. Slint licensing stays as approved at L12 (Royalty-free 2.0 with an accessible AboutSlint screen/notices), which the spike About panel already provides.

Next: plan and execute Stage 2 against docs/roadmap/2026-12-01-rust-migration-plan.md, keeping the NI/HN parity gates and the accepted fixture baselines as the reference.

L31 (2026-12-02, Stage 2 plan): Wrote and self-reviewed docs/superpowers/plans/2026-12-02-stage2-rust-foundation.md using the writing-plans skill. Seven TDD tasks: workspace/domain types, calamine reading verified cell-by-cell against fixtures/ni/source/formatted-values.json, country specs with the four canonical tabs and pinned required columns, inspection state machine plus ordered progress events, atomic run directories, NI/HN synthetic templates with committed expected matrices, and quick-xml canonical comparison plus the Stage 2 exit-gate verification report. Layering is domain <- countries <- application <- infrastructure <- root, so application tests use in-memory workbooks and fixture tests live in the root package. GT template generation is explicitly deferred to Stage 6 because GT source files do not exist.

Next: user reviews the Stage 2 plan; execution method stays native inline as approved at L23.

L32 (2026-12-02, Stage 2 execution complete): All 7 tasks of docs/superpowers/plans/2026-12-02-stage2-rust-foundation.md executed inline with RED/GREEN cycles and per-task commits ceabd72..724ac47. The production rust/ workspace now holds catalog-domain (typed findings, workbook, manifest, comparison types), catalog-countries (canonical four-tab spec with pinned required columns and synthetic NI/HN templates), catalog-application (ports, InspectWorkbook, structure detection, inspection state machine, template use case), and catalog-infrastructure (calamine reader, rust_xlsxwriter templates, atomic run directory, quick-xml canonicalizer), composed by the root catalog-studio package. Key evidence: the cell-by-cell differential test reports ZERO mismatches between calamine and the accepted gspread formatted fixture for all 4 NI sheets (93/9/1277/21 rows); Excel opened the generated NI template without a repair prompt showing 4 canonical sheets and text-typed prices; 27 tests pass with fmt, clippy -D warnings, and release build green. Stage 2 exit-gate verdicts are recorded in docs/audit/2026-12-02-stage2-verification.md. Open for Stage 3: no XML generation yet, value-level findings not yet produced, RunSpec/ImageSettings deferred, GT still blocked, no UI shell yet.

Next: plan Stage 3 (NI clean generation) with the canonical XML parity gate; the user's next decision is whether to proceed straight into Stage 3 planning.

L33 (2026-12-02, Stage 3A execution complete): The user approved the Stage 3A plan verbatim ("si ejecuta") and all 9 tasks were executed inline with RED/GREEN cycles and per-task commits ceabd72, cb07686, 7ac2a8d, 83b2f04, b31cc22, 6ed7663, 724ac47 (Stage 2) and, for Stage 3A, dceb06f, b8827b4, bf3b19d, c582d9f, d2bc707, f25d716, dcd5e42. Headline result: the Rust NI clean generator reproduces BOTH approved baselines canonically — NI-cargaX-master.xml (174 products, 14,056 custom-attribute elements) and NI-cargaX-sales.xml — with 85 passing tests, fmt, clippy -D warnings and release build green. Parity debugging found four real defects: parent custom-attributes emitted as bare elements instead of <custom-attribute attribute-id=...> (224 missing elements), attribute emission in column order instead of the reference's prefix-outer/column-inner order, missing xml:lang on display-name, and a line-ending mismatch where git checks the baseline out with CRLF while rustc normalises source literals to LF. Also established: pandas na_values must be replicated (three N/A cells in the NI fixture), the 11,978-char datasheet is extracted from the Python source by script and pinned by a test, and the parity assertion prints only the first 10 differences (the first failure dumped 105,537 lines). Exit-gate verdicts: docs/audit/2026-12-02-stage3a-ni-clean-verification.md.

Next: plan Stage 3B (NI price books/inventory + clean-result UI) and Stage 4 (staging merge). GT remains blocked on real source files.
