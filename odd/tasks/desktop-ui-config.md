# Desktop fixes & country configuration — Catalog Studio

Objetivo: icono correcto en las tres capas del despliegue, quitar GT no funcional, capa de configuración por país en runtime con vista "Configuraciones", e override internal/external de imágenes en Generate.
Rama: `main` (entregada hasta `6027a41`; este trabajo arranca sobre main — branch nuevo si el repo lo pide al commitear).
Runner: `cargo fmt --check` · `cargo clippy --all-targets --locked -- -D warnings` · `cargo test --workspace --locked` · capturas `slint-viewer -L material=<repo>/rust/assets/material/material-1.1.0/material.slint`.

## Specs

S1 — Icono del despliegue en las tres capas.
- Cita: "el app al desplegarse sin icono, en su lugar aparece nada, verifica esto deberia tener el icono correcto".
- Evidencia: cero `.ico` en el repo; `rust/build.rs` solo `slint_build::compile` (sin winres/embed_resource → `.exe` sin icono ni VERSIONINFO); `rust/src/lib.rs:1314-1331` y `rust/ui/main.slint` no setean el icono de ventana; `packaging/windows/installer.nsi` sin `Icon`/`MUI_ICON`/`DisplayIcon` ni argumento de icono en accesos directos (`:30-41`); `release.yml` no empaqueta ningún `.ico`.
- Aceptar: (a) `.ico` multi-tamaño generado a partir del logo de marca (`rust/assets/brand/Recurso 14.svg`, `#b342e8`) embebido como recurso del `.exe` en build Windows; (b) icono de ventana/taskbar seteado en runtime desde el logo; (c) instalador NSIS con icono de instalación, accesos directos y desinstalador + el `.ico` incluido en los assets del release.
- Asunción: el `.ico` se compone sobre un tile `#121016` (fondo neutro de la marca) porque el render del logo a16px sobre transparencia pierde legibilidad.

S2 — Quitar GT de la vista Generate.
- Cita: "en generar catalogos veo GT pero creo que no lo trabajamos o si? si no esta funcional sacalo".
- Evidencia de no-funcional: `generate_clean.rs:60-64` `UNSUPPORTED_COUNTRY`, `master.rs:54-56`, `sales.rs:15-17`, `template.rs:45` `COUNTRY_BLOCKED`, `template_spec` `None` (`countries/src/lib.rs:35-39`), merge excluye GT (`merge_bundle.rs:127`), `fixtures/gt/STATUS.md:1-6` registra la decisión del usuario de descartarlo.
- Aceptar: el botón GT desaparece de `generate.slint`; se conservan sin cambio el dominio `Country::Gt`, los gates `UNSUPPORTED_COUNTRY` y sus tests (contrato: un GT inyectado por código sigue siendo rechazado con ese error).

S3 — Vista "Configuraciones" que administra los valores en duro por país.
- Citas: "para generar los xml de cada pais se agregan datos en duro, esto por configuracion de cada uno" y "podemos tener una vista nueva de configuraciones? donde administremos todos estos valores en duro y podamos generar los proyectos con normalidad, asi en un futuro si hay algun cambio respecto a eso lo hacemos desde ahi".
- Inventario a exponer (todo el `Rules` de `rules.rs:17-113` por país): currency, catalog ids (master/sales), payment_term, fixed_option_price, prln_price, output_prefix, pricebook list/sale ids+suffixes, inventory list/allocation/default_instock/description/full_header/record, phone_pricing flag, image_base_path, image_external_url, image_check_url.
- Aceptar: capa de config en runtime — defaults embebidos = `NI_RULES`/`HN_RULES` actuales (byte-idénticos hoy), overlay desde `country-config.json` (escritura desde la vista); `rules_for` conserva firma y semántica por defecto (contrato de `rules.rs:14-15` intacto: sin archivo → valores actuales exactos); ubicación: junto al exe si es escribible, si no `%APPDATA%\Catalog Studio\country-config.json` (asunción, ver Log).
- Aceptar: nueva vista "Configuraciones" en el rail (6º item) con formulario por país para editar y guardar todos los valores; guardar re-aplica el overlay sin reiniciar; los flujos de generate/merge usan los valores vigentes.
- No-alcance: no se cambia ningún default actual; sin archivo la app se comporta idéntica a hoy (los292 tests lo garantizan).

