# Feature: corrección de deuda técnica (19 ítems en dos features + preexistentes)

Objetivo: corregir toda la deuda técnica identificada en el reporte del 2026-12-14:
los ítems de `output-path` (v0.3.0), los de `auto-update` (v0.2.2) y dos preexistentes,
sin regresiones y con los gates en verde por lote.
Rama: `fix/tech-debt` (se crea desde `main`). Estrategia de entrega: `ask-on-risk`.
Test runner: `cargo test --manifest-path rust/Cargo.toml --workspace --locked`
(+ `cargo fmt --check` y `cargo clippy --all-targets --locked -- -D warnings`).
Ejecución: secuencial, un implementer + un verifier por lote (los lotes se solapan en
`lib.rs` y `update.rs`, por eso no van en paralelo).

## Specs

Cada ítem se verificó en el código el 2026-12-14 antes de entrar acá.

### S1 — Lote 1: riesgo de datos/usuario

- **D1 (antes A2)** `Replace` borra la carpeta destino **antes** de que la escritura
  confirme (`output_path.rs` y `lib.rs:1373`): si el write falla, se perdió la corrida
  anterior del día. Contrato: guardar la carpeta existente aside (rename), escribir el
  staging, commitear, y recién entonces borrar la aside; ante cualquier error, restaurar
  el aside. La escritura sigue siendo atómica (staging + rename) y `Replace` sobre
  carpeta existente debe quedar **sin pérdida** cubierta por un test del camino de falla.
- **D2 (antes A6)** `remove_dir_all` directo en `lib.rs:1373` sale de la capa de
  composición: la remoción vive en un helper de `infrastructure::output_path`.
- **D3 (antes A1)** Modal de resultado con alto fijo 560 px y listas sin tope
  (`main.slint:495`, `run_result.slint`, 0 `ScrollView`): las listas (archivos, códigos,
  notas) se scrollean o se limitan, y **estado + botones quedan siempre visibles**.
  Corridas grandes no deben recortar "Abrir carpeta de salida".
- **D4 (antes B5)** El bump de versión antes del tag es solo un comentario: agregar un
  paso en `.github/workflows/release.yml` que **falle el release** si el tag `vX.Y.Z`
  no coincide con `rust/Cargo.toml` (se saltea en `workflow_dispatch`, donde `VERSION=dev`).

### S2 — Lote 2: correctividad latente

- **E1 (antes A4)** `exists()` en `output_path.rs` hace `join` sin validar componentes
  (path-traversal latente en API pública): valida igual que `plan` (componente normal
  único) y devuelve `false`/error ante entradas inválidas, con test.
- **E2 (antes A5)** Tercera copia privada de `is_single_normal_component`
  (`output_path.rs:135`): unificar con las de `xml_write.rs`/`run_dir.rs` vía un
  `pub(crate)` compartido, sin tocar el comportamiento de `run_dir.rs`.
- **E3 (antes B3)** Staging del updater con nombre predecible en `%TEMP%`
  (`catalog-studio-update-<asset>`): sufijo no adivinable (pid + aleatorio) manteniendo
  la limpieza posterior.
- **E4 (antes B6)** `cleanup_stale_update` duerme hasta 600 ms en el arranque síncrono:
  la espera sale del camino crítico de arranque (sin bloquear el primer paint).

### S3 — Lote 3: limpieza

- **F1 (antes A7)** `callback show-result()` muerto en `merge.slint:59` + su pin
  (`ui_shell_tests.rs:299`): borrar ambos.
- **F2 (antes A8)** Celda `result` de `FlowState` escrita y nunca leída
  (`lib.rs:594, 882`): eliminar el campo y sus parámetros.
- **F3 (antes A9)** Contadores E/W/I duplicados en el modal de generate (línea de
  resumen + línea migrada): mostrarlos una sola vez.
- **F4 (antes A10)** Resumen de merge muestra la raíz configurada en vez de la carpeta
  fechada real: mostrar `<ruta>\<fecha>\<país>\merge`.
- **F5 (antes A11)** `release_page_url()` sin uso (`update.rs:252`): borrarla o
  cablearla a una acción real; si se borra, su test y el re-export también.
- **F6 (antes A12)** Typo pre-existente "Configurala" (`generate.slint:111`).
- **F7 (antes B7)** Test "Más tarde" del diálogo de update tautológico
  (`update_state_tests.rs`): pasarlo a aserciones que fallen si se borra el re-arm.

