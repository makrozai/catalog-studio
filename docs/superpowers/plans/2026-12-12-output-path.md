# Output Path + Result Removal + Maximize Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Configurable output root that writes every generated XML into `<root>\<YYYY-MM-DD>\<PAÍS>\<modo>\` with a same-day conflict alert, replacing the Result view with a centered summary modal, plus a maximizable window whose layout reflows.

**Architecture:** `output_root` joins the existing portable-first `country-config.json`. A new `infrastructure::output_path` module plans the target folder (conflict + `_N` suffix) and writes atomically through the existing `RunDirectory` staging. `src/lib.rs` (composition root) resolves config → plan → write, and Slint only shows dialogs and status. The generation/merge engines never change; only Generate's state machine gains two transitions (D7).

**Tech Stack:** Rust 1.100.1, Slint 1.19.1, serde/serde_json, `rfd` for folder picking, `RunDirectory` for atomic writes.

**Spec:** `docs/superpowers/specs/2026-12-12-output-path-and-maximize-design.md` (decisions D1-D7 live there; the plan argues from it)

## Global Constraints

- Parity canónica intocable: los motores de generación/merge no cambian de bytes; los tests de paridad existentes no se modifican.
- `crates/application` no hace I/O; `crates/infrastructure` escribe; `src/lib.rs` compone.
- Literales en disco: países `NI` / `HN`; modos `limpia` / `merge`; carpeta de fecha `YYYY-MM-DD`, sufijo `_1`, `_2`, … (el `_N` va en la carpeta de **fecha**).
- Clave de conflicto = fecha + país + modo. `Replace` reescribe solo `fecha\país\modo` (la opción sin `_`); `New` usa la primera carpeta de fecha cuya `país\modo` no exista.
- Escritura atómica vía `RunDirectory` (staging + rename); staging único por proceso: `create(<date>\<country>, "{mode}-{pid}")` y `commit(mode)`.
- Un `country-config.json` ilegible **nunca** se reescribe (regla R4).
- Copy de UI en español neutro. El modal de resultado y el de conflicto van **centrados**, patrón About/Update, ancho ~520 px, compacto.
- Gates en cada task: `cargo fmt --manifest-path rust/Cargo.toml --check`, `cargo clippy --manifest-path rust/Cargo.toml --all-targets --locked -- -D warnings`, `cargo test --manifest-path rust/Cargo.toml --workspace --locked`.

## Review Focus

1. **Config ilegible → wipe (R4):** si `country-config.json` tiene JSON inválido, guardar `output_root` debe fallar sin tocar el archivo. → T1 test `set_output_root_refuses_to_overwrite_an_unreadable_file`.
2. **`Replace` sobre carpeta existente:** `RunDirectory::commit` rechaza un destino que ya existe (`COMMIT_FAILED`), así que Replace debe borrar `fecha\país\modo` antes del staging. → T3 test `replace_rewrites_an_existing_mode_folder`.
3. **Selección de `_N` mal calculada:** con `2026-12-12\HN\limpia` y `2026-12-12_1\NI\merge` ocupados, `New` para HN/limpia debe caer en `2026-12-12_1` (existe la fecha pero no esa clave), y una segunda corrida en `2026-12-12_1\HN\limpia` debe caer en `2026-12-12_2`. → T3 test `new_uses_the_first_date_folder_free_for_that_key`.
4. **Ruta no configurada o borrada:** Generar/Merge deben mostrar "Configura la carpeta de salida en Configuraciones" y no escribir nada. → T5 test `plan_today_reports_a_missing_root` + pin de copy en T5.
5. **Segunda corrida de Generate en la misma sesión:** sin las transiciones nuevas, el diálogo de conflicto de Generate es inalcanzable. → T4 tests `completed_and_failed_can_restart_the_flow` y `the_generate_flow_closes_its_state_machine`.
6. **Maximizar con anchos fijos:** al maximizar, la tabla de merge (~780 px) y los labels de Configuraciones (230 px) no deben quedarse pegados. → T9 verificación manual + pin de que la ventana declara la propiedad de redimensionar.

