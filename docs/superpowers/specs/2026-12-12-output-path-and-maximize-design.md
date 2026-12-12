# Diseño — Ruta de salida de XML, vista Result eliminada y ventana maximizable

Fecha: 2026-12-12 · Estado: borrador para aprobación del mantenedor · Rama prevista: `feat/output-path`

## Por qué

Hoy cada corrida obliga a elegir a mano una carpeta con un diálogo del sistema, y todo
queda **plano** en esa carpeta: no hay fecha, ni país, ni modo. Después hay que ordenar a
mano. El mantenedor quiere una ruta fija (por ejemplo `Documentos\cargas`) que se
configura una vez, y que la app escriba sola con la estructura
`fecha / país / modo`, pidiendo confirmación cuando ya hay algo generado ese día.

Al escribir solo en esa ruta, la vista **Result** (que hoy existe para "Exportar" y
"Abrir carpeta") pierde su razón de ser: se elimina y el resultado se muestra en la
vista que lo generó. De paso se habilita maximizar la ventana con un layout que se
acomode.

## Objetivos

- **G1** — Ruta de salida configurable desde Configuraciones, requerida para generar.
  Sin ruta, Generar/Merge muestran un error visible que dice que hay que configurarla.
- **G2** — Escritura en `<ruta>\<fecha>\<país>\<modo>\`, con `país ∈ {NI, HN}` y
  `modo ∈ {limpia, merge}`. Una misma fecha puede tener los dos modos y los dos países.
- **G3** — Conflicto = misma `fecha + país + modo` ya existente. La app pregunta:
  - **Reemplazar** → reescribe únicamente esa subcarpeta `fecha\país\modo`
    (la opción **sin** `_`); los demás países/modos del día quedan intactos.
  - **Generar nuevo** → usa la primera carpeta de fecha libre para esa clave:
    `2026-12-12_1`, `2026-12-12_2`, … (el `_N` va en la carpeta de **fecha**).
- **G4** — Eliminar la vista Result del todo (entrada del rail, navegación y
  `ResultState`). Al terminar de escribir, Generate y Merge abren un **modal centrado**
  y compacto con el resumen de lo generado: estado (ok/error), la ruta completa, el
  listado de archivos escritos y el botón "Abrir carpeta de salida".
- **G5** — Ventana maximizable con layout que se acomode al tamaño (sin anchos fijos
  que se queden pegados).

## No objetivos

- No cambiar el contenido ni el nombre de los XML (la paridad canónica es intocable).
- No migrar ni reorganizar carpetas ya exportadas a mano.
- No tocar el flujo de actualización in-app ni el legacy Python.
- No soporte macOS, ni carpetas con sincronización/lock de red (funciona si la ruta es
  de red, pero no se garantiza nada específico).

## Anti-objetivos (qué haría que esto sea un fracaso)

- Cambiar un solo byte de los XML generados respecto a los baselines.
- Dejar una carpeta a medias si algo falla a mitad de escritura.
- Pedir la ruta dos veces, o fallar en silencio cuando falta.

## Restricciones

- `crates/application` no tiene I/O; `crates/infrastructure` escribe; `src/lib.rs` es la
  raíz de composición. La **lógica de los motores** (generación, merge) no se toca —
  la paridad canónica es intocable —; lo único que cambia en `application` es cerrar
  la máquina de estados de Generate (D7), que es estados sin I/O.
- `country-config.json` ya resuelve su ubicación portable-first (junto al exe, y si es
  read-only cae a `%APPDATA%\Catalog Studio` / `XDG_CONFIG_HOME`). Se reutiliza ese
  archivo y esa búsqueda: no se agrega un segundo archivo de configuración.
- Un `country-config.json` ilegible nunca se trata como "sin configuración"
  (regla R4-silent-config-wipe).
- Escritura atómica: staging en un directorio temporal + commit, como ya hace merge
  con `RunDirectory`.

## Enfoques considerados

- **A (elegido) — resolver la ruta en el punto de composición.** `output_root` como
  campo global en `country-config.json`; un módulo nuevo de `infrastructure` con un
  **planificador** (qué carpeta usar, si hay conflicto, cuántos `_N` hay) y un
  **escritor** (reutiliza `write_bundle` y `RunDirectory`); `lib.rs` resuelve, pregunta
  y escribe. Costo: un módulo nuevo testeable. Beneficio: la lógica de rutas vive en un
  solo lugar y los motores no se enteran.
- **B (descartado) — puerto `OutputPlanner` en `application`.** Puro hexagonal, pero
  hoy hay un solo consumidor, los motores no escriben y el repo ya llama a
  `write_bundle` desde `lib.rs`. Serían capas nuevas para un caso de uso.
- **C (descartado) — que los motores escriban solos.** Rompe la regla de que
  `application` no tiene I/O.

## Decisiones ya tomadas

| # | Decisión |
|---|---|
| D1 | La ruta vive en `country-config.json` como campo **global** (no por país). |
| D2 | Estructura `<ruta>\<fecha>\<país>\<modo>\`. |
| D3 | Conflicto por `fecha + país + modo`. Reemplazar reescribe solo la opción sin `_`; "generar nuevo" usa `_1`, `_2`, … en la carpeta de **fecha**. |
| D4 | Vista Result eliminada por completo; el resultado se muestra en un **modal centrado y compacto** en Generate y Merge. |
| D5 | Maximizar la ventana y acomodar el layout. |
| D6 | El modal de resultado es un componente único compartido: estado + ruta completa + resumen corto de archivos/findings + "Abrir carpeta de salida"; no reemplaza a Result mostrando todo, confirma que se escribió bien y dónde. |
| D7 | Se corrige la máquina de estados de Generate para poder repetir la corrida en la misma sesión (habilita G3 en Generate). |

## Cómo se construye

### 1. Configuración

- `CountryConfig` gana `output_root: Option<String>` con `#[serde(default, skip_serializing_if = "Option::is_none")]`.
  Los archivos viejos siguen siendo válidos (campo ausente = None) y los binarios viejos
  ignoran el campo extra.