### S4 — Lote 4: test/observabilidad

- **G1 (antes B1)** El gate S5 (verificar SHA-256 antes de instalar) no tiene ningún
  test determinista porque `run_update` usa un agente y URLs fijas: introducir un seam de
  transporte inyectable y tests que prueben sin red (i) hash distinto ⇒ aborta antes de
  aplicar, (ii) sin entrada en `SHA256SUMS.txt` ⇒ aborta, (iii) tag cambiado ⇒ aborta.
- **G2 (antes B2)** El check automático de updates traga todo error sin señal
  (`apply_check_outcome` con `announce=false`): persistir el último error de check
  (patrón marker ASCII ya usado en esta feature) y mostrarlo en el próximo arranque.
- **G3 (antes B4)** El `.old.exe` se borra en el primer arranque sin validar la versión
  nueva: la limpieza pasa a ser diferida y condicionada a un marcador de salud escrito
  tras el primer paint; si la versión nueva no llega a pintar, el binario viejo queda
  para recuperación manual (el rollback automático total queda fuera de alcance y se
  documenta).
- **G4 (antes A3)** Extraer el registro de callbacks de conflicto/result de
  `register_generate_callbacks` (`lib.rs` ~1986 líneas) a funciones propias, sin cambio
  de comportamiento y con los pins actualizados.

### S5 — Preexistentes (fuera de las dos features)

- **H1** Entity strips de merge con labels recortados verticalmente (pre-existente).
- **H2** Nota de drop-shadow de Slint en la salida de `clippy` (pre-existente, no
  bloquea): verificar que sale de la librería vendida y dejarla documentada, sin
  suppressions nuevas salvo que sea inevitable.

## Tasks

Ruta de todos: **delegada** (contexto del controlador largo; implementer + verifier por
lote, en secuencia por el solape de archivos).

- T1 — S1 (D1-D4): lote 1, datos/usuario — **hecho** (commits `a8a8049`, `d5fb443`,
  `88ce013`, `ba9e9fa`; verifier: **Approved**,0 Critical/Important).
  - Minors parked: (a) `discard()` fallido tras commit exitoso muestra modal de error
    aunque la corrida nueva quedó (patológico, se autocura en el próximo `take`);
    (b) crash entre `take` y commit deja un `.stash` huérfano (data-safe pero visible
    en la carpeta del día); (c) scroll del modal verificado estructuralmente, falta
    mirada visual con rueda; (d) scratch `lot1-d4-check.ps1` eliminado por el controlador.
- T2 — S2 (E1-E4): lote 2, correctividad latente — **hecho** (commits `45a6c4d`,
  `1e6f519`, `945bcf5`; verifier: **Approved**,0 Critical/Important).
  - Minors parked: (a) el pin E2 solo escanea `src/*.rs` de primer nivel (no recursivo);
    (b) el pin E4 acota `body` hasta EOF, no hasta el fin de la función (falla ruidosa,
    no en falso); (c) `exists()` sigue sin validar `root` (alcance de E1, pre-existente,
    ya pinneado).
- T3 — S3 (F1-F7): lote 3, limpieza — **hecho** (commits `0a33891`, `4efe748`,
  `94511c5`, `bb6296e`; ruling F4b: `MergeState.output_root` sin lector eliminado;
  verifier: **Approved**,0 Critical/Important).
  - Minors parked: (a) el mensaje de `bb6296e` no menciona el cambio visible de F3 y
    se etiquetó `refactor`; (b) pin de F3 se evade con inline capture (`{errors} errores`);
    (c) el preview F4 se calcula al push (una app abierta ayer muestra ayer — display only);
    (d) los pins de F7 acotan al cuerpo de `apply_check_outcome`; (e) observación
    pre-existente: merge muestra "0 errores · 0 advertencias · 0 avisos" en el modal;
    (f) los dos generadores de `generate.slint` tienen líneas de conteo en estados distintos.
- T4 — S4 + S5 (G1-G4, H1-H2): lote 4, test/observabilidad + preexistentes — **hecho**
  (commit `b7b49f3`; verifier: **Approved**,0 Critical/Important).
  - Minors parked: (a) doc de `take_check_failure` dice "siempre remueve" y un `read`
    fallido deja el archivo; (b) precedencia de marcadores (install gana, check queda
    diferido) documentada pero sin pin; (c) los nuevos `pub fn` no están en el re-export
    plano de `infrastructure/src/lib.rs`; (d) "lib.rs achica" vale para la función
    extraída (−106) y no para el archivo (+58 por G2/G3); (e) el status del check fallido
    queda en la línea tras un éxito silencioso (consistente con S1, mismo patrón que el
    marker de install); (f) H1 verificado por sonda de geometría, falta pasada visual.
  - **Sondeos autorizados al verificador** (tests only, sin producción): pin de que
    `ui()` registra los callbacks extraídos; pin de que `spawn_update_check` escribe el
    status exactamente una vez (el mensaje del check silencioso no se borra); pin de
    no-colisión de los tres marcadores ASCII.
