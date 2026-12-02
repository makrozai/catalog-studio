# Carga inicial HN (Claro Honduras)

Misma base que `NI/` (ver `NI/CONTEXT.md` para credenciales e instalación), adaptada a HN.

## Cómo correr

Desde una carpeta de salida (los XML se escriben en el directorio actual):

```bash
cat HN/hn_core_cabecera_master_sales.py HN/hn_core_master_sales.py        | .venv/Scripts/python -   # HN-cargaX-master.xml
cat HN/hn_core_cabecera_master_sales.py HN/hn_core_category_sales.py      | .venv/Scripts/python -   # HN-cargaX-sales.xml
cat HN/hn_core_cabecera_master_sales.py HN/hn_core_pricebook_inventory.py | .venv/Scripts/python -   # price books + inventario
cat HN/hn_core_cabecera_master_sales.py HN/hn_core_phone_pricing.py       | .venv/Scripts/python -   # PhonePricingMatrix provisional (opcional)
```

Orden de importación en Business Manager (Import & Export):
1. `HN-cargaX-master.xml` → catálogo `HN_master_catalog`
2. `HN-cargaX-sales.xml` → catálogo `HN_catalog_storefront`
3. `HN-cargaX-pricebook-HNL_list_price.xml` y `HN-cargaX-pricebook-HNL_sale_price.xml` → Price Books
4. `HN-cargaX-inventory.xml` → Inventory (`HN_ecomm_inventory`)
5. Opcional y solo si no se usa Vlocity: `HN-cargaX-phonepricingmatrix.xml` → Custom Objects `PhonePricingMatrix` (scope del sitio HN)
6. Reindexar búsqueda del sitio HN.

## Diferencias con NI

| | NI | HN |
|---|---|---|
| Sheet | `1rWHw_…` (pestañas 0 a 3) | `1zk55tfu…` (las 4 pestañas de datos están en las posiciones 3 a 6) |
| Moneda | NIO | HNL |
| Catálogos | `NI_master_catalog` / `NI_catalog_storefront` | `HN_master_catalog` / `HN_catalog_storefront` |
| Imágenes | `<internal-location base-path="/"/>` | Development: `external-location` a imágenes de staging + verificación URL. Staging/producción: `<internal-location base-path="/"/>` (ver guía DOCX) |
| Precio de las opciones de plan | 666.00 de prueba | `OFFER_PRICE` de `price_master` |
| Price books / inventario | se cargaron a mano en BM | se generan: `HNL_list_price`, `HNL_sale_price`, `HN_ecomm_inventory` |

## Imágenes

Convención (la misma del export de NI), dentro de `Catalogs/HN_master_catalog/default/<ITEM_CODE>/`:

- Grupo general (carpeta del primer variante): large `_1.._3_312x400`, medium/small `_1_210x180`.
- Un grupo por color (`<variation attribute-id="cen_color">`, carpeta del primer variante de ese color):
  large `_k_1000x1000`, medium `_k_640x480`, small `_k_312x400`.

En development, el script verifica contra `IMAGE_CHECK_BASE_URL` qué archivos existen y solo referencia esos
(cache en `HN-imagenes-cache.json`; borrarlo para volver a verificar). Hoy las imágenes de HN
están subidas en **staging**; en otra instancia hay que subirlas con las mismas rutas.

El código actual de development tiene `IMAGE_EXTERNAL_BASE_URL` con la URL pública de staging. Para staging/producción, la guía DOCX indica cambiarlo a `None` para emitir `<internal-location base-path="/"/>`. No es un comportamiento universal para todas las ejecuciones: depende de la configuración elegida.

## Reglas de precios (hn_core_pricebook_inventory.py)

- Solo los SKU (ITEM_CODE) llevan precio; los padres no (como en NI).
- PREPAGO / accesorios / plan fijo: si `LIST_PRICE > OFFER_PRICE > 0` → list = LIST, sale = OFFER; si no, list = sale = OFFER.
- POSPAGO: list = sale = `OFFER_PRICE` del equipo. Cada plan lleva su precio como opción en el master.
- PLAN: list = sale = `LIST_PRICE` (cargo mensual).

## Precio prima y planes en el PDP (PWA)

El PWA (`tlinea-sfcc-pwa-fe`) NO toma el precio prima ni la lista de planes del price book:
los arma con `product.c_dataVlocity`, que el backend llena desde el Custom Object
**`PhonePricingMatrix`** (site-scoped). Campos: `ID` (`<SKU>-<tmcode>-<meses>-<flujo>`),
`TIPO_FLUJO` (PCELN…), `SKU`, `SKUPLAN`, `TERM`, `LISTPRICE`, `OFFERPRICE`, `FINANCED_PRICE`,
`FINAL_PLAN_PRICE`, `TOTAL_PRICE_EQUIPMENT`. Sin registros para un postpago, el PDP muestra
"Precio prima L" vacío y el selector de plan vacío. Este repo **sí genera** esos registros con `hn_core_phone_pricing.py` como opción provisional desde `price_master`; la fuente oficial preferida es Vlocity. El campo `FINAL_PLAN_PRICE` está marcado como supuesto y debe validarse con integración.

## Errores conocidos al importar el master en development

`I.7033.221`, `I02.7033.221`, `I.7033.344`, `I02.7033.345`, `I.0748.025`, `I22.0748.025` e
`I02.2965.606` ya pertenecen a otro catálogo de la instancia ("Product belongs to another catalog")
y no se actualizan.

## Categorías

Se descartan las filas de `CATEGORY_SALES` cuyo `CATEGORY_CODE` no coincide con su ruta real
hasta root (árbol viejo `prepago/celulares/…`, `otros/…`, `postpago/…`) y las ramas raíz
deducidas sin productos (`planserviciofijo`). Las vacías del árbol vigente se conservan, como en NI.

## Validaciones del Sheet (12-nov)

- `ITEM_CODE` repetido en las pestañas de equipos o planes: se queda la primera fila y se avisa.
- `DEFAULT` en `price_master_claroni` es opcional: si no está, el plan por defecto es el primero
  de la matriz para ese equipo.
- Import con *Replace* no borra productos que ya no vienen en el XML: para eso se usa
  `HN-cargaX-master-ELIMINAR.xml` con modo *Delete*.