- Nuevos helpers: `output_root()` (lectura del overlay instalado) y
  `set_output_root(Option<String>)` que reutiliza `save_to_path` (tmp + rename).
- **Config ilegible**: si `country-config.json` existe pero no se puede leer, la app ya
  muestra el error y **no instala overlay**. En ese estado `output_root()` devuelve
  `None` y `set_output_root` **se niega a guardar** (mismo criterio que el "Guardar"
  actual: nunca se reescribe un archivo que no se pudo leer). El usuario ve el error
  del config, no "configurá la ruta". Esto evita volver a producir el wipe R4.
- La Configuraciones muestra una tarjeta "Carpeta de salida" con la ruta, un botón
  "Elegir carpeta" (`rfd`) y guardado **inmediato** al elegir (no depende del
  "Guardar" de las reglas por país, que es otro flujo).

### 2. Módulo `infrastructure/src/output_path.rs`

```rust
pub enum OutputStrategy { Replace, New }
pub struct OutputPlan { pub dir: PathBuf, pub existed: bool }

/// Resuelve la carpeta destino para (fecha, país, modo) aplicando la
/// estrategia; `existed` avisa si ya había algo generado.
pub fn plan(root: &Path, date: &str, country: &str, mode: &str,
            strategy: OutputStrategy) -> Result<OutputPlan, OutputError>;

/// true si ya existe `<root>\<fecha>\<país>\<modo>` (para decidir si hay
/// que preguntar).
pub fn exists(root: &Path, date: &str, country: &str, mode: &str) -> bool;

/// Escribe la corrida completa (XML + artifacts + manifest) de forma atómica
/// dentro de `plan.dir`, reutilizando RunDirectory para el staging.
pub fn write_run(plan: &OutputPlan, files: &[(String, String)],
                 artifacts: &[(String, String)], manifest: &str)
                 -> Result<PathBuf, OutputError>;
```

- `plan(..., Replace)` → `<ruta>\<fecha>\<país>\<modo>` (borra lo que haya ahí).
- `plan(..., New)` → prueba `<ruta>\<fecha>`, `<ruta>\<fecha>_1`, `_2`… y devuelve el
  primero cuya `país\modo` **no** exista.
