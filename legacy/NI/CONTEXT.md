# Configuración del entorno local

Cómo dejar andando la generación de catálogos de **NI** en tu máquina, sin Colab.

---

## Flujos de negocio independientes

NI tiene dos flujos separados, aunque exista un runner que los encadena:

1. **Generación limpia:** Google Sheet → `NI-cargaX-master.xml` + `NI-cargaX-sales.xml`, sin ningún atributo de staging.
2. **Merge con staging:** XML generados + backups de staging → XML fusionados y reporte. Se ejecuta con `ni_staging_merge.py` y sus seis rutas de entrada/salida.

Si solo necesitás la carga limpia, los XML crudos son el resultado final. Si necesitás preservar configuraciones de staging, el merge es un paso posterior explícito. `ni_generar.py` es solamente una conveniencia opcional para ejecutar ambos en secuencia; no define una dependencia entre los flujos de negocio.

---

## Qué cambió respecto a Colab

La versión de GT (los scripts en la raíz del repo) corría en Google Colab: montaba Drive y leía CSVs exportados a mano, con la fecha en el nombre del archivo.

```python
# core_cabecera_master_sales.py — como era antes
from google.colab import drive
drive.mount('/content/drive')
FOLDER_CARGA_23_03 = "/content/drive/MyDrive/Test_cargas_iniciales/Pruebas-DEV/23-03-2026/"
df_products_master = pd.read_csv(FOLDER_CARGA_23_03 + "Item_Master_23_03_26.csv")
```

La versión de NI (`NI/`) corre en local y lee el Google Sheet directo por API:

```python
# NI/ni_core_cabecera_master_sales.py — como es ahora
SHEET_ID = os.environ.get('NI_SHEET_ID', "1rWHw_0w1R182zzNgyis7ygY5xsGX9bwT1k-mLjALceY")
spreadsheet = conectar().open_by_key(SHEET_ID)
df_products_master = leer_hoja(HOJA_EQUIPOS)
```

| | Antes (Colab) | Ahora (local) |
|---|---|---|
| Origen de datos | CSVs exportados a mano a Drive | El Google Sheet, leído por API |
| Actualizar datos | Re-exportar el CSV y volver a subirlo | Editar el Sheet y volver a correr |
| Autenticación | `auth.authenticate_user()` con tu cuenta | Cuenta de servicio (archivo JSON) |
| Dependencias | Ya venían en el runtime | `.venv` + `requirements.txt` |
| Salida | Archivo en el runtime, había que descargarlo | Carpeta `salida_ni/<fecha>/` (ver `ni_generar.py`) |

El script **sigue funcionando en Colab**. La función `conectar()` prueba primero el import de `google.colab` y, si falla, cae a la cuenta de servicio local. No hay que tocar nada para cambiar de entorno.

---

## Requisitos

- Python 3.12 (probado con 3.12.3)
- Acceso de lectura al Sheet de carga inicial de NI (`1rWHw_0w1R182zzNgyis7ygY5xsGX9bwT1k-mLjALceY`)
- El archivo de credenciales de la cuenta de servicio (ver más abajo)

---

## Instalación

Desde la raíz del repo:

```bash
python3 -m venv .venv
.venv/bin/pip install -r requirements.txt      # en Windows: .venv/Scripts/pip
```

En Windows (Git Bash) el intérprete es `.venv/Scripts/python`; en Linux/macOS, `.venv/bin/python`.

`requirements.txt` tiene las versiones fijadas. Las que importan son `gspread` (cliente de Google Sheets), `google-auth` (autenticación) y `pandas`.

---

## Credenciales

La cuenta de servicio es un usuario de Google que no es una persona: tiene su propio mail y su propia llave. El script la usa para leer el Sheet sin pedirte login cada vez.

**1. Conseguir el archivo JSON.** Pedíselo a quien administra el proyecto de Google Cloud. Es un archivo con esta forma:

```json
{
  "type": "service_account",
  "project_id": "lithe-augury-471203-s6",
  "client_email": "carga-inicial-ni@lithe-augury-471203-s6.iam.gserviceaccount.com",
  "private_key": "-----BEGIN PRIVATE KEY-----\n..."
}
```

**2. Dejarlo en la ruta que el script espera:**

```bash
mkdir -p ~/.config/gspread
cp /ruta/donde/lo/bajaste/service_account.json ~/.config/gspread/service_account.json
chmod 600 ~/.config/gspread/service_account.json
```

La ruta está fija en el script y no se cambia por archivo de configuración:

```python
RUTA_CREDENCIALES = os.path.expanduser("~/.config/gspread/service_account.json")
```

**3. Compartir el Sheet con la cuenta de servicio.** Este es el paso que más se olvida. Abrí el Sheet, tocá *Compartir*, y agregá el `client_email` del JSON con permiso de **Lector**. Si no lo hacés, la autenticación funciona pero el Sheet devuelve error de permisos.