---

### Task 1: `output_root` global en `country-config.json`

**Files:**
- Modify: `rust/crates/countries/src/config.rs` (struct `CountryConfig` ~L84-89; helpers junto a `load_from_disk` L262 / `save_to_disk` L284)
- Test: `rust/crates/countries/src/config.rs` (`#[cfg(test)] mod tests`, ya existe ~L431)

**Interfaces:**
- Consumes: `load_from_disk() -> Result<Option<CountryConfig>, String>`, `save_to_disk(&CountryConfig) -> Result<PathBuf, String>`, `install(config)`.
- Produces: `CountryConfig.output_root: Option<String>` (serde `default` + `skip_serializing_if`), `pub fn output_root() -> Option<String>`, `pub fn set_output_root(value: Option<String>) -> Result<(), String>`.

- [ ] **Step 1: escribir el test fallido**

```rust
#[test]
fn output_root_round_trips_and_old_files_stay_valid() { /* guardar con Some("C:/cargas"), recargar, comparar;
    además: escribir `{"ni":{},"hn":{}}` a mano y assert que output_root() devuelve None */ }

#[test]
fn set_output_root_refuses_to_overwrite_an_unreadable_file() { /* archivo con JSON inválido en un path temporal:
    assert Err y los bytes del archivo quedan idénticos */ }
```

- [ ] **Step 2: correrlo y verlo fallar** — `cargo test --manifest-path rust/Cargo.toml -p catalog-countries output_root` → FAIL (campo inexistente).
- [ ] **Step 3: implementar** — campo en `CountryConfig` con `#[serde(default, skip_serializing_if = "Option::is_none")]`; `output_root()` lee del overlay instalado (`INSTALLED`) o de `load_from_disk()`; `set_output_root` hace `load_from_disk()` → `Err` ⇒ devuelve `Err` sin guardar (R4) → setea el campo → `save_to_disk`.
- [ ] **Step 4: correrlo y verlo pasar** → PASS.
- [ ] **Step 5: gates + commit** — fmt/clippy/test workspace; `git commit -m "feat(config): store the output root in country-config.json"`.

---

### Task 2: Tarjeta "Carpeta de salida" en Configuraciones

**Files:**
- Modify: `rust/ui/settings.slint` (nueva `SettingsCard` después de "Actualización")
- Modify: `rust/src/lib.rs` (`register_settings_callbacks` ~L1377: callbacks nuevos)
- Test: `rust/tests/ui_shell_tests.rs`

**Interfaces:**
- Consumes: `output_root()`, `set_output_root()` de T1; patrón de callbacks existente (`ui.global::<X>().on_*(...)` con `ui.as_weak()`).
- Produces: `SettingsState.output_root: string`, callbacks `pick-output-root()` y `clear-output-root()`, y el pin de copy "Configura la carpeta de salida en Configuraciones".

- [ ] **Step 1: test fallido (pin de fuente)** en `ui_shell_tests.rs`:

```rust
#[test]
fn the_settings_view_offers_the_output_root_picker() {
    // settings.slint debe contener: `output_root`, `pick-output-root`, "Carpeta de salida"
    // lib.rs debe contener: `on_pick_output_root` y `rfd::FileDialog` con pick_folder en ese callback
}
```

- [ ] **Step 2: correrlo y verlo fallar** — `cargo test --manifest-path rust/Cargo.toml --test ui_shell_tests the_settings_view_offers_the_output_root_picker` → FAIL.
- [ ] **Step 3: implementar** — card con la ruta actual (o "Sin carpeta configurada"), botón "Elegir carpeta" (`rfd::FileDialog::new().pick_folder()`), botón "Quitar"; al elegir, `set_output_root(Some(ruta))` **inmediato** (no depende del "Guardar" de reglas por país) y `set_status` en español; `set_output_root(None)` para quitar. Exponer `output_root` al cargar la vista (`load_settings_country` o al registrar).
- [ ] **Step 4: correrlo y verlo pasar** → PASS.
- [ ] **Step 5: gates + commit** — `feat(settings): pick the output root for generated xml`.

