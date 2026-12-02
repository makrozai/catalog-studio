# %% Price books (HNL_list_price / HNL_sale_price) e inventario (HN_ecomm_inventory)
#
# Se ejecuta concatenado detras de hn_core_cabecera_master_sales.py, igual que los otros scripts:
#   cat HN/hn_core_cabecera_master_sales.py HN/hn_core_pricebook_inventory.py | python -
#
# Reglas (tomadas de como estan cargados los precios de NI en Business Manager):
#   - Solo llevan precio los SKU (ITEM_CODE). Los productos padre no.
#   - PREPAGO / accesorios / plan fijo:
#       si LIST_PRICE > OFFER_PRICE > 0 -> list = LIST_PRICE, sale = OFFER_PRICE (precio tachado)
#       si no                           -> list = sale = OFFER_PRICE (o LIST_PRICE si OFFER viene en 0)
#     (en plan fijo y algunos accesorios LIST_PRICE es el precio sin ISV y OFFER_PRICE con ISV)
#   - POSPAGO: list = sale = OFFER_PRICE de la pestana de equipos (precio del equipo).
#     El precio de cada plan va como option-value-price en el master (hn_core_master_sales.py).
#   - PLAN: list = sale = LIST_PRICE (cargo mensual; OFFER_PRICE viene en 0).
#   - Inventario: INVENTARIO_ALLOCATION unidades para cada SKU con precio.
import xml.etree.ElementTree as ET


def _numero(valor):
    if valor is None or pd.isna(valor):
        return 0.0
    texto = str(valor).strip().replace(' ', '')
    if not texto or texto.lower() in ('vacio', 'nan'):
        return 0.0
    texto = texto.replace(',', '') if (',' in texto and '.' in texto) else texto.replace(',', '.')
    try:
        return float(texto)
    except ValueError:
        return 0.0


def precios_de(row):
    """(list, sale) para un SKU, o None si no hay precio utilizable."""
    tipo = str(row['ATTR_CONF_TIPOPRODUCTO'])
    lista, oferta = _numero(row.get('LIST_PRICE')), _numero(row.get('OFFER_PRICE'))

    if tipo == 'POSPAGO':
        precio = oferta or lista
        return (precio, precio) if precio > 0 else None
    if tipo == 'PLAN':
        precio = lista or oferta
        return (precio, precio) if precio > 0 else None
    if lista > oferta > 0:
        return (lista, oferta)
    precio = oferta or lista
    return (precio, precio) if precio > 0 else None


skus = pd.concat([df_products, df_products_plan_fijo, df_products_options], ignore_index=True)
precios, sin_precio = {}, []
for _, row in skus.iterrows():
    item = str(row['ITEM_CODE'])
    p = precios_de(row)
    if p is None:
        sin_precio.append(f"{item} ({row['ATTR_CONF_TIPOPRODUCTO']})")
    else:
        precios[item] = p


def escribir_pricebook(pricebook_id, nombre, indice, padre=None):
    root = ET.Element('pricebooks', {'xmlns': 'http://www.demandware.com/xml/impex/pricebook/2006-10-31'})
    pricebook = ET.SubElement(root, 'pricebook')
    header = ET.SubElement(pricebook, 'header', {'pricebook-id': pricebook_id})
    ET.SubElement(header, 'currency').text = CURRENCY
    ET.SubElement(header, 'display-name', {'xml:lang': 'x-default'}).text = nombre
    ET.SubElement(header, 'online-flag').text = 'true'
    if padre:
        ET.SubElement(header, 'parent').text = padre

    tablas = ET.SubElement(pricebook, 'price-tables')
    for item, valores in precios.items():
        tabla = ET.SubElement(tablas, 'price-table', {'product-id': item})
        ET.SubElement(tabla, 'amount', {'quantity': '1'}).text = f'{valores[indice]:.2f}'

    tree = ET.ElementTree(root)
    ET.indent(tree, space='    ')
    archivo = f'{PREFIJO_SALIDA}-pricebook-{pricebook_id}.xml'
    tree.write(archivo, encoding='utf-8', xml_declaration=True)
    print(f'Generado {archivo}: {len(precios)} precios')


escribir_pricebook(PRICEBOOK_LIST, 'List Prices', 0)
escribir_pricebook(PRICEBOOK_SALE, 'Sale Prices', 1, padre=PRICEBOOK_LIST)


# %% Inventario
root = ET.Element('inventory', {'xmlns': 'http://www.demandware.com/xml/impex/inventory/2007-05-31'})
inventory_list = ET.SubElement(root, 'inventory-list')
header = ET.SubElement(inventory_list, 'header', {'list-id': INVENTORY_LIST})
ET.SubElement(header, 'default-instock').text = 'false'
ET.SubElement(header, 'description').text = 'HN Inventory List'
records = ET.SubElement(inventory_list, 'records')
for item in precios:
    record = ET.SubElement(records, 'record', {'product-id': item})
    ET.SubElement(record, 'allocation').text = str(INVENTARIO_ALLOCATION)
    ET.SubElement(record, 'perpetual').text = 'false'
    ET.SubElement(record, 'preorder-backorder-handling').text = 'none'

tree = ET.ElementTree(root)
ET.indent(tree, space='    ')
archivo_inventario = f'{PREFIJO_SALIDA}-inventory.xml'
tree.write(archivo_inventario, encoding='utf-8', xml_declaration=True)
print(f'Generado {archivo_inventario}: {len(precios)} registros')

if sin_precio:
    print(f'AVISO: {len(sin_precio)} SKU sin precio en el Sheet (no tendran precio ni stock): {sin_precio}')
