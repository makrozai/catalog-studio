# XLSX validator on GitHub Pages — Catalog Studio

Objetivo: página estática en GitHub Pages que valida el XLSX canónico (4 pestañas) contra el contrato de la app antes de usarlo, con selector de país, subida de archivo, y reporte de errores/ok.
Depende de: el contrato ya vive en el repo (ver Log L2); no toca el código de la app de escritorio.

## Specs

S1 — Página con selector de país + subida de XLSX.
- Cita: "podemos crar una pagina en github pages donde solo tenga un input y valide el xlsx que se le suba que permita seleccionar el pais y se le permita subir el xlsx".
- Aceptar: sitio estático (sin backend) con: selector de país (NI/HN — los funcionales), control de archivo `.xlsx`, y validación 100% en el navegador (SheetJS u otra lib cliente bajo licencia permisiva).
- Asunción: solo NI/HN en el selector (GT descartado, ver odd/tasks/desktop-ui-config.md S2).

S2 — Validación espejo del contrato de la app + blancos.
- Cita: "en base a eso solo valide los campos y si estan correctamente llenados para usarlo en nuestra app de un verificado ok, si no esta en el formato correcto o hay errores como campos en blanco devuelva el reporte de mal formato y cuales son los errores".
- Aceptar (espejo del repo): pestañas requeridas `canonical.rs:3-8` (`BASE EQUIPOS_ACC_EQUIPOS HOGAR`, `PLANES POSTPAGO`, `price_master_claroni`, `CATEGORY_SALES`); columnas requeridas por pestaña `canonical.rs:10-52`; códigos equivalentes a `inspect.rs:11-81` (`TAB_MISSING`, `HEADER_ROW_MISSING`, `COLUMN_MISSING`, `SHEET_EMPTY`, `TAB_EXTRA`) con su texto de consecuencia/remediación.
- Blancos (asunción marcada en el Log): celda vacía en columna requerida = **error** con pestaña/fila/columna; celda vacía en columna opcional = **warning**; se respeta la normalización del repo (`normalize.rs:40-43`: `""`/`"vacio"`/`"nan"` cuentan como vacío).
- Salida: pantalla de **OK verificado** (formato listo para la app) o **reporte de mal formato** con la lista de errores/warnings (pestaña, fila, columna, mensaje), descargable o visible en pantalla.
- No-alcance: no valida valores de negocio (precios, categorías) — solo formato/completitud, igual que la app.

S3 — Despliegue en GitHub Pages.
- Aceptar: workflow de GitHub Actions con `actions/deploy-pages` (rama `main`, sin rama `gh-pages`), artefacto estático; el sitio vive en una carpeta del repo (propuesta: `web/validator/`).
- Gate remoto: habilitar Pages en el repo (Settings → Pages → Source: Actions) es un cambio de configuración remota — se pide explícitamente al usuario antes de habilitar; sin eso, el workflow queda commiteado pero inactivo.
- Asunción: dominio `https://makrozai.github.io/catalog-studio/` (sin CNAME).

S4 — Verificación y entrega.
- Gates del repo + prueba funcional del validador con fixtures: el XLSX canónico bueno de `fixtures/` debe dar OK; fixtures manipulados (pestaña borrada, columna borrada, celdas en blanco) deben reportar los errores esperados.
- Commits convencionales; habilitar Pages + push = decisión remota del usuario (S3 gate).

## Tasks

- T1 — S1,S2 — done — sitio estático (`web/validator/`: index/app/validate con contrato espejo) + SheetJS local + marca (logo +3 fuentes)
- T2 — S1,S2 — done — `validate.test.mjs`6/6 verde contra el fixture real de NI y variantes rotas derivadas
- T3 — S3 — done — workflow `pages.yml` con SHAs pinned (activación de Pages = gate remoto, se pregunta)
- T4 — S4 — done (local) — gates verdes (fmt/clippy/test315 + `validate.test`10/10); entrega (Pages + push) pendiente de decisión del usuario

## Log

L1 (verbatim del pedido del validador): "podemos crar una pagina en github pages donde solo tenga un input y valide el xlsx que se le suba que permita seleccionar el pais y se le permita subir el xlsx y en base a eso solo valide los campos y si estan correctamente llenados para usarlo en nuestra app de un verificado ok, si no esta en el formato correcto o hay errores como campos en blanco devuelva el reporte de mal formato y cuales son los errores."

