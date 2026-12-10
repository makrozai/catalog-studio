# Feature: notificación y auto-actualización de la app

Objetivo: que los usuarios con la app ya instalada/portable sean avisados desde la app
cuando sale una versión nueva en GitHub y puedan actualizarse sin ir a GitHub a mano.
Rama: `feat/auto-update` (se crea desde el default antes del primer commit).
Estrategia de entrega: `ask-on-risk`. Test runner: `cargo test --manifest-path rust/Cargo.toml --workspace --locked`
(más `cargo fmt --check` y `cargo clippy --all-targets --locked -- -D warnings`).

## Specs

- **S1 — Aviso de versión nueva**: al arrancar la app, y desde la vista Configuraciones,
  la app consulta el Release más reciente de `makrozai/catalog-studio` en GitHub y compara
  su versión con la propia. Si hay una más nueva, muestra un aviso visible al usuario.
  Cita del usuario: "podemos cada vez que se lance una nueva version notificar desde al app
  al usuario para que actualice". Un fallo de red o de la API nunca bloquea ni rompe el
  arranque de la app: se queda sin aviso y se reintenta en el próximo inicio.
- **S2 — Actualización automática tras confirmación**: el usuario confirma una sola vez
  ("Actualizar ahora"); a partir de ahí todo es automático: descarga del paquete correcto,
  verificación de integridad, aplicación del update y reinicio de la app.
  Cita del usuario: "y se actualice el app automaticamente". Confirmación previa del usuario
  es un supuesto de diseño (S2 no instala nada sin que el usuario lo pida).
- **S3 — Ruta según cómo corre la app**: usuarios **instalados** (NSIS) actualizan corriendo
  el instalador en silencio; usuarios **portable** reemplazan el binario (renombrar el que
  corre a `.old`, escribir el nuevo, reiniciar, limpiar `.old` en el próximo arranque).
  En Linux el comportamiento es: aviso + descarga + apertura de la carpeta del paquete
  (sin reemplazo automático del binario en ejecución) — supuesto de alcance.
- **S4 — Versión veraz**: la versión compilada en el binario (`CARGO_PKG_VERSION`) tiene que
  ser la misma que la del tag publicado. Hoy `rust/Cargo.toml` dice `0.1.0` y existen tags
  `v0.2.0`/`v0.2.1`: el binario miente y cualquier comparación automática fallaría.
  El proceso de release pasa a bumpear `rust/Cargo.toml` antes de taggear (documentado).
- **S5 — Integridad verificable**: cada Release publica los hashes SHA-256 de sus assets y
  la app verifica el hash descargado antes de aplicar el update; si no coincide, se aborta
  con un mensaje y no se instala nada.
- **S6 — Fuerza bruta**: sin dependencia de red en el hilo de UI; la consulta se hace en
  segundo plano y el resultado llega a la UI por el mecanismo que ya use la app.
- **S7 — Transparencia**: la vista Configuraciones muestra la versión actual de la app
  y permite re-evaluar el update a mano.

No incluido: firma/notarización de binarios (SmartScreen sigue igual), soporte de macOS,
actualización automática sin confirmación del usuario, actualización del repo legacy Python.

## Tasks

- T1 — S4: sincronizar versión de `rust/Cargo.toml` con el tag vigente y documentar el
  bump de versión en el flujo de release (README + workflow). route: inline. status: pendiente.
- T2 — S1/S5: módulo de update en el workspace (chequeo de release + comparación semver +
  descarga + verificación SHA-256) con tests unitarios. route: inline. status: pendiente.
- T3 — S1/S2/S6/S7: integración en la UI Slint (aviso al arrancar, diálogo de confirmación,
  estado en Configuraciones con versión actual, hilo de fondo + entrega a la UI). route: inline.
  status: pendiente.
- T4 — S2/S3: aplicación del update (instalador NSIS silencioso / reemplazo portable en
  Windows, ruta Linux) con manejo de errores. route: inline. status: pendiente.
- T5 — S5: publicar SHA-256 de los assets en `.github/workflows/release.yml`. route: inline.
  status: pendiente.
- T6 — Cierre: fmt + clippy + suite completa, docs (README + operations), commit por unidad
  de trabajo. route: inline. status: pendiente.

## Log

- L1 (petición original, verbatim): "hay usuarios que ya tienen el app, sin embargo ahora
  hicimos un update al app y esos usuarios que tienen ya descargado deberian ir a github y
  fijarse si hay un update, podemos cada vez que se lance una nueva version notificar desde
  al app al usuario para que actualice y se actualice el app automaticamente?"
- L2 (decisión): el usuario eligió la opción "2" — notificación + actualización automática
  (por sobre "1: solo notificación").