---

### Task 3: Planificador y escritor `infrastructure::output_path`

**Files:**
- Create: `rust/crates/infrastructure/src/output_path.rs`
- Modify: `rust/crates/infrastructure/src/lib.rs` (`pub mod output_path;` + `pub use`)
- Test: `output_path.rs` (`#[cfg(test)] mod tests`)

**Interfaces:**
- Consumes: `write_bundle`, `RunDirectory::create(root, run_id) -> Result<RunDirectory, RunDirError>` / `RunDirectory::commit(final_name) -> Result<PathBuf, RunDirError>` (L43/L72), `is_single_normal_component`.
- Produces (los usan T5 y T6):

```rust
pub enum OutputStrategy { Replace, New }
pub struct OutputPlan { pub dir: PathBuf, pub date_dir: PathBuf }
pub enum UpdateErrorReplacedBy: /* OutputError { RootMissing, InvalidComponent, Io(String) } con Display en español */
pub fn exists(root: &Path, date: &str, country: &str, mode: &str) -> bool;
pub fn plan(root: &Path, date: &str, country: &str, mode: &str, strategy: OutputStrategy)
    -> Result<OutputPlan, OutputError>;
pub fn write_run(plan: &OutputPlan, files: &[(String, String)]) -> Result<PathBuf, OutputError>;
```

- [ ] **Step 1: tests fallidos** (los tres primeros son el corazón del spec D3):

```rust
#[test] fn replace_targets_the_unsuffixed_date_folder();           // plan(Replace) → <root>/<date>/<country>/<mode>
#[test] fn replace_rewrites_an_existing_mode_folder();             // carpeta ya existe: write_run no falla y los archivos quedan reemplazados
#[test] fn new_uses_the_first_date_folder_free_for_that_key();     // fecha y fecha_1 ocupadas por otras claves → elige la primera libre
#[test] fn a_missing_or_empty_root_is_an_error();                  // "" y un path inexistente → OutputError::RootMissing
#[test] fn write_run_leaves_no_staging_directory_behind();         // no queda `.limpia-<pid>.tmp`
```

- [ ] **Step 2: correrlos y verlos fallar** — `cargo test --manifest-path rust/Cargo.toml -p catalog-infrastructure output_path` → FAIL.
- [ ] **Step 3: implementar `plan`** — valida que `country`/`mode`/`date` sean componentes normales únicos (mismo criterio que `is_single_normal_component`); `Replace` ⇒ `date_dir = root/date`; `New` ⇒ itera `date`, `date_1`, `date_2`… hasta encontrar uno cuya `<country>/<mode>` no exista; `RootMissing` si `root` está vacío o no es directorio. Crea `date_dir/country` con `create_dir_all`.
- [ ] **Step 4: implementar `write_run`** — si `plan.dir` existe, `remove_dir_all` (solo esa subcarpeta); `RunDirectory::create(plan.date_dir.join(country), &format!("{mode}-{pid}"))`, escribir `files` en `run.path()`, `run.commit(mode)`.
  *(el `country` viaja en `OutputPlan` como campo `country: String` para no recomputarlo)*
- [ ] **Step 5: correrlos y verlos pasar** → PASS.
- [ ] **Step 6: gates + commit** — `feat(output): plan the dated output folder and write runs atomically`.

---

### Task 4: Generate se puede repetir en la sesión (D7)

**Files:**
- Modify: `rust/crates/application/src/inspection_state.rs` (`transition` L60-69)
- Modify: `rust/src/lib.rs` (`on_confirm_generate` Ok arm ~L728-751, Err arm ~L752-755)
- Test: `rust/crates/application/tests/state_tests.rs`, `rust/tests/ui_shell_tests.rs`

**Interfaces:**
- Consumes: enum `InspectionState` / `InspectionEvent` existentes.
- Produces: transiciones `(Completed, SelectWorkbook) => WorkbookSelected` y `(Failed, SelectWorkbook) => WorkbookSelected`; `flow.inspection` queda en `Completed`/`Failed` tras cada corrida.