S4 — Imágenes internal/external: default por país + override en Generate.
- Cita: "entiendo que para un pais las imagenes se se generan en internal y en la otra en external, esto que este marcado por default en cada uno pero que desde la generacion agregar una pestaña para que permita cambiarlo si es necesario".
- Evidencia: NI internal (`image_external_url: None`, `rules.rs:81`), HN external (CDN staging, `rules.rs:108-110`); `image_location()` `rules.rs:129-143`.
- Aceptar: en Generate, un selector con el default del país ya marcado (NI=Internal, HN=External) que permita cambiarlo para esa corrida; el cambio afecta solo esa generación (no reescribe la config guardada, salvo que se guarde desde Configuraciones).

S5 — Verificación y entrega.
- Gates completos + capturas de las vistas nuevas (rail con6 items, Configuraciones, Generate con selector de imágenes).
- Tests nuevos: round-trip de config (defaults == archivo ausente; overlay aplicado; save/load), contrato de que `rules_for` sin config devuelve byte-idéntico a `NI_RULES`/`HN_RULES`, y que GT ya no aparece en la vista.
- Commits work-unit convencionales en main; push/PR queda para decisión del usuario al cerrar (igual que el #12).

## Tasks

- T1 — S1 — done — commit `07871b1` (ico6 tamaños + recurso PE via winresource + icono de ventana + NSIS Icon/UninstallIcon/DisplayIcon + release.yml)
- T2 — S2 — done — commit `71a8798` (RED observado → remoción → GREEN36/36)
- T3 — S3 — done — commit `7dac25d` (overlay effective_rules + tri-state + persistencia + rename9 call sites + serde)
- T4 — S3 — done — commit `4b89cdf` (vista Configuraciones:6º item del rail, form21 campos, save→install, tests de contrato)
- T5 — S4 — done — commit `242456e` (selector Internal/External por corrida, default por país, External deshabilitado sin url)
- T6 — S5 — done — verificador (1 blocker corregido `c204cd1` + advisories `305c194`/`25826f5`) + review nativo aprobado y acknowledgeado (`5867967`, autoridad quemada)

## Log

L1 (verbatim): "ok primero algo reportado, el app al desplegarse sin icono, en su lugar aparece nada, verifica esto deberia tener el icono correcto, segundo quiero que verifique para generar los xml de cada pais se agregan datos en duro, esto por configuracion de cada uno, por ejemplo poner las imagenes como external o internal, esto en el proyecto legacy funcionaba bien. verifica todo esto ya que son configuracion por cada pais, podemos tener una vista nueva de configuraciones? donde administremos todos estos valores en duro y podamos generar lols proyectos con normalidad, asi en un futuro si hay algun cambio respecto a eso lo hacemos desde ahi. por otro lado, en generar catalogos veo GT pero creo que no lo trabajamos o si? si no esta funcional sacalo. entiendo que para un pais las imagenes se generan en internal y en la otra en external, esto que este marcado por default en cada uno pero que desde la generacion agregar una pestaña para que permita cambiarlo si es necesario. preguntame si es necesario. podemos crar una pagina en github pages donde solo tenga un input y valide el xlsx que se le suba que permita seleccionar el pais y se le permita subir el xlsx y en base a eso solo valide los campos y si estan correctamente llenados para usarlo en nuestra app de un verificado ok, si no esta en el formato correcto o hay errores como campos en blanco devuelva el reporte de mal formato y cuales son los errores."

L2: Mapeo (gentle-ai-explore) con evidencia: icono ausente en las3 capas (sin .ico, sin recurso Windows, sin icono de ventana, sin Icon en NSIS); Rules centralizado en rules.rs:17-113 con dispatch `_ => &NI_RULES` (:118-123); GT bloqueado en4 puntos y descartado por el usuario (fixtures/gt/STATUS.md); legacy = constantes por país en Python (misma semántica); contrato del validador en canonical.rs:3-52 + inspect.rs:11-81 (sin validación de blancos, sin Pages).
L3: Decisiones del orchestrador: (a) config JSON con defaults embebidos, ubicación exe-dir si escribible si no AppData; (b) blank = error en columnas requeridas, warning en opcionales (asunción marcada); (c) orden icono → GT → config → override → validador; (d) GT: solo se quita el botón, dominio y gates intactos.

L4: T1 evidencia: ICO6 entries (16/32/48/64/128/256)18241 B verificado estructuralmente; ExtractAssociatedIcon ≠ icono genérico del sistema + esquina (18,16,24)=tile; en runtime: título 'Catalog Studio' propagado + cluster púrpura13×8 en el taskbar; NSIS Icon/UninstallIcon/DisplayIcon + staging del .ico en release.yml (makensis no está local — lo valida el workflow). fmt/clippy/tests verdes.

L5: T2 evidencia: RED observado ("GT must not be offered in the generate picker",35/36) → remoción del SegmentItem GT → GREEN36/36. Commit `71a8798`.

L6: T3 evidencia: `effective_rules` = defaults+overlay; sin overlay es ptr-idéntico a `rules_for` (test) — contrato intacto (los tests ptr::eq siguen pasando). Dos bugs reales encontrados por los tests: (1) el tri-state `Option<Option<T>>` perdía el clear en el roundtrip (null→None) → `deserialize_tri_state` + `skip_serializing_if`; (2) carrera entre tests paralelos sobre el overlay global → Mutex de tests. Rename de9 call sites productivos a `effective_rules` + actualización del needle `catalog_countries::effective_rules` en ui_shell_tests. serde+serde_json al crate countries (lock actualizado; ya estaban en el árbol). Commit `7dac25d`. **Risk T3: item5** — serde/serde_json pasan a formar parte del binario shippeado (aditivo, mismas versiones del lock).

L7: T4 evidencia: vista Configuraciones con6º item del rail (pill activo verificado por píxeles en y380-422), form de21 campos en cards (labels mono + inputs + placeholders renderizados verificados), segmento NI activo, save → country-config.json + install inmediato (weak.upgrade idiom igual que el resto). Dos arreglos durante: binding loop por `width: root.width-242` → `horizontal-stretch`; `Country` es privado en catalog_countries → `catalog_domain::Country`. Test de contrato nuevo (settings + dispatch + export). Commit `4b89cdf`.

L8: T5 evidencia: override de imágenes seteado ANTES de `GenerateCleanCatalog::run_with` y limpiado al volver (None = default del país); `External` deshabilitado (opacity0.45 verificado por píxeles) cuando el país no tiene `image_external_url`; default preseleccionado por país vía `push_image_defaults` + callback `country-changed` (aditivo). Tests nuevos: flip a Internal solo en la corrida, External sin url queda internal. Nota: SegmentItem border-radius8→16 (consistencia con los chips FilterItem). Commit `242456e`. **Risk T4/T5: item6** — los cambios visuales no tienen cobertura automatizada (los contract tests de texto + capturas por píxeles son su mitigación) → verificador independiente al final de F1.

L9: Verificador independiente (S1/S2/S4/S5 MET; **S3 con1 blocker**): tras guardar `image_external_url` para NI el picker de Generate no se re-defaulteaba → la próxima corrida emitía internal pese a la config guardada y External quedaba bloqueado (`on_save` no llamaba `push_image_defaults`). **RED observado** ("picker must unlock after save") → fix en `on_save` (re-default para el país que muestra el picker) → **GREEN**. item5 **CLEAN** (lock: solo +3 aristas: serde/serde_json en countries + winresource;0 remociones/cambios de versión). Advisories corregidos: `.ico` como asset suelto del release (`305c194`), README sin Configuraciones + badge292→315 (`25826f5`). Pruebas adoptadas: `config_save_refresh_tests` (regresión del blocker) + `desktop_ui_config_probe` (7 probes del verificador); clippy atrapó2 issues en esos tests nuevos (corregidos en `c204cd1`). Recheck acotado al blocker: GREEN. Gates finales: fmt0 · clippy0 · test0 (315 passed) · countries×3 estable (15/15/15). Scratch del verificador removido. Commits de corrección: `c204cd1`, `305c194`, `25826f5`. No-reproducido aquí: probe de taskbar del verificador (desktop bloqueado en su entorno) — cubierto por la evidencia de L4 del orquestador.