- Errores propios (`OutputError`): `RootMissing` (ruta no configurada / borrada),
  `NotADirectory`, `Io`. El UI los traduce a mensajes en español.

### 3. Flujos Generate y Merge

- **Generate** (`on_confirm_generate`): si no hay `output_root` → estado de error
  "Configurá la carpeta de salida en Configuraciones" y no se escribe nada. Si lo hay →
  `exists` → si es true, mostrar el diálogo de conflicto (Reemplazar / Generar nuevo);
  si no, `plan(Replace-equivalente)` y escribir directo. Resultado inline:
  "Guardado en \<ruta\>" + "Abrir carpeta de salida".
  **Requisito previo (D7)**: hoy la máquina de estados de Generate queda clavada en
  `Generating` (nunca se dispara `GenerationSucceeded`) y no permite una segunda
  corrida sin reiniciar la app. Se corrige para que `on_confirm_generate` cierre el
  ciclo, habilitando repetir la corrida y alcanzar el diálogo de conflicto de G3
  dentro de la sesión (ver §6 para sus tests).
- **Merge** (`on_apply`): el país solo se conoce **después** de que el motor corre
  (sale de `bundle.manifest.country`, nunca se adivina), así que el chequeo de
  conflicto va después del cálculo y antes de escribir: el motor corre, se pregunta
  y recién ahí se escribe. La stage se mantiene en `Applying` mientras el diálogo
  está abierto; si el usuario cancela, se vuelve a la revisión sin escribir nada.
  En lugar de la carpeta `merge-<fecha>-<contador>` se usa
  `RunDirectory::create(<ruta>\<fecha>\<país>, modo)` para reutilizar el staging
  atómico existente sin cambios en `merge_emit`. **El `run_id` del manifest no
  cambia**: solo cambia la carpeta, el contenido de `manifest.json` queda idéntico
  al de hoy.
- Los dos flujos comparten el helper de decisión en `lib.rs` para no duplicar la
  lógica de conflicto.
- **Fecha de la carpeta**: para los dos flujos es la fecha **local del momento de
  generar** ("si el mismo día se genera"). En merge los XML de adentro siguen llevando
  la `fecha` que escribió el usuario en el formulario: carpeta y contenido pueden
  diferir y está bien, responden a cosas distintas.

### 4. UI

- **Result fuera**: se quita la entrada del rail, `if ... : ResultFlow {}`,
  `ResultState` y sus callbacks. Los tests que la pinnean se reescriben contra el
  estado inline de Generate/Merge.
- **Merge**: se quita el input "Salida" (`output_dir`) del formulario: merge escribe
  en la ruta configurada como cualquier otro flujo. La validación de "¿hay ruta?"
  vive en Rust y se empuja a la UI como propiedad (Slint no lee `country-config.json`).
- **Generate/Merge**: al confirmar la escritura se abre un **modal centrado**
  (mismo patrón que About / Update: backdrop + tarjeta centrada, ancho fijo
  razonable ~520 px, que no ocupe toda la ventana) con:
  - estado `✅ Guardado` o `⚠️ Error` (con el mensaje),
  - la **ruta completa** de la carpeta generada (con wrap; es lo que verifica
    "que se generó en la ruta elegida"),
  - el **resumen compacto** de lo generado: conteo de archivos + la lista corta
    (`master`, `sales`, pricebooks, `inventory`…) y los findings/conteos que Generate
    ya calcula (en Merge, además el resumen de decisiones aprobadas/rechazadas),
  - botón "Abrir carpeta de salida" y "Cerrar".
  El modal es un solo componente compartido por las dos vistas.
- **Configuraciones**: tarjeta "Carpeta de salida" (ver §1).

### 5. Maximizar y layout

1. Verificar el comportamiento actual de la ventana (Slint/Winit: si ya es redimensionable
   y el maximize del titlebar funciona) y habilitar `resizable`/maximizable si la
   propiedad existe en la versión de Slint usada.