- [ ] **Step 1: test fallido en `state_tests.rs`**

```rust
#[test]
fn completed_and_failed_can_restart_the_flow() {
    // transition(Completed, SelectWorkbook) == Ok(WorkbookSelected)
    // transition(Failed, SelectWorkbook) == Ok(WorkbookSelected)
}

#[test]
fn the_machine_handles_two_runs_in_one_session() {
    // ValidationReady --ValidGenerate--> Generating --GenerationSucceeded--> Completed
    //   --SelectWorkbook--> WorkbookSelected --StartInspection--> Inspecting
    //   --InspectionFinished--> ValidationReady --ValidGenerate--> Generating
    //   --GenerationFailed--> Failed
}
```

- [ ] **Step 2: correrlo y verlo fallar** — `cargo test --manifest-path rust/Cargo.toml -p catalog-application` → FAIL.
- [ ] **Step 3: implementar los dos brazos** en `transition`.
- [ ] **Step 4: correrlo y verlo pasar** → PASS.
- [ ] **Step 5: test de cableado fallido en `ui_shell_tests.rs`**

```rust
#[test]
fn the_generate_flow_closes_its_state_machine() {
    // lib.rs contiene `InspectionEvent::GenerationSucceeded` exactamente 1 vez
    // y `InspectionEvent::GenerationFailed` exactamente 1 vez
}
```

- [ ] **Step 6: correrlo y verlo fallar** → FAIL (hoy no ocurre).
- [ ] **Step 7: implementar en `on_confirm_generate`** — brazo Ok: tras `set_run_state("Completed")`, `flow.borrow_mut().inspection = transition(actual, GenerationSucceeded)?` (guardar el resultado, ignorar el error con `let _ =`); brazo Err: ídem con `GenerationFailed`.
- [ ] **Step 8: correrlo y verlo pasar** → PASS; además `cargo test --workspace` verde (los tests existentes de `run_state` no cambian).
- [ ] **Step 9: gates + commit** — `fix(generate): close the state machine so a run can be repeated`.

---

### Task 5: `plan_today` y el error de ruta en Generate

**Files:**
- Modify: `rust/src/lib.rs` (`on_confirm_generate` ~L655-757, helper nuevo `plan_today`)
- Modify: `rust/ui/generate.slint` (mensaje en el bloque Failed ~L242)
- Test: `rust/tests/output_flow_tests.rs` (nuevo), `rust/tests/ui_shell_tests.rs`

**Interfaces:**
- Consumes: T1 `output_root()`, T3 `plan/write_run/exists/OutputStrategy`.
- Produces:
  - `pub fn plan_today(country: &str, mode: &str, strategy: OutputStrategy) -> Result<OutputPlan, OutputError>` en `lib.rs` (lee `output_root()`, fecha local con el mismo helper de fecha que ya usa `run_id` de merge, L975-979 — sin sumar dependencias).
  - `pub fn exists_today(country: &str, mode: &str) -> bool` en `lib.rs` (false si no hay ruta configurada; lo consume el chequeo de conflicto de T6).
  - Copy fijo: `"Configura la carpeta de salida en Configuraciones"`.
  - `GenerateState.error_code == "OUTPUT_ROOT_MISSING"` como señal de "falta configurar la ruta".

- [ ] **Step 1: test de la lógica (fallido)** en `rust/tests/output_flow_tests.rs`:

```rust
#[test]
fn plan_today_reports_a_missing_root();        // sin config → Err(RootMissing) y mensaje con "Configura la carpeta"
#[test]
fn plan_today_uses_the_configured_root();      // install(config con output_root=temp) → dir == temp/<fecha>/<país>/<modo>
```

