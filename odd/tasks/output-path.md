# Feature: carpeta de salida con fecha/país/modo, vista Result eliminada y ventana maximizable

Objetivo: escribir los XML generados (limpia y merge) en una ruta global configurada
con la estructura `<ruta>\<fecha>\<país>\<modo>`, preguntando antes de pisar una
corrida del mismo día; eliminar la vista Result en favor de un modal centrado; y
habilitar maximizar con layout responsivo.
Rama: `feat/output-path`. Estrategia de entrega: `ask-on-risk`.
Test runner: `cargo test --manifest-path rust/Cargo.toml --workspace --locked`
(+ `cargo fmt --check` y `cargo clippy --all-targets --locked -- -D warnings`).
Spec: `docs/superpowers/specs/2026-12-12-output-path-and-maximize-design.md` (D1-D7).
Plan: `docs/superpowers/plans/2026-12-12-output-path.md` (T1-T10).
Ejecución: subagent-driven (un implementer + un reviewer por task).

## Specs

- **S1 — Ruta global configurable**: cita del usuario — "primero en la configuracion
  global de nuestro proyecto, deberiamos agregar una seccion donde ponga la ruta de
  generacion de nuestros xml. el objetivo es yo entrar configurar por ejemplo a mis
  documentos una carpeta llamada cargas/".
  Aceptación: la ruta vive en la configuración global (D1: `country-config.json`),
  se elige desde Configuraciones y persiste entre sesiones.

