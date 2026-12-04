# UI Redesign — Catalog Studio (Slint)

Objetivo: ejecutar la auditoría UI/UX pedida y rediseñar la interfaz: shell con rail lateral, fondo más oscuro con detalles en los colores de la marca, y vistas divididas correctamente.
Rama: `feat/ni-sheet-staging-merge` (125 ahead de main, main sin `merge.slint` — funciona como rama de integración; los commits UI van acá).
Runner de verificación: `cargo fmt --manifest-path rust/Cargo.toml --check`, `cargo clippy --manifest-path rust/Cargo.toml --all-targets --locked -- -D warnings`, `cargo test --manifest-path rust/Cargo.toml --workspace --locked`, + capturas con `slint-viewer` (1.19.1 instalado; lib material con `-L material=<repo>/rust/assets/material/material-1.1.0/material.slint`).

## Specs

S1 — Shell con rail lateral (elección del usuario en la entrevista: "Rail lateral izquierdo").
- Cita del usuario: "necesitamos dividir correctamente las vistas".
- El chrome (logo, título, navegación, "Acerca de") NO scrollea con el contenido: rail fijo a la izquierda (~208px) con logo, título, subtítulo y los items de vista; contenido a la derecha con su propio ScrollView.
- Estado activo visible en el rail: pill de fondo elevado, barra lateral `action`, texto en negrita, icono opaco; inactivos atenuados.
- Iconos propios:5 SVG stroke en `rust/assets/brand/icons/` (generate, result, merge, catalog, deletion) en color `#fffaca`; la lib material no trae iconos aptos.
- Contrato Rust intacto (lo consume `rust/src/lib.rs`): exports de `main.slint` (`MaterialWindowAdapter`, `MergeState`/`MergeRow`, `CatalogState`/`CatalogRow`, `DeletionState`, `GenerateState`, `ResultState`, `Motion`), `Navigation.current_view`, y todos los globals de vistas con sus propiedades/callbacks.
- Tab "Templates" fuera del rail: no existe vista (queda en blanco al hacer clic) — se remueve y se actualiza el README (reversible ante un placeholder futuro).
- Ventana por defecto 1160×720 para compensar el ancho que consume el rail (contenido útil ≈ el actual de 960px).

S2 — Fondo más oscuro, detalles en colores propios de la marca.
- Cita del usuario: "esta bien la paleta de colores usada pero el fondo es muy morado usemos un fondo mas oscuro y los detalles en los colores propios de la marca".
- `brand.slint`: `background` pasa de `#250d3a` a casi negro neutro `#121016`; `surface` de `#5e1d89` (morado saturado) a neutro oscuro `#1a1722`; nuevos `surface_high #242030` y `border #2e2a38` (neutral, antes `outline = action` lavanda).
- Los colores de marca se conservan como **detalles**: `accent #b342e8` (es el color del logo) y `action #eb99ff` solo en acciones primarias, foco/indicador activo y acentos; `text #fffaca` conservado; `action_text` alineado al neutro oscuro.
- Nuevos tokens de estado: `error`, `warning`, `success`. "La generación falló" y códigos de error usan `error` (antes en lavanda); sin color de estado no hay feedback correcto.
- Mapeo de `MaterialPalette` en `main.slint` actualizado a la par (superficies neutras escalonadas, outline neutral).
- Contraste: texto `#fffaca` sobre `#121016` ≈17:1; `action` sobre fondo ≈9:1.

S3 — Dividir Merge en secciones.
- `merge.slint` hoy:614 líneas, un componente con6 etapas apiladas por `run_state` en una columna sin agrupar; los10 pickers de archivo flotan sin alineación ("Ninguno" en x distintos).
- Dividir en sub-componentes de sección dentro del mismo archivo, cada uno en una tarjeta (fondo `surface`, borde `border`, radius, padding): inputs de catálogo limpio, inputs de staging, opciones (fecha/salida/include), review (filtros + árbol), estados (inspecting/applying/completed/failed).
- Fila de picker consistente: label + botón + path en mono con elise — alineación estable para todos los "Ninguno"/paths.
- `MergeState` global intacto (contrato Rust); las etapas se muestran igual por `run_state`.

S4 — Componentes y jerarquía en el resto de las vistas.
- Selector de país NI/GT/HN: control segmentado con estado activo visible; eliminar la barra decorativa de 3px que cruza todo el ancho (no comunica nada).
- Toggles "Artefactos: sí/no" (generate) e "Incluir precios e inventario: no" (merge): switch con estado visual, no TextButton.
- Jerarquía de botones: primaria = FilledButton (lavanda + texto oscuro), secundarias = TextButton, utilitarias sin losa full-width; "Acerca de" vive en el rail.
- About: overlay/dialogo centrado con backdrop, no botón al fondo del scroll.
- Leftover: el subtítulo no cambia de color según `current_view == "Generate"` (`main.slint:94`).
- Estados de error en todas las vistas con el token `error`.

S5 — Verificación y entrega.
- Capturas antes/después con `slint-viewer`: rail+Generate, Merge por secciones, vista con error.
- `cargo fmt --check` + `clippy -D warnings` + `cargo test --workspace --locked` (292 tests) al cierre.
- README: descripción de vistas sin Templates.
- Risk: item 6 (regresiones visuales sin cobertura de tests automatizados; el cableado lo protege la compilación de slint-build) → un verificador independiente al final de la feature, antes del reporte.
- Commits work-unit convencionales en la rama actual; push/PR quedan para decisión del usuario.

## Tasks