- [ ] **Step 2: correrlo y verlo fallar** — `cargo test --manifest-path rust/Cargo.toml --test output_flow_tests` → FAIL (no existe `plan_today`).
- [ ] **Step 3: implementar `plan_today`** en `lib.rs` (fecha local con `std::time::SystemTime`/`chrono`-free: usar la fecha que ya calcula el flujo de merge o `time`-less helper compartido — elegir el helper de fecha ya usado en `lib.rs` para `run_id` de merge, L975-979, para no sumar dependencias).
- [ ] **Step 4: correrlo y verlo pasar** → PASS.
- [ ] **Step 5: test de UI (fallido)** en `ui_shell_tests.rs`: `the_generate_flow_reports_a_missing_output_root` — `lib.rs` contiene `OUTPUT_ROOT_MISSING` y `generate.slint` contiene el copy `"Configura la carpeta de salida en Configuraciones"`.
- [ ] **Step 6: implementar el camino de error** — en `on_confirm_generate`, **antes** de correr el motor: `plan_today(...)`; `Err(RootMissing)` ⇒ `set_run_state("Failed")` + `set_error_code("OUTPUT_ROOT_MISSING")` + el copy en `generate.slint`, y **no** avanzar la máquina ni escribir nada. (Escribir recién cuando hay ruta es T6.)
- [ ] **Step 7: correrlo y verlo pasar** → PASS.
- [ ] **Step 8: gates + commit** — `feat(generate): refuse to run without a configured output root`.

---

### Task 6: Diálogo de conflicto y modal de resultado (Generate)

**Files:**
- Create: `rust/ui/run_result.slint` (global `RunResultState` + componente `RunResultDialog`)
- Create: `rust/ui/conflict.slint` (global `ConflictState` + componente `ConflictDialog`)
- Modify: `rust/ui/main.slint` (importar/renderizar ambos, patrón About: backdrop + tarjeta centrada ~520 px), `rust/ui/generate.slint` (bloque Failed ya tiene el copy de T5), `rust/src/lib.rs` (`on_confirm_generate`)
- Test: `rust/tests/ui_shell_tests.rs`, `rust/tests/output_flow_tests.rs`

**Interfaces:**
- Consumes: T3 `plan/write_run/exists/OutputStrategy/OutputPlan`, T4 máquina arreglada, T5 `plan_today` y el copy de error.
- Produces:
  - `RunResultState { ok: bool, path: string, files: [string], summary: string, error: string }` + callbacks `open-folder()`, `close()`.
  - `ConflictState { pending: bool, path: string }` + callbacks `replace()`, `keep-new()`, `cancel()`; los tres ignoran la llamada si ya hay una operación en curso (guard `busy`, riesgo de doble click del spec).
  - El flujo completo de Generate: confirmar → (¿falta ruta? T5) → (¿existe conflicto? preguntar) → correr el motor → `write_run` → modal.

- [ ] **Step 1: pins fallidos** en `ui_shell_tests.rs`:

```rust
#[test]
fn the_run_and_conflict_dialogs_are_centered_overlays() {
    // run_result.slint declara `RunResultDialog` con `path` y `files`
    // conflict.slint declara `ConflictDialog` con `replace`, `keep-new`, `cancel`
    // main.slint los renderiza con backdrop (patrón About) y sin ancho libre
}
#[test]
fn the_generate_flow_asks_before_overwriting() {
    // lib.rs: `on_confirm_generate` consulta `exists` y setea `ConflictState`
}
```

- [ ] **Step 2: correrlos y verlos fallar** → FAIL.
- [ ] **Step 3: implementar los dos componentes Slint** (copiar el patrón del diálogo About: `if cond : Rectangle` con backdrop `#00000099`, tarjeta centrada de ancho fijo, `TouchArea` que absorbe clicks).
- [ ] **Step 4: cablear `on_confirm_generate`** — tras el chequeo de T5: `exists` ⇒ llenar `ConflictState` (path = `plan.dir`) y **esperar** (no correr el motor todavía); sin conflicto ⇒ plan `Replace` y seguir.
- [ ] **Step 5: callbacks del conflicto** — `replace` ⇒ `plan(Replace)`; `keep-new` ⇒ `plan(New)`; ambos cierran el diálogo, corren el motor, escriben con `write_run`, y abren `RunResultState` con `path`, `files` (nombres escritos) y `summary`; `cancel` ⇒ limpia el pendiente y vuelve a la vista de Generate sin escribir. Éxito ⇒ `GenerationSucceeded`; error de escritura ⇒ `GenerationFailed` + `RunResultState.error`.
- [ ] **Step 6: modal de resultado** — `open-folder` reutiliza `open_folder_command()` (L255); `close` solo cierra.
- [ ] **Step 7: correr workspace completo** → PASS; gates + commit — `feat(generate): alert before overwriting and show a centered run summary`.