L2: Contrato en el repo: pestañas `rust/crates/countries/src/canonical.rs:3-8`; columnas `:10-52`; hallazgos `rust/crates/application/src/inspect.rs:11-81` (TAB_MISSING/HEADER_ROW_MISSING/SHEET_EMPTY/COLUMN_MISSING/TAB_EXTRA con consequence/remediation `:91-110`); reader codes `rust/crates/infrastructure/src/xlsx_read.rs:16-37`; normalización de vacíos `rust/crates/domain/src/normalize.rs:40-43`. Sin Pages hoy: solo ci.yml y release.yml.
L3: Decisiones: (a) deploy con actions/deploy-pages (sin rama gh-pages), sitio en `web/validator/`; (b) blancos: error en columna requerida, warning en opcional (asunción); (c) habilitar Pages en el repo = gate remoto, se pregunta antes; (d) validación solo de formato/completitud (espejo de la app), sin valores de negocio.

L4: Implementación T1-T3. **Refinación de spec por evidencia (S2)**: la asunción "blanco en columna requerida = error" quedó refutada por el fixture real — `fixtures/ni/source/source.xlsx` producecientas de celdas blancas NORMALES (DESCRIPTION en filas de sección, LIST_PRICE/TYPE en algunos planes, PLAN_CODE en precios de equipo, PARENT_CODE en la categoría raíz) y ese archivo es el que la propia app acepta. Regla final: **identidad en blanco = error** (`ITEM_CODE` en las3 tabs de producto, `CATEGORY_CODE` en `CATEGORY_SALES`, por celda con pestaña/fila/columna) y **el resto = warning agregado** `BLANK_CELLS` por pestaña+columna (conteo + primeras5 filas) — así el reporte sigue nombrando los blancos sin rechazar archivos usables. Test observado: `node web/validator/validate.test.mjs` **6/6 verde** (fixture real OK con warnings · TAB_MISSING · COLUMN_MISSING · identidad=error + resto=warning · SHEET_EMPTY warning · TAB_EXTRA info). Sitio: SheetJS0.18.5 vendordeado desde unpkg (881KB, Apache-2.0, CDN caído→fallback ok), logo + Outfit/Work Sans/JetBrains Mono copiados de `rust/assets/`, estética de marca (`#121016`/`#1a1722`/`#eb99ff`/tokens de estado), reporte con tope de200 hallazgos por lista. `pages.yml` con SHAs pinned (configure-pages v6.0.0, upload-pages-artifact v5.0.0, deploy-pages v5.0.1) + checkout ya pinned. Futuro: correr `validate.test.mjs` en CI (fuera del alcance prometido en S4).

L5: Review nativo F2 y desenlace. Assess `high` (signals process_boundary + shell_source) → consentimiento concedido → primer intento con3 lentes (risk/resilience/reliability) → findings: CRITICAL `country-argument-ignored` (el selector no se usaba), BLOCKER `sheetjs-not-shipped` (falso positivo: el manifest = diff y el vendor estaba fuera del candidato por mi exclusión), WARNING SheetJS0.18.5 con CVE-2023-30533/CVE-2024-22363, race en `validateFile`, números de fila con spacer rows, deploy sin tests. **Corrección** (forecast170/presupuesto200, real179): country pasa a usarse con dominio de moneda por país (NI: NIO/C$ — leído de los fixtures reales, HN: HNL) + test de sensibilidad; filas en coordenadas excel reales a través del filtro de spacers; `HEADER_ROW_MISSING` y fixture HN tests; token de secuencia + try en `validate.test`; paso `node validate.test.mjs` en `pages.yml`; footer con prefijo `rust/`. RED observado ("NI file under HN must not validate") → GREEN10/10. **Presupuesto de contexto**: el vendor minificado (~700KB en24 líneas de≤32KB) revienta la evidencia del reviewer en cualquier rango que lo contenga → reintento de upgrade a SheetJS0.20.3 revertido al baseline +1 línea de procedencia (los CVEs quedan advisory documentado para un futuro commit vendor aislado). **Stale authority**: el transporte rechazó bindings con la revisión que la propia autoridad emitió (`stale_authority`) y `lens-context` rechazó la revisión viva (`rctx_binding_unusable`) — inconsistencia interna de gentle-ai,2do rechazo del mismo slot → handoff de defección → usuario eligió **`continue_without_reporting`** → decline exacto del candidato ejecutado y validado (`declined_this_candidate`, target `3d34a9c7…`). **Outcome F2: review declined por decisión tras defecto de provider** (vocabulary legítimo: granted/declined/unavailable). Residuo: lineage `review-199a5b986dd1846a` queda en `collect` (inocuo; el STATUS plano ofrece destino fresco).