> El `private_key` es una credencial real: no lo pegues en Slack ni lo subas al repo. El `.gitignore` ya bloquea todos los `.json` justamente por esto.

---

## Cómo correr el runner combinado (opcional)

```bash
.venv/Scripts/python NI/ni_generar.py [--salida DIR] [--backup-master PATH] [--backup-sales PATH]
```

Encadena la generación limpia y el merge:

1. Crea la carpeta de salida (por defecto `salida_ni/<YYYY-MM-DD>/`).
2. Corre el generador del master y el de sales (cabecera + script, igual que abajo) con el mismo Python, dentro de esa carpeta. Si alguno falla, corta con código distinto de 0 y muestra el final del error.
3. Fusiona las configuraciones de staging (por defecto el `backup-ni/*master*.xml` y el `backup-ni/*storefront*.xml` más nuevos) con `NI/ni_staging_merge.py`.
4. Escribe en la carpeta de salida:

| Archivo | Qué es |
|---|---|
| `NI-<fecha>-master.xml` | Master fusionado: **este se importa** en `NI_master_catalog` |
| `NI-<fecha>-sales.xml` | Sales fusionado: **este se importa** en `NI_catalog_storefront` |
| `NI-cargaX-master.xml`, `NI-cargaX-sales.xml` | Salida limpia del Sheet, sin merge. Si no necesitás staging, estos son los XML finales; el runner también los conserva como evidencia |
| `reporte-staging.json` | Detalle del merge (qué se tomó de staging, qué cambia el Sheet) |
| `generador.log` | Salida completa de los dos generadores (incluye los `AVISO:`) |
| `LEEME.txt` | Orden de importación y resumen |

Orden de importación en Business Manager (Import & Export):
1. `NI-<fecha>-master.xml` → catálogo `NI_master_catalog`
2. `NI-<fecha>-sales.xml` → catálogo `NI_catalog_storefront`
3. Reindexar la búsqueda del sitio NI.

`salida_ni/` no está en el `.gitignore`, pero los `*.xml` y `*.json` sí: solo quedaría como no versionado el `LEEME.txt` y el log. No lo subas.

### Qué se preserva de staging (`ni_staging_merge.py`)

Regla general: **el Sheet gana** en todo lo que genera; staging solo completa lo que el Sheet no genera.

- **Productos solo en staging** (hoy `I.0004.091A`, `I.9622.549`, `I02.9622.640-1`): no se agregan ni se borran. Los productos nuevos del Sheet (hoy `I.7062.012`) salen tal cual el Sheet.
- **Master, por producto en común**: imágenes de staging (con alt/title), `page-attributes` (SEO) y `classification-category`. Además, todo custom attribute que staging tiene con valor y que el XML generado no trae (ni siquiera vacío) se copia de staging (precios `pre_*`/`post_*`, `cen_price_include`, `cen_*_price_usd`, `cen_otherBenMessages`, `generic_attr_service_*`, `*Options` de los planes, ...). Si el generado trae el atributo, aunque sea vacío, queda el del Sheet. `online-flag` sale del Sheet.
- **Sales, categorías en común**: display names (todos los idiomas, incl. `es-NI`), `page-attributes` y custom attributes de staging (`showInMenu`, `cenCategoryTitle`, ...). La descripción sale del Sheet.
- **Sales, categorías solo de staging** (marcas, `renovacion`): se agregan completas, con sus asignaciones para los productos que siguen en el master.
- **Categorías de marca automáticas por marca**: todo producto asignado cuya `<brand>` coincide con una categoría de marca de staging se asigna a ella. Si la categoría de marca no cuelga de root (por ejemplo `samsung` bajo `telefonos`), solo entran los productos ya asignados a esa categoría padre.
- **Fallback**: un producto sin ninguna categoría válida en el generado hereda las asignaciones que tenía en staging (las que existen en el árbol fusionado).

### CATEGORY_CODE

En la pestaña de equipos el `CATEGORY_CODE` viene vacío: se deriva de `CATEGORIA TELV2` / `SUBCATEGORIA TELV2` / `CATEGORIA TERCER NIVEL` (un `CATEGORY_CODE` con valor se respeta). Las rutas derivadas que no existen en el árbol de `CATEGORY_SALES` no se asignan y se avisan con `AVISO:`; esos productos caen al fallback de staging.

### Precios de opciones compartidas

- `prepagoOptions` / `PRLN` (“Línea Nueva”): **60.00 NIO**, definido en `ni_core_master_sales.py`.
- Opciones de planes postpago: el valor temporal actual es **666.00 NIO**, configurado aparte en `PRECIO_FIJO_OPCION` dentro de `ni_core_cabecera_master_sales.py`.