- T1 — S1,S2 — inline — done — commit `bdc8bfc` (shell rail + paleta + icons + README + test de paleta actualizado)
- T2 — S3 — inline — done — commit `d70f755` (merge.slint en secciones/cards + PathRow alineado + FilterItem + Toggle)
- T3 — S4 — inline — done — commit `fcb9daa` (SegmentItem en generate/deletion, toggle de artefactos, tokens de estado en generate/catalog/deletion/result, About ya era overlay desde T1)
- T4 — S5 — inline — done — gates verdes + verificador independiente + corrección `276e169` + review nativo aprobado (ver Log)

## Log

L1 (verbatim): "ok en vista que todo esta ok, resolvamos lo mas importante ahora, el tema de ui, actualmente esta horrible marea la ui,haz una auditoria ui ux para usa los skills necesarios o instalalos necesitamos dividir correctamente las vistas, esta bien la paleta de colores usada peroel fondo es muy morado usemos un fondo mas oscuro y los detalles en los colorespropios de la marca. entrevistame si es necesario"

L2: Auditoría ejecutada con skills `ui-ux-pro-max` + `slint` (instalados) y `slint-viewer 1.19.1` (instalado para capturas). Hallazgos: sin app shell (todo en un ScrollView, main.slint:62-234); tab Templates muerto sin rama `if`; merge.slint 614 líneas sin dividir; mapeo Material satura superficies con `#5e1d89` y outline lavanda; sin tokens de estado; toggles con TextButton; subtítulo con color ligado a Generate. Capturas: `C:\Users\marco\AppData\Local\Temp\opencode\ui-audit-before.png` y `ui-audit-merge.png` (la de Merge tiene artefactos de preview: campo claro y botón azul por no cargar init oscuro; la estructura es real).

L3: Entrevista (una pregunta): modelo de navegación → usuario eligió **"Rail lateral izquierdo"**.

L4: Decisiones del orchestrador: (a) ocultar tab Templates y actualizar README (vista inexistente; reversible ante placeholder); (b) ventana 1160×720 para compensar el rail; (c) iconos SVG propios porque la lib solo trae14 iconos genéricos no aptos; (d) commits UI en `feat/ni-sheet-staging-merge` (main está125 commits atrás y sin merge.slint — no hay rama limpia desde la cual partir).

L5: Descubrimiento — `rust/tests/ui_shell_tests.rs` tiene30 tests que leen los `.slint` como texto: `the_brand_tokens_match_the_approved_palette` pineaba `#5e1d89`/`#250d3a` → test actualizado a la nueva paleta aprobada (S2, pedido del usuario); los demás needles se respetaron verbatim (MergeState completo, `enabled: MergeState.run_state == "InputsSelected";`, `Reintentar aplicación`, `Seleccionar XLSX`, dispatches de vistas).30/30 verdes tras T1-T3.

L6: Incidente de tooling — la lectura de imágenes de la sesión dejó de funcionar a mitre de la auditoría (todas las lecturas devuelven la primera imagen, `ui-audit-before.png`, sin importar path/hash). Workaround usado: verificación por muestreo de píxeles con System.Drawing + dumps ASCII con paleta de colores. Capturas válidas generadas con slint-viewer: `ui-audit-before.png`, `ui-audit-merge.png`, `ui-after-shell.png`, `merge-after.png`, `merge-review.png`, `generate-after.png`, `about-check.png` (en Temp/opencode). Si la visión vuelve, re-verlas antes del cierre.

L7: Evidencia T1-T3 (por píxeles): rail fijo con5 nav items + iconos + pill activo ✓; "Acerca de" pineado al fondo (202 px lavanda; el `vertical-stretch` NO funciona con `alignment: start` — patrón corregido con geometría explícita); overlay About: backdrop + card centrada x342-838/y128-590 + Cerrar ✓; merge:4 cards + columnas alineadas (label x180/path/botón a la derecha en todas las filas) + toggle + chips de filtro con activo + entity strips; generate: segmentado NI/GT/HN (224px, activo lavanda) + "Seleccionar XLSX" primario + "Cache" secundario + barra3px eliminada. Commits: `bdc8bfc` (S1-S2), `d70f755` (S3), `fcb9daa` (S4). Contrato: ningún export/propiedad/callback de globals tocado (Rust intacto).

L8: Gates completos: fmt=0, clippy=-D warnings=0, cargo test --workspace=292+ ok, ui_shell_tests30/30. Verificador independiente (gentle-ai-verify): S1/S2/S4/S5 MET, S3 UNMET con1 blocker (Inspecting/Applying sin card) → corrección acotada:5 probes de regresión del verifier primero en RED observado (34/35), fix `276e169` (envolver ambos estados en SectionCard), recheck35/35 ✓; scratch del verificador removido. Review nativo (RDD on): assess high_risk (escalación item6 + SVG ejecutable) → consentimiento concedido por el usuario → lentes review-risk (0 findings) + review-readability (7 findings, todos informational: cascadas de estado duplicadas, anchos de columna espejados en merge, padding de SectionCard repetido, tests de paleta solapados, default muerto de FilterItem, README-ban más ancho que su nombre, pill activo triplicado) → **approved + acknowledged, autoridad quemada** (revisión `review-35f37327b280036b`, consumed revision `b8b516…`) → terminal `target_already_acknowledged`. Incidentes de transporte: relay de readability rechazado2× (`not_admissible`, `lens_already_in_progress`) → captura manual documentada con `--input` (el schema `reviewer/v1` exige `evidence` top-level y lo prohíbe dentro de cada finding). Entrega (push/PR) queda para decisión del usuario bajo política ordinaria.
