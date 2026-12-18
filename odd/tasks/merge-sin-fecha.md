# Merge sin campo Fecha

El flujo Merge elimina el input manual de fecha: los XML mergeados llevan los
mismos nombres que la generación limpia y solo cambia la carpeta (`limpia\` vs
`merge\`), con la fecha de la carpeta determinada por la misma lógica de "hoy"
que ya usa la generación limpia.

## Specs

- **S1** — "hay un problema para merge la salida se le tiene que colocar una fecha, eliminemos esto porque renombra el archivo"
- **S2** — "que el archivo se genere con el mismo nombre que cuando se genera una limpia, la unica diferencia es que se generan en diferentes carpetas segun la logica"
- **S3** — "esto se tiene que hacer para que al hacer el merge solo tengamos que aprobar los cambios y generar, no poner el dato de fecha"

## Tasks

- T1 — S1,S2,S3 — writer (gentle-ai-worker) — quitar el campo Fecha de `rust/ui/merge.slint`, eliminar la rama `MISSING_INPUT` por fecha en `on_apply` y derivar nombres de archivo/`run_id` del mismo origen que la generación limpia — commit: pendiente
- T2 — S1,S2,S3 — writer (continuación) — actualizar tests que pinean `fecha`/nombres (`ui_shell_tests.rs`, contrato de manifest, parity/e2e donde aplique) con evidencia RED→GREEN — commit: pendiente
- T3 — S1,S2,S3 — writer (continuación) — actualizar docs que describen el campo (`docs/operations/ni.md`, README si aplica) — commit: pendiente
- T4 — S1,S2,S3 — parent — verificación: suite completa + spot check del padre — commit: n/a

## Log

- L1 — Petición original del usuario: "ok hay un problema para merge la salida se le tiene que colocar una fecha, eliminemos esto porque renombra el archivo, que el archivo se genere con el mismo nombre que cuando se genera una limpia, la unica diferencia es que se generan en diferentes carpetas segun la logica, esto se tiene que hacer para que al hacer el merge solo tengamos que aprobar los cambios y generar, no poner el dato de fecha"
- L2 — Evidencia (exploración read-only, mapeo completo):
  - `rust/ui/merge.slint:33` declara `fecha`; `:348-352` el `LineEdit` (placeholder `"2026-12-03"`); `:365` y `:749` renderizan los nombres `NI-{fecha}-master.xml`; `:765-767` la puerta `enabled:` incluye `MergeState.fecha != ""`.
  - `rust/src/lib.rs:1305-1309` lee `get_fecha()` y devuelve `MISSING_INPUT` si está vacío; `:1335-1339` arma `run_id = format!("merge-{fecha}-{}", …)`; `:1349` pasa `fecha` a `merge_manual`; la carpeta NO usa la fecha del usuario: `:1371/:1384` `plan_today` (hoy del reloj) y `:1409` `emit_merge_bundle(…, "merge")`.
  - `rust/crates/application/src/merge_bundle.rs:294-311` construye los nombres `{prefix}-{fecha}-master.xml`, `-sales.xml`, `-pricebook-*` con `fecha` como segmento.
  - El flujo limpio no toma fecha del usuario: `rust/src/lib.rs:542-561` `write_run_today` → `plan_today(…, "limpia", …)`; nombres desde `rust/crates/countries/src/rules.rs:169-177` `format!("{}-master.xml", rules.output_prefix)`.
  - Tests que pinean el comportamiento actual: `rust/tests/ui_shell_tests.rs:416` (propiedad `fecha`), `:1271` (puerta con `MergeState.fecha != ""`), `:1298-1303` (Resumen), `:1366` (`plan_today(country, "merge", …)`); `rust/tests/ui_shell_tests.rs:715,721,728` (contrato de manifest con `run_id: "merge-2026-12-03-1"` y `outputs: ["HN-2026-12-03-master.xml"]`); engine tests con fecha fija: `rust/tests/e2e_generation_tests.rs:44-46`, `rust/tests/hn_merge_tests.rs:21`.
  - Docs: `docs/operations/ni.md:107-108,119-123` describe el label `<fecha>`; README no documenta el campo (solo la estructura de carpetas en `:34-51`).
- L3 — Decisión: los nombres del merge pasan a derivarse de `rules.output_prefix` (mismo origen que la generación limpia: `NI-cargaX-master.xml` / `HN-cargaX-master.xml`…), no del código de país + fecha. La fecha de la carpeta sigue viniendo de `plan_today` (ya es así; no cambia). El `run_id` del manifest pasa a derivarse de la fecha de hoy (misma fuente que la carpeta) en lugar de la fecha digitada, para conservar su forma `merge-<YYYY-MM-DD>-<n>` sin input del usuario.
- L4 — Decisión: no se pide input humano adicional; el usuario fue explícito en S1-S3. Riesgo: item 3 (contrato de nombres de archivo consumido) queda cubierto porque el cambio pedido ES el contrato nuevo; se verifican todos los tests que lo pinean.
- L5 — Docs follow-up: `docs/operations/hn.md` ahora documenta las salidas merge de HN con los nombres de generación limpia (`HN-cargaX-master.xml`, `HN-cargaX-sales.xml`, `HN-cargaX-pricebook-HNL_list_price.xml`, `HN-cargaX-pricebook-HNL_sale_price.xml`, `HN-cargaX-inventory.xml`) y `docs/operations/ni.md` alinea las menciones restantes `NI-<fecha>-*` a `NI-cargaX-master.xml` / `NI-cargaX-sales.xml`. `docs/audit/*` queda intacto (registros históricos).
- L6 — Commit 3739bda `feat(merge): drop manual Fecha input and emit clean-generation output names` en feat/merge-sin-fecha: 14 archivos, 249 inserciones / 176 borrados (425 líneas autorizadas — corte de slice anotado aquí; la forma de publicación se elige al publicar). Cubre T1-T3. Verificación T4: `cargo test --manifest-path rust/Cargo.toml --workspace` → CARGO_EXIT=0, todos los targets `ok`, 0 failed. Build release posterior → exit 0.
- L7 — Revisión nativa aprobada (lineage review-26664a48a4b11ac6, tier medium, lentes risk/readability/reliability; ack ejecutado, autoridad quemada). 5 hallazgos advisories no bloqueantes (trabajo posterior): R2-comment-coupled-test (ui_shell_tests.rs:1383-1388, test slicea lib.rs por el comentario literal '// Cancel leaves the preview'), R2-hardcoded-ni-default (lib.rs:360-361, default_merge_output_prefix hardcodea Country::Ni), R2-stale-prefix-reset (lib.rs:404-407, comment stale + push_output_root resetea output_prefix al default NI), R3-derived-prefix-coverage (lib.rs:1183-1186, solo source-string assertions, sin assertion que ate el prefix pusheado al país de los inputs), R3-prefix-reset (lib.rs:404-407 y :354, clear/push re-degradan el preview HN a NI-cargaX — display-only). Usuario: "ya probe funcioan bien continua con lo demas".
- L8 — T5 (advisories): decisión de diseño — (a) quitar el reset de output_prefix de push_output_root (no debe tocarse al re-elegir/limpiar la raíz de salida; el reset solo en init de vista y clear_merge_review), (b) comentar/renombrar el helper para que no prometa neutralidad si devuelve NI (NI es el default del toggle de país), (c) comment stale reescrito, (d) test desacoplado del comentario literal y con cobertura que ate el prefix derivado al país de los inputs donde el contrato lo permita.