Son valores y responsabilidades distintas: el precio PRLN no debe cambiar el precio de las opciones de planes ni viceversa.

### Avisos conocidos (corrida del 27-nov contra `backup_25-11-26`)

- Rutas fuera del árbol: `equipos-y-accesorios/accesorios-moviles/batería`, `.../tablets`, `.../ultra-wifi`.
- Sin categoría en el generado: `I02.9622.368` e `I14.7413.045` (heredan las de staging) e `I02.9622.654`, que **queda sin categoría** porque tampoco tiene asignación en staging: no se verá en el storefront.
- `I.7062.012` es nuevo y no tiene imágenes en staging: usa la convención fija de rutas.
- `online-flag` distinto al de staging en 14 productos `I02.*`: gana el Sheet.
- Marcas asignadas: apple 13, honor 34, motorola 4, samsung 48, xiaomi 16, zte 9.

### Tests

```bash
.venv/Scripts/python -m unittest discover -s NI/tests -v
```

No usan Sheet ni red: prueban el merge con catálogos mínimos y la elección del backup más nuevo.

## Cómo correr cada generador a mano

Los dos scripts de NI dependen del cabecera, que es el que carga los datos. **No se importan entre sí**: comparten variables globales, así que hay que ejecutarlos juntos.

**Desde la terminal** (recomendado: cada corrida arranca limpia)

```bash
# Catálogo master -> NI-cargaX-master.xml
cat NI/ni_core_cabecera_master_sales.py NI/ni_core_master_sales.py | .venv/bin/python -

# Catálogo de ventas -> NI-cargaX-sales.xml
cat NI/ni_core_cabecera_master_sales.py NI/ni_core_category_sales.py | .venv/bin/python -
```

Los scripts escriben el XML en el directorio actual (el prefijo `NI-cargaX` se cambia con la variable `NI_PREFIJO_SALIDA`). Así sale el XML limpio, **sin** merge de staging. Si no necesitás staging, importá esos archivos; si necesitás el merge, ejecutá `ni_staging_merge.py` después o usá el runner combinado `ni_generar.py`.

Las imágenes usan `<internal-location base-path="/"/>` (viven dentro del catálogo, `Catalogs/NI_master_catalog/default/<ITEM_CODE>/`), igual que el export de staging; ya no se apunta a un CDN externo.

**Desde VSCode**, con las celdas `# %%`: ejecutá primero todas las del cabecera y después las del master o el category, **en el mismo kernel**.

> Ojo con esto: si editás el Sheet y solo volvés a correr las celdas del master, el script reusa los dataframes viejos que quedaron en memoria y no falla — genera el XML con datos desactualizados. Después de tocar el Sheet, volvé a correr el cabecera o reiniciá el kernel.

---

## Qué no se versiona

El `.gitignore` deja afuera:

```
.venv/          # entorno virtual
__pycache__/    # cache de Python
*.json          # credenciales — nunca versionar
*.xml           # XMLs generados, se rehacen corriendo el script
```

---

## Los datos

Todo sale de un solo Sheet (`1rWHw_0w1R182zzNgyis7ygY5xsGX9bwT1k-mLjALceY`; se puede cambiar con la variable `NI_SHEET_ID`), con cuatro pestañas:

| Pestaña | Posición | Contenido |
|---|---|---|
| `BASE EQUIPOS_ACC_EQUIPOS HOGAR` | 0 | Equipos prepago, postpago y accesorios |
| `PLANES POSTPAGO` | 1 | Planes y plan fijo |
| `price_master_claroni` | 2 | Relación teléfono ↔ plan |
| `CATEGORY_SALES` | 3 | Árbol de categorías del catálogo de ventas |

Un `ITEM_CODE` repetido en equipos o planes se descarta (queda la primera fila) y se avisa.

No hay caché en disco: cada corrida trae lo último guardado en el Sheet.

Si alguien **renombra** una pestaña, `leer_hoja` cae a un respaldo por posición y avisa por consola con `AVISO:`. Vale la pena mirar esa línea, porque si además cambió el orden de las pestañas puede estar leyendo la equivocada sin dar error.

---

## Si algo falla

| Error | Qué pasó |
|---|---|
| `FileNotFoundError: No se encontraron las credenciales en ...` | Falta el JSON en `~/.config/gspread/` |
| `gspread.exceptions.APIError: 403` | El Sheet no está compartido con el `client_email` |
| `ModuleNotFoundError: No module named 'gspread'` | Estás usando el Python del sistema; usá `.venv/Scripts/python` (o `.venv/bin/python`) |
| `No hay archivos *master*.xml en .../backup-ni` | Falta el backup de staging; pasá `--backup-master` / `--backup-sales` |
| `NameError: name 'df_products' is not defined` | Corriste el master sin el cabecera |