2. Auditar y corregir anchos fijos para que se estiren:
   - tabla de revisión de merge (~780 px de columnas fijas) → columnas con proporción /
     `horizontal-stretch`;
   - labels de Configuraciones (`FieldRow`/`ToggleRow` 230 px) → ancho relativo;
   - diálogos centrados con ancho fijo (ok: se centran, pero revisar que el contenido
     no se corte en ventanas chicas).
3. Los diálogos y el rail quedan como están (el rail es fijo por diseño).

### 6. Tests

- **Nuevos**: `output_path` (conflicto, `_N`, Replace, errores de raíz), config
  round-trip de `output_root`, un test de flujo Generate-con-ruta y otro sin-ruta
  (mensaje de error), la máquina de estados de Generate corriendo **dos** corridas
  seguidas en la misma sesión (D7), y el modal de resultado mostrando ruta + resumen
  tras una escritura exitosa.
- **Reescribir**: `ui_shell_tests` (hoy pinnea `on_export_bundle`, `ResultState` y
  "un solo `write_bundle(`"), `e2e_generation_tests` (nombres y rutas planas),
  `merge_bundle_tests` (layout `root/<run_id>`).
- **No tocar**: los tests de paridad canónica (escriben a temp directo con
  `write_bundle` y no pasan por la UI).

### 7. Documentación

- README: quitar la descripción de la vista Result; documentar la carpeta de salida.
- `docs/operations/ni.md` y `hn.md`: actualizar el paso "Exportar" por el flujo nuevo.

## Riesgos y mitigaciones

| Riesgo | Mitigación |
|---|---|
| Dos instancias generando a la vez en la misma clave | Staging con nombre único (sufijo de proceso/pid) en vez del `.tmp` fijo actual; el commit final es un rename. |
| La ruta configurada desaparece (disco externo, red) | `OutputError::RootMissing` → mensaje claro, nada escrito. |
| Escritura parcial por error a mitad de corrida | Staging + commit (ya existe en `RunDirectory`). |
| Ruta con `\` final, caracteres inválidos o muy larga | Normalizar al guardar desde `rfd` y devolver `Io` con el path en el mensaje. |
| Romper los tests de paridad | Los motores no cambian; solo cambia *dónde* escribe `lib.rs`. |
| Fecha distinta por huso horario a medianoche | Se usa la fecha local en el momento de generar; se documenta. |
| El diálogo de conflicto se responde dos veces (doble click) | Estado `busy` en el diálogo, igual que el update. |

## Preguntas del builder-check, resueltas

- **P1 (qué sobrevive de Result)** → **D6**: modal centrado y compacto con el resumen
  de lo generado y la ruta; no se mueve el catálogo completo de Result a las vistas.
- **P2 (repetir Generate en la misma sesión)** → **D7**: se corrige la máquina de
  estados; sin eso G3 no es alcanzable para Generate dentro de la sesión.

## Llamadas que hizo el revisor y quedaron resueltas acá

| Punto del revisor | Resolución |
|---|---|
| ¿Se quita el picker "Salida" de Merge? | Sí, se quita: merge escribe en la ruta configurada (§4). |
| ¿Qué hace un `country-config.json` ilegible con `output_root`? | Error visible del config + `set_output_root` se niega a guardar (§1). |
| ¿Cambia el `run_id` del manifest de merge? | No: solo cambia la carpeta, `manifest.json` queda igual (§3). |
| ¿Con qué `fecha` se arma la carpeta de merge? | Fecha local al generar, para los dos flujos (§3). |
| Literal de la carpeta de modo | `limpia` y `merge` en español en disco; por dentro el código sigue diciendo `clean` (§G2). |
| Momento del chequeo en merge | Después del motor y antes de escribir, con stage en `Applying` (§3). |

## Lo que queda a cargo del builder

- Confirmar la API exacta de Slint 1.19 para `resizable`/maximizable y aplicarla.
- Texto final de los mensajes en español (conflicto, error de ruta, "Guardado en").
- Decidir si "Abrir carpeta de salida" también aparece en el bloque de resultado de
  Merge además del reporte de decisiones (asumido que sí).
