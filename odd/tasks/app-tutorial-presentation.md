# Tutorial presentación app (GH Pages /tutorial)

Presentación animada tipo PPT de toda la aplicacion Catalog Studio, publicada en
GH Pages en `/tutorial` junto al validador, con capturas reales paso a paso y
lenguaje fácil para una persona común.

## Specs

- **S1** — "debemos crear una presentacion en estilo ppt de toda la aaplicaion, en la cual debemos tener un indice en el cual veamos cada seccion de toda la app que construimos"
- **S2** — "en cada seccion de esta debemos describir el funcionamiento objetivo de estaseccion y como usarlo correctamente"
- **S3** — "todo esto debe ser con capturas, mostrando el paso a paso, visualizando todo el flujo correspondiente para generacion de los xml y tambien para configurar correctamente el app desde la seccion de configuracion"
- **S4** — "busca skills correspondientes para crear una presentacion intuitiva, descriptiva, que muestre correctamente todo. funcional, tambien animada, para ser mas facil el aprendizaje. con un lenguaje facil"
- **S5** — "esta presetnacion incluyela en nuestra pagina de gh pages, donde tenemos nuestro validador, en otra pagina aparte tipo /tutorial"
- **S6** — "ademas tambien en esta presentacion incluye el validador de gh pages que hicimos"
- **S7** — "todo debe tener objetivo, funcion solucion, etc todo lo necesario para que una persona comun entienda y pueda usar la aplicacion como un tutorial"
- **S8** (decisión del usuario en sesión): capturas con "Carpeta demo" (restaurar config real al final) y formato "Slides animados" (navegación flechas/clic, animaciones por slide).

## Tasks

- T1 — S1-S3,S8 — parent — búsqueda de skills de presentación (registry + web) y plan de capturas — commit: n/a
- T2 — S1-S3,S8 — parent — capturas reales: config carpeta demo, walk flows (Generate, Merge, Catalog, Deletion, Configuraciones), restaurar config — commit: n/a
- T3 — S1-S2,S4,S6,S7 — writer — deck animado + página /tutorial en `web/tutorial/` (índice, secciones con objetivo/función/cómo usar, capturas, sección del validador) — commit: pendiente
- T4 — S5-S6 — writer — reestructurar `pages.yml` (artifact = raíz validador + `tutorial/`), links cruzados validador↔tutorial, mantener test del validador — commit: pendiente
- T5 — S1-S7 — parent — verificación: test del validador, preview local de /tutorial, revisión de capturas — commit: n/a
- T6 — S5 — parent — entrega: push/PR y deploy de Pages (decisión del usuario) — commit: pendiente

## Log

- L1 — Petición original del usuario: "genial ahora empecemos una nueva tarea: debemos crear una presentacion en estilo ppt de toda la aaplicaion, en la cual debemos tener un indice en el cual veamos cada seccion de toda la app que construimos y en cada seccion de esta debemos describir el funcionamiento objetivo de estaseccion y como usarlo correctamente, todo esto debe ser con capturas, mostrando el paso a paso, visualizando todo el flujo correspondiente para generacion de los xml y tambien para configurar correctamente el app desde la seccion de configuracion. debemos mostrar todo correctamente. busca skills correspondientes para crear una presentacion intuitiva, descriptiva, que muestre correctamente todo. funcional, tambien animada, para ser mas facil el aprendizaje. con un lenguaje facil. esta presetnacion incluyela en nuestra pagina de gh pages, donde tenemos nuestro validador, en otra pagina aparte tipo /tutorial . ademas tambien en esta presentacion incluye el validador de gh pages que hicimos. todo debe tener objetivo, funcion solucion, etc todo lo necesario para que una persona comun entienda y pueda usar la aplicacion como un tutorial. preguntame si es necesario"
- L2 — Evidencia de exploración: GH Pages sirve `web/validator/` como raíz (`.github/workflows/pages.yml`: test `node web/validator/validate.test.mjs` antes de publicar; upload-pages-artifact path `web/validator`; trigger push a main con paths `web/validator/**` y `pages.yml`). Para `/tutorial` hay que subir un artifact combinado (raíz = validador, `tutorial/` al lado) y ampliar los paths del trigger. Validador: `web/validator/index.html`, `validate.js`, `validate.test.mjs`. Secciones de la app (rail): Generate, Merge, Catalog, Deletion, Configuraciones, Acerca de.
- L3 — Decisiones del usuario (ask): capturas con "Carpeta demo" (restaurar config real al final); formato "Slides animados" (flechas/clic + animaciones por slide).
- L4 — Decisión técnica: deck HTML/CSS/JS autocontenido (sin CDN) en `web/tutorial/`, servido en `/tutorial/` (carpeta → index.html); el validador queda en la raíz con link a /tutorial y el tutorial linkea al validador. Skills: registrar hallazgo de T1 aquí.
- L5 — Skills (T1): sin skill de presentación local. Mejores locales: archify (modo explainer/Story — páginas HTML animadas) + impeccable (craft frontend, motion, verificación visual). Web: `lewislulu/html-ppt-skill` ("HTML PPT Studio", 22.6k installs, presentaciones HTML estáticas con tokens/tema/animación — npx skills add) como referencia; decisión técnica: seguir archify+impeccable como guía principal y no instalar skills de terceros (evitar supply-chain), usando el html-ppt-skill solo como lectura de referencia si hace falta.
- L6 — Preparación T2: backup config real en Temp/country-config.json.real-backup; output_root → C:\Users\marco\OneDrive\Documentos\demo-tutorial (creada); shots → Temp\tutorial-shots; release rebuild 0.4.0 OK (34s).
- L7 — Capturas T2 (parcial, decisión del usuario "Entregar parcial"): 9 PNG en C:\Users\marco\AppData\Local\Temp\tutorial-shots\ con nombres 01..09: generate-inicial, pais-hn-external, selector-xlsx-dialogo, xlsx-seleccionado, validacion-ok, corrida-completada, resumen-generacion, dialogo-xlsx-archivo-elegido, merge-vista-inicial. Flujo Generate COMPLETO con archivos reales en demo-tutorial\2026-12-21\HN\limpia (7 archivos con artefactos). Pendiente para próxima sesión (PC quieta): capturas de Configuraciones (scroll), flujo Merge completo (inputs→preview→aprobar→aplicar), Catalog, Deletion, y Validador web (browser tool). NOTA: 09-merge muestra el note rojo "Configura la carpeta de salida" (push_output_root no lo refrescó en esa corrida) — recapturar o aclarar en el tutorial.
- L8 — Diagnóstico de input (sesión larga): el mouse inyectado (screen tool y mouse_event) dejó de llegar a la app después del primer clic tras cada relanzamiento, mientras el teclado inyectado siempre funcionó. Descartados: interferencia del usuario (test hands-off), PrintWindow como veneno único, scale DPI, modales ocultos, sesión bloqueada, wiggle de cursor, min/restore, LEFTUP suelto, foreground forzado. Era que funcionó:15:36-15:44 (Generate flow completo, todo inyectado). Protocolo para retomar: usar la receta que funcionó (screen tool launch + clics screen tool + capturas CopyFromScreen/BitBlt, evitar PrintWindow WM_PRINT) o que el usuario haga los clics físicos. Helpers en Temp: shot.ps1 (BitBlt por hwnd), real-click.ps1, click-app.ps1, pick-file.ps1 (WM_SETTEXT+BM_CLICK para diálogos), capture-window.ps1.