---

### Task 7: Merge usa la ruta configurada (sin picker "Salida")

**Files:**
- Modify: `rust/src/lib.rs` (`on_apply` ~L948-1010, `push_merge_result` ~L406-432), `rust/ui/merge.slint` (L33 `output_dir`, L335-337 picker, L655 resumen, L671-673 gate, L703-732 tarjeta Completed), `rust/tests/*` (pins de `output_dir`)
- Test: `rust/tests/merge_bundle_tests.rs` (sin cambios de layout), `rust/tests/ui_shell_tests.rs`

**Interfaces:**
- Consumes: T5 `plan_today`, T6 `ConflictState`/`RunResultState`, T3 `plan`/`write_run`, `emit_merge_bundle(&bundle, root, run_id)`, `bundle.manifest.country`.
- Produces: `MergeState.output_dir` eliminado; el Apply queda habilitado con `MergeState.can_apply && MergeState.fecha != ""` + la ruta configurada empujada como propiedad (`MergeState.output_root_ready: bool`).

- [ ] **Step 1: test fallido (pin)** — `ui_shell_tests`: `the_merge_view_drops_the_output_picker` (`merge.slint` sin `output_dir`, sin `input_id: "output-dir"`; `lib.rs` sin `MergeState.set_output_dir`).
- [ ] **Step 2: correrlo y verlo fallar** → FAIL.
- [ ] **Step 3: quitar el picker y el gate** — borrar `output_dir` (L33, L335-337, L655), cambiar el gate de Apply (L671-673) a `can_apply && fecha != "" && output_root_ready`; `output_root_ready` se setea desde Rust al cargar la vista y al cambiar la config.
- [ ] **Step 4: reescribir `on_apply`** — calcular `fecha`/país **después** de `merge_manual` (país de `bundle.manifest.country`), mantener la stage en `Applying`, chequear `exists` → si hay conflicto, `ConflictState` con un plan pendiente de merge; al confirmar, `plan(...)` + `emit_merge_bundle(&bundle, plan.dir.parent(), "merge")`… **corrección**: como `emit_merge_bundle` hace su propio `RunDirectory`, llamarla con `root = <date>/<country>` y `run_id = "merge"` (o `"merge-{pid}"` y `commit` interno ya usa `run_id` como nombre final — verificar contra T3 y unificar: si `emit_merge_bundle` no permite separar staging del nombre final, usar `run_id = "merge"` y aceptar el staging `.merge.tmp` ya existente, documentándolo).
- [ ] **Step 5: modal en vez de "Ver resultado"** — al escribir, llenar `RunResultState` (path + archivos + resumen de decisiones aprobadas/rechazadas) y quitar el botón "Ver resultado" (L722-725).
- [ ] **Step 6: correr workspace** → PASS (los tests de layout de merge no cambian: siguen escribiendo a un temp con `run-1`); gates + commit — `feat(merge): write into the configured dated folder and drop the output picker`.

---

### Task 8: Eliminar la vista Result

**Files:**
- Modify: `rust/ui/main.slint` (rail L~206-211, `if ... ResultFlow` L274, imports/exports), `rust/ui/result.slint` (borrar), `rust/src/lib.rs` (`push_result` L267-297 → migrar su contenido al modal, `register_result_callbacks` L1282-1335, `ResultState`), `rust/tests/ui_shell_tests.rs`
- Test: `ui_shell_tests.rs`

