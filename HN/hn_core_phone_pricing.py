# %% Custom Objects PhonePricingMatrix (precio prima y planes del PDP postpago)
#
# Se ejecuta concatenado detras de hn_core_cabecera_master_sales.py:
#   cat HN/hn_core_cabecera_master_sales.py HN/hn_core_phone_pricing.py | python -
#
# ATENCION: en NI estos objetos los genera el job "2 vlocity" con datos de Vlocity.
# Este script los arma desde la pestana price_master del Sheet para poder probar el PDP
# en development mientras Vlocity no tenga los SKU de HN. Los importes NO son los oficiales:
# reemplazarlos por los del job cuando integracion los cargue.
#
# Importar en BM con el sitio HN seleccionado (scope Site):
#   Merchant Tools > Custom Objects > Import & Export
#
# Mapeo (ID de atributo en BM <- columna del Sheet):
#   ID                    <SKU>-<tmcode>-<TERM>-<TIPO_FLUJO>  (tmcode = parte central del PLAN_CODE)
#   SKU                   ITEM_CODE
#   SKUPLAN               PLAN_CODE
#   TERM                  PAYMENT_TERM
#   TIPO_FLUJO            PCELN (Linea nueva)
#   LISTPRICE             LIST_PRICE
#   OFFERPRICE            OFFER_PRICE
#   PRIMA_PRICE           OFFER_PRICE
#   FINANCED_PRICE        FINANCING
#   TOTAL_PRICE_EQUIPMENT OFFER_PRICE + FINANCING
#   FINAL_PLAN_PRICE      LIST_PRICE del plan en la pestana de planes (cargo mensual) [SUPUESTO]
import xml.etree.ElementTree as ET

TIPO_FLUJO = 'PCELN'


def _num(valor):
    if valor is None or pd.isna(valor):
        return None
    texto = str(valor).strip().replace(' ', '')
    if not texto or texto.lower() in ('vacio', 'nan'):
        return None
    texto = texto.replace(',', '') if (',' in texto and '.' in texto) else texto.replace(',', '.')
    try:
        return float(texto)
    except ValueError:
        return None


pospago = set(df_products.loc[df_products['ATTR_CONF_TIPOPRODUCTO'] == 'POSPAGO', 'ITEM_CODE'].astype(str))
cargo_plan = {str(r['ITEM_CODE']): _num(r['LIST_PRICE']) for _, r in df_products_options.iterrows()}

matriz = df_products_master_relations_phone_plan.copy()
matriz = matriz[matriz['ITEM_CODE'].astype(str).isin(pospago)]
matriz = matriz[matriz['PAYMENT_TERM'].astype(str).str.strip() == str(PAYMENT_TERM)]
matriz = matriz[matriz['PLAN_CODE'].astype(str).isin(cargo_plan)]
matriz = matriz.drop_duplicates(subset=['ITEM_CODE', 'PLAN_CODE'], keep='first')

root = ET.Element('custom-objects', {'xmlns': 'http://www.demandware.com/xml/impex/customobject/2006-10-31'})
omitidos = []
for _, fila in matriz.iterrows():
    sku, plan = str(fila['ITEM_CODE']), str(fila['PLAN_CODE'])
    lista, oferta, financiado = _num(fila['LIST_PRICE']), _num(fila['OFFER_PRICE']), _num(fila['FINANCING'])
    if oferta is None:
        omitidos.append(f'{sku}/{plan}')
        continue
    tmcode = plan.split('.')[1] if '.' in plan else plan
    co = ET.SubElement(root, 'custom-object', {
        'type-id': 'PhonePricingMatrix',
        'object-id': f'{sku}-{tmcode}-{PAYMENT_TERM}-{TIPO_FLUJO}'})

    def attr(nombre, valor):
        if valor is not None:
            ET.SubElement(co, 'object-attribute', {'attribute-id': nombre}).text = str(valor)

    attr('SKU', sku)
    attr('SKUPLAN', plan)
    attr('TERM', PAYMENT_TERM)
    attr('TIPO_FLUJO', TIPO_FLUJO)
    attr('LISTPRICE', f'{(lista if lista is not None else oferta):.2f}')
    attr('OFFERPRICE', f'{oferta:.2f}')
    attr('PRIMA_PRICE', f'{oferta:.2f}')
    if financiado is not None:
        attr('FINANCED_PRICE', f'{financiado:.2f}')
        attr('TOTAL_PRICE_EQUIPMENT', f'{oferta + financiado:.2f}')
    if cargo_plan.get(plan) is not None:
        attr('FINAL_PLAN_PRICE', f'{cargo_plan[plan]:.2f}')

tree = ET.ElementTree(root)
ET.indent(tree, space='    ')
archivo_ppm = f'{PREFIJO_SALIDA}-phonepricingmatrix.xml'
tree.write(archivo_ppm, encoding='utf-8', xml_declaration=True)
print(f'Generado {archivo_ppm}: {len(root)} objetos PhonePricingMatrix '
      f'({matriz["ITEM_CODE"].nunique()} equipos postpago)')
sin_matriz = sorted(pospago - set(matriz['ITEM_CODE'].astype(str)))
if sin_matriz:
    print(f'AVISO: POSPAGO sin filas emitibles (sin precio en el PDP): {sin_matriz}')
if omitidos:
    print(f'AVISO: filas sin OFFER_PRICE omitidas: {omitidos}')