- **S2 — Escritura en la ruta y estructura**: citas — "cuando genero un xml desde la
  vista de limpia o merge que se guarden los xml a la ruta que configure" y "en la
  ruta debe guardarse en una carpeta adentro con la fecha de ese dia generado dentro
  de eso el pais si es hn o ni y dentro de eso una carpeta limpia o merge o ambas si
  hay".
  Aceptación: `<ruta>\<YYYY-MM-DD>\<NI|HN>\<limpia|merge>\`, ambos flujos, sin tocar
  los motores (arquitectura: application sin I/O, infrastructure escribe).

- **S3 — Ruta requerida**: cita — "si no existe ruta que marque un error que muestre
  que sea requerido configurar la ruta".
  Aceptación: sin `output_root`, Generar/Merge muestran "Configura la carpeta de
  salida en Configuraciones" y no escriben nada.

- **S4 — Conflicto del mismo día**: cita — "si el mismo dia se genera un xml del mismo
  pais en el mismo modo limpio o merge que muestre una alerta de reemplazar archivo
  que ya existe o generar uno nuevo y si selecciona reemplazar que se reemplace el
  archivo y si no, que se genere el archivo pero con un _1 segun cuantos haya".
  Decisiones del usuario en la entrevista: "_1 va en la carpeta que contiene la fecha"
  (verbatim: "en carpeta pero no de limpia o merge sino en la carpeta que contiene la
  fecha") y "reemplazar solo reescribiria la opcion sin _ es lo ideal".
  Aceptación: clave = fecha + país + modo; `Replace` reescribe solo `fecha\país\modo`;
  `New` usa `fecha_1`, `fecha_2`… hasta encontrar la primera libre para esa clave.

- **S5 — Eliminar la vista de descarga**: cita — "de esta forma creo que podemos
  eliminar la vista de descarga, ya que se generara automaticamente en la carpeta que
  tenemos"; decisión en la entrevista: "Eliminarla del todo".
  Aceptación: sin entrada en el rail, sin `ResultFlow`/`ResultState`, sin
  `on_export_bundle`; el rail queda con 5 vistas.

- **S6 — Modal de resultado**: cita — "que la informacion precisa al generar los xml se
  muestren en un modal verificando que se genero correctamente en la ruta elegida.
  recuerda que el modal debe ser centrado. es un resumen de lo generado, no debe ser
  tan grande".
  Aceptación: componente único, backdrop + tarjeta centrada ~520 px, con estado, ruta
  completa, resumen corto de archivos/findings y "Abrir carpeta de salida".

- **S7 — Maximizar**: cita — "tambien habilita que podamos maximizar la app y que los
  elementos se acomoden correctamente".
  Aceptación: la ventana se maximiza y los elementos se estiran (tabla de merge y
  labels de Configuraciones sin anchos fijos que se queden pegados).

- **S8 — Calidad**: cita — "debe cumplir nuestra arquitectura. es un cambio limpio."
  Aceptación: gates en verde por task, sin regresión de paridad canónica, staging
  atómico, config ilegible nunca reescrita (R4).

## Tasks

Ruta de todos: **delegada (subagent-driven)** — decisión del usuario en el handoff
del plan; un implementer + un reviewer por task, y una revisión de rama al final.

- T1 — S1: `output_root` global en `country-config.json` (countries) — **hecho**
  (commit `f450415`, review limpio; ruling: `set_output_root` sincroniza el overlay
  con `install(config)`).
- T2 — S1: tarjeta "Carpeta de salida" en Configuraciones — **hecho**
  (commit `cd6b6a2`, review limpio).
- T3 — S2/S4: `infrastructure::output_path` (planificador + escritor atómico) —
  **hecho** (commit `caed7b4`, review limpio).
- T4 — S4/D7: máquina de estados de Generate para repetir en la sesión — **hecho**
  (commit `de2812d`, review limpio; único dueño del disparo de
  `GenerationSucceeded`/`GenerationFailed`).
- T5 — S3: `plan_today`/`exists_today` + error de ruta en Generate — **hecho**
  (commits `9f91a92`, `e1ce71e`, `95b5cf3`, review limpio; rulings: sin `Failed`
  en `RootMissing`, `plan()` puro, `chrono` para fecha local).
- T6 — S4/S6: diálogo de conflicto + modal centrado en Generate — **hecho**
  (commit `b3fc9c2`, review limpio; ruling: reenganche con flag +
  `invoke_confirm_generate()`, un solo firing site).
- T7 — S2/S4: Merge en la ruta configurada, sin picker "Salida" — **hecho**
  (commits `e129050`, `32c4725`, review limpio tras fix round 1: copy a neutro).
- T8 — S5: eliminar la vista Result y reescribir sus tests — **hecho**
  (commit `fa468fd`, review limpio; rail en 5 vistas, finding codes/notas migrados
  al modal, `write_bundle` exportado pero sin uso en `lib.rs`).
- T9 — S7: ventana maximizable + layout que se acomoda — **hecho**
  (commits `b98f754`, `f75b54a`, `a546e41`, review limpio tras fix round 1:
  drift de tabla151px→±8px y botón de fila de vuelta al borde derecho).
- T10 — S8: README/operaciones + gates finales — **hecho** (README/ops/plan
  con el flujo de la carpeta de salida, copy a neutro, `result.svg` huérfano
  eliminado; gates fmt/clippy/test en 0).

## Log

- L1 (petición original, verbatim): "ok primero en la configuracion global de nuestro
  proyecto, deberiamos agregar una seccion donde ponga la ruta de generacion de nuestros
  xml. el objetivo es yo entrar configurar por ejemplo a mis documentos una carpeta
  llamada cargas/ y cuando genero un xml desde la vista de limpia o merge que se guarden
  los xml a la ruta que configure, si no existe ruta que marque un error que muestre que
  sea requerido configurar la ruta. en la ruta debe guardarse en una carpeta adentro con
  la fecha de ese dia generado dentro de eso el pais si es hn o ni y dentro de eso una
  carpeta limpia o merge o ambas si hay. si el mismo dia se genera un xml del mismo pais
  en el mismo modo limpio o merge que muestre una alerta de reemplazar archivo que ya
  existe o generar uno nuevo y si selecciona reemplazar que se reemplace el archivo y si
  no, que se genere el archivo pero con un _1 segun cuantos haya. de esta forma creo que
  podemos eliminar la vista de descarga, ya que se generara automaticamente en la carpeta
  que tenemos. evalua este cambio. si es posible entrevistame o preguntame para aclarar
  puntos y evaluar posibles errores futuros. debe cumplir nuestra arquitectura. es un
  cambio limpio. recuerda usar los skills o mcps necesarios. tambien habilita que podamos
  maximizar la app y que los elementos se  acomoden correctamente."
- L2 (decisiones de la entrevista): vista Result "Eliminarla del todo"; el `_1` va en
  la carpeta de fecha ("en carpeta pero no de limpia o merge sino en la carpeta que
  contiene la fecha"); "reemplazar solo reescribiria la opcion sin _"; incluir el arreglo
  de la máquina de estados de Generate ("Arreglarlo e incluirlo"); resultado en "un modal
  verificando que se genero correctamente en la ruta elegida… centrado… no debe ser tan
  grande".
- L3 (diseño): aprobado sin cambios →
  `docs/superpowers/specs/2026-12-12-output-path-and-maximize-design.md` (D1-D7), con
  builder-check resuelto (8 puntos: picker de salida quitado, config ilegible no se
  reescribe, run_id intacto, fecha local, literales `limpia`/`merge`, chequeo de merge
  después del motor).
- L4 (plan + ejecución): plan en
  `docs/superpowers/plans/2026-12-12-output-path.md` (10 tasks, self-review con split
  de T5 en lógica/UI); el usuario eligió **subagent-driven** para la ejecución.
- L5 (pre-flight scan): 10 filas con rulings — ver
  `.superpowers/sdd/2026-12-12-output-path/progress.md` (dueño único del disparo de
  `GenerationSucceeded` en T4, `OutputPlan.country` en T3, `exists_today` en T5,
  `emit_merge_bundle` conservado en T7, pin sin umbral numérico en T9).
- L6 (cierre): la feature cerró con los gates finales en verde
  (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test --workspace --locked`): T10 **hecho** — README y operaciones
  describen `<ruta>\<fecha>\<país>\<limpia|merge>\`, el alerta de reemplazo
  del mismo día y el modal centrado; copy a español neutro y `result.svg`
  huérfano eliminado.
- L7 (revisión final de rama, 2026-12-14): whole-branch review sobre los 17 commits
  (`68efafc..7711e28`) → **Needs fixes** con S1-S8 todos ✅ y 3 Important (I1: fallos de
  escritura de merge no abren el modal; I2: copy "Generación completada" se mostraba
  también en merge; I3: README prometía el copy S3 para Merge con la carpeta borrada).
  Una sola fix wave (`8b73da6`) + un único re-review acotado → **los 3 ADDRESSED,
  0 Critical/Important nuevos**, gates re-verificados por el controlador (fmt/clippy/
  test = 0). Deuda FIX SOON triageada en el ledger del workspace y entregada al
  mantenedor en el mensaje de cierre.
