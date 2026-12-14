<div align="center">

<img src="rust/assets/brand/Recurso%2014.svg" alt="Catalog Studio logo" width="140">

# Catalog Studio

**Aplicación de escritorio para generar los XML de carga de catálogos SFCC/Demandware**
de los flujos **NI** y **HN** — inspección, generación limpia, merge con staging y eliminación de sales.

[![CI](https://github.com/makrozai/catalog-studio/actions/workflows/ci.yml/badge.svg)](https://github.com/makrozai/catalog-studio/actions/workflows/ci.yml)
[![Release](https://github.com/makrozai/catalog-studio/actions/workflows/release.yml/badge.svg)](https://github.com/makrozai/catalog-studio/actions/workflows/release.yml)
![Rust](https://img.shields.io/badge/Rust-1.100.1-E6522C?logo=rust&logoColor=white)
![Slint](https://img.shields.io/badge/UI-Slint-2C7A7B?logo=slint&logoColor=white)
![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux-lightgrey)
![Tests](https://img.shields.io/badge/tests-315%20passed-2ea44f)

</div>

---

## Qué hace

| Flujo | Qué genera |
|---|---|
| **Generación limpia** (NI/HN) | `master.xml`, `sales.xml`, dos `pricebook`, `inventory` y (HN) `phonepricingmatrix` desde un XLSX canónico de 4 pestañas |
| **Merge con staging** (NI/HN) | Los catálogos mergeados contra un snapshot de Business Manager, con preview, review de cambios, decisiones approve/reject y reporte de decisiones |
| **Eliminación de sales** (NI/HN) | `*-sales-ELIMINAR.xml` comparando un export viejo contra el sales vigente, con guard de dependencias y orden XSD |
| **Vistas de la app** | Generate (con input opcional de cache de imágenes, selector Internal/External de imágenes y países NI/HN), Merge review, Catalog (búsqueda/detalle/XML cruido), Deletion (preview) y **Configuraciones** (valores por país y carpeta de salida administrados desde `country-config.json`), con navegación en rail lateral fijo |

Todas las salidas se verifican por **paridad canónica** contra los baselines aprobados: 315 tests que incluyen los flujos end-to-end (generar → escribir a disco → comparar con lo aprobado) y la suite NI que nunca se mueve.

## Carpeta de salida

Generar y Merge **no preguntan por una carpeta**: la app escribe sola en la ruta
que elijas en **Configuraciones → Carpeta de salida**, con la estructura
`<ruta>\<YYYY-MM-DD>\<NI|HN>\<limpia|merge>\`:

- `limpia\` — los XML de la generación limpia y `manifest.json` (y, con
  artefactos activados, los pricebooks, el inventory y, en HN, el
  phonepricingmatrix).
- `merge\` — los XML mergeados, los artefactos fusionados,
  `merge-decision.json` y `manifest.json`.

Comportamiento:

- **Sin ruta configurada** (o si la carpeta ya no existe), Generar y Merge
  muestran "Configura la carpeta de salida en Configuraciones" y no escriben nada.
- **Conflicto del mismo día:** si ya hay una corrida para esa fecha, país y modo,
  la app pregunta antes de pisar — **Reemplazar** reescribe
  `<fecha>\<país>\<modo>`, **Generar nuevo** usa la primera carpeta de fecha
  libre (`fecha_1`, `fecha_2`, …) y **Cancelar** no escribe nada.
- **Modal de resultado:** al terminar, un modal centrado resume la corrida
  (estado, ruta completa, archivos y hallazgos) con **Abrir carpeta de salida**.

## Requisitos

- **Rust 1.100.1** con `rustfmt` y `clippy` ([rustup](https://rustup.rs))
- **Windows 10/11** (plataforma principal) o **Linux** con las libs de link de Slint:

```bash
sudo apt-get install -y pkg-config libfontconfig1-dev libxkbcommon-dev \
  libwayland-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libssl-dev
```

> macOS: pendiente (requiere runner y firma/notarización — decisión del mantenedor).

## Ejecutar

```bash
# Desarrollo (compila y arranca la app)
cargo run --manifest-path rust/Cargo.toml

# Release local
cargo build --manifest-path rust/Cargo.toml --release
# Windows: rust\target\release\catalog-studio.exe
# Linux:   rust/target/release/catalog-studio
```

## Compilar para distribuir (GitHub Actions)

El workflow **Release** (`.github/workflows/release.yml`) compila en GitHub y publica el instalador:

- **Tag `v*`** → crea un **Release** en el repo con los assets:
  - `Catalog-Studio-<ver>-windows-x64.zip` — **portable** (el `.exe` solo, sin instalar)
  - `Catalog-Studio-<ver>-windows-x64.exe` — el mismo `.exe` suelto; es el que descarga el **updater in-app** para las copias portables
  - `Catalog-Studio-Setup-<ver>.x64.exe` — **instalador NSIS** (Inicio de escritorio + desinstalador)
  - `Catalog-Studio-<ver>-linux-x64.tar.gz` — binario portable de Linux (usa las libs del sistema)
  - `SHA256SUMS.txt` — hashes SHA-256 de todos los assets (los usa el updater in-app para verificar la descarga)
- **`workflow_dispatch`** → compila y sube los mismos paquetes como *artifacts* de la corrida, sin crear Release (para validar).

```bash
# 1. Bump the version in rust/Cargo.toml to the version you are about to tag
# 2. Commit it, then publish the release tag:
git tag v0.1.0 && git push origin v0.1.0   # crea el release con el instalador
```

> El **check de actualización dentro de la app** compara `CARGO_PKG_VERSION`
> (la versión de `rust/Cargo.toml`) contra el Release más reciente de GitHub:
> si no la bumpeás antes de taggear, el binario publicado reporta una versión
> vieja y el aviso de update no aparece (o aparece mal).

### ¿Portable sin instalar?

**Sí, en Windows**: el `catalog-studio.exe` es un ejecutable único — cópialo a cualquier carpeta y ejecútalo (no necesita instalación, registro ni runtime). El zip portable de cada Release es exactamente eso. El instalador es solo una conveniencia (atajos + desinstalador). En Linux el binario tampoco requiere instalar la app, pero sí las libs del sistema de arriba.

## Tests y gates

```bash
cargo fmt    --manifest-path rust/Cargo.toml --check
cargo clippy --manifest-path rust/Cargo.toml --all-targets --locked -- -D warnings
cargo test   --manifest-path rust/Cargo.toml --workspace --locked
```

El CI corre estos gates en cada push/PR (fmt, clippy, tests, check de enlaces de `docs/`).

## Estructura

```text
rust/                    Workspace Rust (la app)
  crates/domain          Tipos puros: XML, findings, workbook
  crates/countries       Reglas por país (NI/HN) y tabs canónicos
  crates/application     Motores: generación, merge, borrado + UI Slint
  crates/infrastructure  I/O: XLSX, XML, writers, cache de imágenes
  src/                   Binary + wiring de la UI (Slint)
fixtures/                Baselines aprobados con manifest (hashes)
docs/                    Auditorías, planes, operaciones y dashboard
legacy/                  Flujo Python original, aislado e intacto
packaging/windows/       Script NSIS del instalador
.github/workflows/       ci.yml (gates) + release.yml (instalador)
odd/tasks/               Ledger de decisiones de cada tarea
```

## Documentación

| Documento | Para qué |
|---|---|
| [Operaciones NI](docs/operations/ni.md) | Cómo generar, mergear y borrar en NI (paso a paso) |
| [Operaciones HN](docs/operations/hn.md) | Ídem para HN, con el orden de import en Business Manager |
| [Eliminación de sales](docs/operations/sales-deletion.md) | Reglas compartidas del flujo de borrado |
| [Dashboard de evidencia](docs/audit/2026-12-03-stage-dashboard.md) | Estado por etapa, veredictos y gates |
| [Plan de migración](docs/roadmap/2026-12-01-rust-migration-plan.md) | Etapas, gates de aceptación y comparación |
| [Verificación Stage 5 (HN)](docs/audit/2026-12-03-stage5-hn-clean-bundle-verification.md) | Paridad HN, rulings y receipt de review |

## Legacy

El flujo Python/Colab original que esta app reemplaza quedó **aislado e intacto** en [`legacy/`](legacy/README.md) (scripts de referencia para la paridad, guías y backups). El readme original del proyecto está en [`legacy/README-project.md`](legacy/README-project.md). El retiro del legacy es una decisión pendiente del mantenedor; no se modifica.

## Licencia

Aún no se ha definido una licencia para el repositorio.