**Interfaces:**
- Consumes: T6 `RunResultState` (ya reemplaza a `push_result`).
- Produces: sin `ResultState` ni `ResultFlow` en el árbol; el rail queda con 5 vistas.

- [ ] **Step 1: test fallido (pin)** — `the_result_view_is_gone`: `result.slint` no existe, `main.slint` no contiene `ResultFlow` ni `ResultState`, `lib.rs` no contiene `on_export_bundle` ni `register_result_callbacks`, `lib.rs` contiene `write_bundle(` **cero** veces (el escribir ahora vive en `output_path`).
- [ ] **Step 2: correrlo y verlo fallar** → FAIL.
- [ ] **Step 3: migrar lo que quedaba de `push_result`** (finding codes, notas, conteos) al resumen de `RunResultState` (T5) si T5 no lo cubrió aún.
- [ ] **Step 4: borrar** `result.slint`, entrada del rail, `ResultFlow`, `ResultState`, `register_result_callbacks`, `ExportPayload`/`last_export` si quedaron sin uso (dejar `write_bundle` exportado para los tests de paridad).
- [ ] **Step 5: reescribir los tests rotos** — `the_result_view_renders_every_bundle_section`, `the_result_view_offers_the_export_and_open_folder_actions`, `the_export_and_open_folder_are_wired_through_the_result_state`, `the_generate_state_exposes_the_fields_the_result_screen_needs` → reemplazarlos por equivalentes contra el modal.
- [ ] **Step 6: correr workspace** → PASS; gates + commit — `refactor(ui): remove the result view in favour of the run modal`.

---

### Task 9: Ventana maximizable y layout que se acomoda

**Files:**
- Modify: `rust/ui/main.slint` (L124-131), `rust/ui/merge.slint` (columnas de la tabla L473-529 y celdas L588-636, labels L71/L319/L327), `rust/ui/settings.slint` (labels L62, L86), `rust/ui/generate.slint` (segmentos L91/L98)

**Interfaces:**
- Consumes: propiedad de redimensionar de la ventana Slint (verificar el nombre exacto en Slint 1.19: `resizable` en `Window`; si `MaterialWindow` no lo expone, setearlo en `MainWindow` y comprobar que el maximize del titlebar funciona).
- Produce: tabla de merge con `horizontal-stretch` en vez de anchos fijos; labels de settings con ancho relativo (~25% del ancho, no 230 px fijos).

- [ ] **Step 1: pin de test (fallido)** — `ui_shell_tests::the_window_can_maximize_and_the_merge_table_reflows`: `main.slint` declara la propiedad de redimensionar; `merge.slint` no contiene anchos fijos de columna ≥ 200 px en la tabla de revisión.
- [ ] **Step 2: correrlo y verlo fallar** → FAIL.
- [ ] **Step 3: habilitar resize/maximize** en `MainWindow`.
- [ ] **Step 4: rehacer los anchos fijos** — columnas de la tabla con `horizontal-stretch: 1` proporcionado; labels de `FieldRow`/`ToggleRow` con ancho relativo; verificar diálogos centrados a 1160×720 y maximizados.
- [ ] **Step 5: verificación manual** — correr la app, maximizar, recorrer las 5 vistas y los 3 diálogos (About, conflicto, resultado); anotar cualquier desborde.
- [ ] **Step 6: gates + commit** — `feat(ui): maximize the window and let the layout reflow`.

---

### Task 10: Documentación y cierre

**Files:**
- Modify: `README.md` (quitar la vista Result de la descripción; documentar la carpeta de salida y la estructura), `docs/operations/ni.md`, `docs/operations/hn.md` (paso "Exportar" → flujo nuevo), `odd/tasks/<feature>.md` (ledger ODD con specs y log)

**Interfaces:**
- Consumes: todo lo anterior.

- [ ] **Step 1: actualizar README y operaciones** (estructura `<ruta>\<fecha>\<país>\<limpia|merge>`, alerta de reemplazo, modal de resultado).
- [ ] **Step 2: gates finales** — `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` → los tres en 0.
- [ ] **Step 3: commit** — `docs: describe the dated output folder flow`.
