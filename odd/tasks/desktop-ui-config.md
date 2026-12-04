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
- T2 — S2 — done — commit "feat(generate): remove the discarded GT country from the picker" (RED observado → remoción → GREEN36/36)
- T3 — S3 — pendiente — capa de config runtime (defaults + overlay JSON + save/load)
- T4 — S3 — pendiente — vista Configuraciones en el rail (formulario por país, guardar/aplicar)
- T5 — S4 — pendiente — selector internal/external en Generate con default por país
- T6 — S5 — pendiente — gates + capturas + commits

## Log

L1 (verbatim): "ok primero algo reportado, el app al desplegarse sin icono, en su lugar aparece nada, verifica esto deberia tener el icono correcto, segundo quiero que verifique para generar los xml de cada pais se agregan datos en duro, esto por configuracion de cada uno, por ejemplo poner las imagenes como external o internal, esto en el proyecto legacy funcionaba bien. verifica todo esto ya que son configuracion por cada pais, podemos tener una vista nueva de configuraciones? donde administremos todos estos valores en duro y podamos generar lols proyectos con normalidad, asi en un futuro si hay algun cambio respecto a eso lo hacemos desde ahi. por otro lado, en generar catalogos veo GT pero creo que no lo trabajamos o si? si no esta funcional sacalo. entiendo que para un pais las imagenes se generan en internal y en la otra en external, esto que este marcado por default en cada uno pero que desde la generacion agregar una pestaña para que permita cambiarlo si es necesario. preguntame si es necesario. podemos crar una pagina en github pages donde solo tenga un input y valide el xlsx que se le suba que permita seleccionar el pais y se le permita subir el xlsx y en base a eso solo valide los campos y si estan correctamente llenados para usarlo en nuestra app de un verificado ok, si no esta en el formato correcto o hay errores como campos en blanco devuelva el reporte de mal formato y cuales son los errores."

L2: Mapeo (gentle-ai-explore) con evidencia: icono ausente en las3 capas (sin .ico, sin recurso Windows, sin icono de ventana, sin Icon en NSIS); Rules centralizado en rules.rs:17-113 con dispatch `_ => &NI_RULES` (:118-123); GT bloqueado en4 puntos y descartado por el usuario (fixtures/gt/STATUS.md); legacy = constantes por país en Python (misma semántica); contrato del validador en canonical.rs:3-52 + inspect.rs:11-81 (sin validación de blancos, sin Pages).
L3: Decisiones del orchestrador: (a) config JSON con defaults embebidos, ubicación exe-dir si escribible si no AppData; (b) blank = error en columnas requeridas, warning en opcionales (asunción marcada); (c) orden icono → GT → config → override → validador; (d) GT: solo se quita el botón, dominio y gates intactos.
