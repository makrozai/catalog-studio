# NI: generar XML desde el Sheet nuevo y preservar cambios de staging

Port de la generacion de NI al nivel de HN, leyendo el Sheet `1rWHw_0w1R182zzNgyis7ygY5xsGX9bwT1k-mLjALceY`,
y un paso automatico que fusiona en los XML generados las configuraciones de staging (`backup-ni/`).

## Specs

- S1 Fuente: "para que generes los archivos para NI la matriz sheet que usaremos sera esta https://docs.google.com/spreadsheets/d/1rWHw_0w1R182zzNgyis7ygY5xsGX9bwT1k-mLjALceY/edit?gid=1055893099#gid=1055893099 genera los xml correctamente."
- S2 Paridad con HN: "actualmente funciona bien con el avance que hicimos para HN, en su carpeta por separado y se compila excelente, ahora quiero que verifiquemos que funcione similar para NI". Las mejoras genericas de HN (deduplicado, `.copy()`, formateo de precios, filtro de arbol, indentado, resumen) se aplican a NI.
- S3 Categoria de producto: el `CATEGORY_CODE` de la pestana de equipos viene vacio; se deriva de `CATEGORIA TELV2` / `SUBCATEGORIA TELV2` / `CATEGORIA TERCER NIVEL` cuando esta vacio. Si la ruta derivada no existe en el arbol, se usan las asignaciones de staging de ese producto y se avisa.
- S4 Preservar staging: "quiero que compares esos xml con los que generes de ni, deberian ser similares, excepto por algunnos cambios que tiene staging recientes y deberiamos incluir esos cambios que se hicieron en nuestros xml generados para que no se pierdan esas configuraciones". Se preserva (decision L2): categorias de marca + asignaciones (incl. `classification-category`), SEO y textos (page-attributes de producto, alt/title de imagenes, display names `es-NI`, page titles y custom attributes de categorias como `showInMenu`, `cenCategoryTitle`), imagenes de staging.
- S5 Marcas: "en staging algunos productos estan relacionados con categorias de sus marcas, debemos verificar eso en nuestros nuevos xml generados." Asignacion automatica por `FILT_MARCA`: todo producto cuya marca tenga categoria de marca en staging se asigna a ella (decision L2).
- S6 Conflictos: el Sheet gana; staging solo completa lo que el Sheet no genera; los productos que solo estan en staging (`I.0004.091A`, `I.9622.549`, `I02.9622.640-1`) no se tocan. `online-flag` sale del Sheet (decision L2).
- S7 Alcance de salida: solo master + sales; precio de opcion de plan 666.00 de prueba (decision L2).
- S8 Automatico: "el objetivo es que todo esto se haga automatico y podamos tener unos nuevos xml con la matriz corrcta de sheet y validando los cambios que se hicieron en staging y no se pierdan tampoco." Un comando genera master + sales fusionados y un reporte de comparacion contra staging.

## Tasks

- T1 [S1,S2,S3,S7] Portar scripts HN a NI (cabecera, master, category) con constantes NI y CATEGORY_CODE derivado. Route: inline. Commit: -
- T2 [S4,S5,S6] Modulo `NI/ni_staging_merge.py` + tests unitarios con fixtures. Route: inline (test-first). Commit: -
- T3 [S8] Runner `NI/ni_generar.py` (genera, fusiona, reporta diff vs staging) + docs NI/CONTEXT.md. Route: inline. Commit: -
- T4 [S1-S8] Generar con el Sheet real, comparar contra backup-ni, verificacion independiente. Route: gentle-ai-verify. Commit: -

## Log

- L1 (usuario, verbatim): "ok quiero que verifiques este proyecto, el objetivo es generar los xml en base a data de un sheet que tenemos de carga inicial. actualmente funciona bien con el avance que hicimos para HN, en su carpeta por separado y se compila excelente, ahora quiero que verifiquemos que funcione similar para NI, sin embargo, para que generes los archivos para NI la matriz sheet que usaremos sera esta https://docs.google.com/spreadsheets/d/1rWHw_0w1R182zzNgyis7ygY5xsGX9bwT1k-mLjALceY/edit?gid=1055893099#gid=1055893099 genera los xml correctamente. luego en el proyecto agregue una carpeta que se llama backup-ni, es el backup que tenemos de nuestro entorno staging. quiero que compares esos xml con los que generes de ni, deberian ser similares, excepto por algunnos cambios que tiene staging recientes y deberiamos incluir esos cambios que se hicieron en nuestros xml generados para que no se pierdan esas configuraciones, por ejemplo, en staging algunos productos estan relacionados con categorias de sus marcas, debemos verificar eso en nuestros nuevos xml generados. analiza bien estas estructuras, contrastalas, si es necesario entrevistame para tomar decisiones. el objetivo es que todo esto se haga automatico y podamos tener unos nuevos xml con la matriz corrcta de sheet y validando los cambios que se hicieron en staging y no se pierdan tampoco."
- L2 (decisiones del usuario): preservar de staging "Categorías de marca + asignaciones", "SEO y textos", "Imágenes de staging" (no se eligio online-flag=false); marcas "Automático por FILT_MARCA"; conflictos "Sheet gana; staging-only intactos"; alcance "Solo master + sales" (666.00).
- L3 (evidencia): Sheet nuevo accesible, pestanas 0-3 con nombres esperados; CATEGORY_CODE vacio en equipos; rutas fuera de arbol: accesorios-moviles/bater\u00eda, tablets, accesorios-moviles/ultra-wifi. Staging 176 productos, Sheet 174, 173 en comun; solo Sheet: I.7062.012.