- **H2 (origen de la nota de Slint, para el registro):** sale de
  `i-slint-compiler-1.19.1/passes/lower_shadows.rs:79`, disparado por el
  `elevation.slint` **vendido** en `rust/assets/material/material-1.1.0/…/elevation.slint:15-30`
  (`outer_shadow` recibe `drop_shadow_*` desde `states` sin `background`). Copia byte-
  pinneada: no se edita, no se agrega suppressión.
- **Verificación final de rama** (2026-12-14, `ec2aee4..07f76f9`): **Approved for
  merge** — S1-S5 todos ✅, cross-lot limpio (sin dangling refs, sin lógica
  reintroducida, pins de ancla re-apuntados, aritmética de tests369→386 verificada),
  **0 Critical / 0 Important**. Triage: **FIX BEFORE MERGE: ninguno**; FIX SOON = T1(a)
  discard-failure reporta error con corrida ya landed, T1(b) `.stash` huérfano cross-pid,
  T3(b) pin de F3 evadible con inline capture, T4(a) doc de `take_check_failure`; el
  resto KEEP. Minors de la revisión final: string de error de restore duplicado entre
  lotes, preview F4 sin `fecha_1`/país (display-only), pin de H2 solo en commit, pin de
  `on_open_folder`/`on_close` whole-file.

- **Tanda FIX SOON + verificación** (2026-12-14, `60d1664..a1be2a4`): los4 ítems
  **ADDRESSED**, pero la verificación acotada encontró **1 Important nuevo**: la gracia
  de10 min del sweep de stashes mide el mtime del **contenido** y `rename` preserva el
  mtime original (sonda del verificador: rename no toca LastWriteTime), así que un
  stash parkiado desde una corrida **vieja** parece stale al instante y el sweep puede
  borrar el stash **vivo** de una instancia concurrente → `restore` falla y la corrida
  anterior queda irrecuperable. Ruling: estampar el park time en el **nombre**
  (`.{mode}-{pid}-{epoch}.stash`) y comparar el sweep contra ese epoch; el test debe
  ejercitar el park real (rename de una carpeta con mtime viejo), no un `create_dir_all`
  con mtime actual. También el aviso de merge prometía "en la próxima corrida" para un
  leftover fresco → ajustar el copy.
- **Fix round del park-time (2026-12-14, `a1be2a4..84c000a`): ADDRESSED,0 breakage
  nuevos.** Stash `.{mode}-{pid}-{epoch}.stash`, sweep por epoch vs gracia (mtime
  fuera), test del park real con mtime forzado a2000-01-01 + huérfano de epoch viejo
  fabricado, aviso corregido y pinneado. Verificador: ningún otro código parsea el
  nombre viejo, `restore`/`discard` usan el path devuelto, `saturating_sub` cubre clock
  skew futuro. Advisory: stashes con nombre viejo (pre-fix) nunca se barren — deliberado
  y documentado (el sweep es de esta misma rama no liberada).
- **Estado final de `fix/tech-debt`:**19 ítems +3 sondeos +4 FIX SOON +1 fix round, todos
  verificados; verificación final de rama Approved; gates `fmt`/`clippy -D warnings`/
  `test --workspace --locked` =0 con**386+ tests**; scratch limpio.

## Log

- L1 (petición original, verbatim): "ok ahora evaluemos toda la deuda tecnica para
  corregirla, primero dame un reporte"
- L2 (reporte):19 ítems vivos (12 de `output-path`,7 de `auto-update`,2 preexistentes)
  +1 confirmado ya cubierto (OpenSSL documentado en `README:62` y `Cargo.toml:13`);
  el usuario eligió "arranca con todos".
- L3 (ruling de ejecución): secuencial por lote (los lotes comparten `lib.rs`,
  `update.rs` y los `.slint`), un implementer + un verifier por lote; el diseño de cada
  ítem es el contrato escrito en S1-S4 de este documento.
