# Catalog Studio

Repositorio: [makrozai/catalog-studio](https://github.com/makrozai/catalog-studio)

Generadores de archivos de carga para catálogos, categorías, precios e inventario de **GT, HN y NI**. El proyecto actual usa Python y archivos de entrada propios de cada país; existe una migración planificada hacia una aplicación nativa en Rust.

## Estado actual

- **GT:** scripts legacy para Colab y CSV.
- **HN:** generación desde Google Sheet de master, sales, price books, inventario, PhonePricingMatrix y eliminación de sales.
- **NI:** generación limpia desde Google Sheet y merge independiente con staging, además de un runner opcional que ejecuta ambos pasos.
- **Tests actuales:** 27 pruebas de merge/selección de backup de NI.
- **Baseline de auditoría:** commit `9ebb65f`.

> La aplicación Rust todavía no está implementada. Primero se documentaron las reglas actuales, el diseño y los gates de equivalencia.

## Documentación principal

| Documento | Propósito |
|---|---|
| [Auditoría del estado actual](docs/audit/2026-12-01-current-state.md) | Arquitectura, duplicación, riesgos, tests y higiene del repositorio |
| [Reglas de negocio y paridad](docs/audit/2026-12-01-business-rules-and-parity.md) | Contrato XLSX, reglas por país, fixtures y equivalencia XML |
| [Diseño de la app Rust](docs/superpowers/specs/2026-12-01-rust-catalog-app-design.md) | Arquitectura objetivo y decisiones de producto aprobadas |
| [Plan de migración](docs/roadmap/2026-12-01-rust-migration-plan.md) | Etapas con gates de aceptación y comparación |
| [Limpieza propuesta](docs/audit/2026-12-01-repository-cleanup.md) | Orden, ignore rules y política de artifacts sin borrado destructivo |
| [Verificación de baselines HN/NI](docs/audit/2026-12-01-baseline-verification.md) | Generación actual, hashes, valores, diferencias y limitaciones |
| [Baseline NI pricebooks/inventario](docs/audit/2026-12-02-ni-pricebook-inventory-baseline.md) | IDs, cobertura, anomalies y política de stock aprobada |
| [Verificación de entrega](docs/audit/2026-12-01-delivery-verification.md) | Veredicto por spec, checks realizados y pendientes |
| [Specs de la iniciativa](odd/tasks/project-audit-rust-migration.md) | Requisitos aprobados, decisiones y seguimiento |
| [Contexto NI](NI/CONTEXT.md) | Instalación, ejecución y merge actual de NI |
| [Contexto HN](HN/CONTEXT.md) | Ejecución y artifacts actuales de HN |
| [Guía HN staging](HN/Guia_carga_HN_staging.docx) | Procedimiento operativo histórico de importación en BM |

El análisis estático navegable está en `.archify/code-analysis-project-audit-20261201-171602/analysis/repo.analysis.html` (artefacto local, no versionado).

## Estructura

```text
core_*.py                  GT legacy
HN/                        Generadores y documentación de HN
NI/                        Generadores, merge, runner y tests de NI
backup-ni/                 Snapshots locales de staging NI (no versionados)
STAGINGSTORE/              Snapshots locales de staging HN (no versionados)
salida_hn/                 Artefacts generados de HN (no versionados)
salida_ni/                 Artefacts generados de NI (XML/JSON ignorados)
docs/                      Auditoría, diseño y roadmap
odd/tasks/                 Specs y seguimiento de trabajo
```

No hay fixtures XLSX/CSV locales ni baseline de GT suficientes para afirmar paridad de una reescritura. Los XML existentes sirven como referencia parcial, pero necesitan su snapshot y run manifest.

## Requisitos actuales de Python

- Python 3.12
- Entorno virtual `.venv`
- Paquetes de `requirements.txt`
- Para NI/HN actuales: cuenta de servicio con acceso de lectura al Google Sheet correspondiente. La futura app Rust usará XLSX local y no necesitará esta credencial.

Instalación:

```bash
python -m venv .venv
.venv/Scripts/pip install -r requirements.txt    # Windows
# .venv/bin/pip install -r requirements.txt      # Linux/macOS
```

La credencial actual va en `~/.config/gspread/service_account.json`. No se debe versionar.

## Ejecutar NI

### Generación limpia, sin staging

```bash
cat NI/ni_core_cabecera_master_sales.py NI/ni_core_master_sales.py | .venv/Scripts/python -
cat NI/ni_core_cabecera_master_sales.py NI/ni_core_category_sales.py | .venv/Scripts/python -
```

Salidas: `NI-cargaX-master.xml` y `NI-cargaX-sales.xml` en el directorio actual.

### Merge independiente con staging

```bash
.venv/Scripts/python NI/ni_staging_merge.py <master_generado> <sales_generado> <master_staging> <sales_staging> <master_salida> <sales_salida> [reporte.json]
```

### Runner combinado opcional

```bash
.venv/Scripts/python NI/ni_generar.py [--salida DIR] [--backup-master PATH] [--backup-sales PATH]
```

Este runner genera y luego fusiona, pero no reemplaza la separación de los dos flujos de negocio. Ver [NI/CONTEXT.md](NI/CONTEXT.md).

## Ejecutar HN

```bash
cat HN/hn_core_cabecera_master_sales.py HN/hn_core_master_sales.py | .venv/Scripts/python -
cat HN/hn_core_cabecera_master_sales.py HN/hn_core_category_sales.py | .venv/Scripts/python -
cat HN/hn_core_cabecera_master_sales.py HN/hn_core_pricebook_inventory.py | .venv/Scripts/python -
```

PhonePricingMatrix provisional, solamente cuando corresponda y no se use Vlocity:

```bash
cat HN/hn_core_cabecera_master_sales.py HN/hn_core_phone_pricing.py | .venv/Scripts/python -
```

Ver [HN/CONTEXT.md](HN/CONTEXT.md) para ambientes de imágenes y orden de importación.

## Tests

```bash
.venv/Scripts/python -m unittest discover -s NI/tests -v
```

## Dirección de la nueva aplicación

- Rust para lógica y UI nativa con Slint + Material Design.
- Modo noche, logo y paleta makrozai.
- Entrada local XLSX unificada para NI/GT/HN.
- Plantillas descargables con datos sintéticos válidos.
- Inspección previa con opción de cancelar o generar de todas formas.
- Generación limpia y merge con staging como flujos separados.
- Revisión de merges global, por producto/categoría y por atributo.
- Comparación obligatoria contra los XML actuales en cada etapa.

La implementación solo debe comenzar después de aprobar el [documento de diseño](docs/superpowers/specs/2026-12-01-rust-catalog-app-design.md).
