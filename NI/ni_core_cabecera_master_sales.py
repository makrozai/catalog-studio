# %% Constantes
import os

PAIS = 'NI'
MASTER_CATALOG_NAME = 'NI_master_catalog'
SALES_CATALOG_NAME = 'NI_catalog_storefront'

# Las imagenes viven dentro del catalogo (WebDAV Catalogs/NI_master_catalog/default/<ITEM_CODE>/):
# el header usa <internal-location base-path="/"/>, igual que el export de staging.
IMAGE_BASE_PATH = '/'

# Si tiene valor, el header usa <external-location> con esta URL en vez de <internal-location>.
IMAGE_EXTERNAL_BASE_URL = None

# URL publica para verificar que imagen existe antes de referenciarla. En NI las imagenes
# de los productos que ya estan en staging se toman del backup (ni_staging_merge.py), asi que
# no se verifica: None emite la convencion fija para los productos nuevos.
IMAGE_CHECK_BASE_URL = None
IMAGE_CHECK_CACHE = None
# Maximo de imagenes por color que se buscan (solo si se verifica)
MAX_IMAGENES_POR_COLOR = 8

# Moneda del catalogo (tal como figura en la matriz)
CURRENCY = 'NIO'
# Plazo de financiamiento vigente en Nicaragua
PAYMENT_TERM = 18

# Precio fijo temporal para las opciones de plan (prueba).
# None = toma el OFFER_PRICE de la matriz de precios (price_master).
PRECIO_FIJO_OPCION = '666.00'

# Prefijo de los archivos generados (se escriben en el directorio actual)
PREFIJO_SALIDA = os.environ.get('NI_PREFIJO_SALIDA', 'NI-cargaX')

ATTR_PREFFIXES = ['ATTR_CHARS_', 'ATTR_TECHSPECH_', 'ATTR_CONF_', 'ATTR_DETALLE_', 'CEN_COLOR', 'CEN_STORAGE', 'CEN_MODALITY', 'CATEGORY_CODE', 'attr_conf_modalidad', 'ATTR_TEXTO_CUOTAS', 
                'attr_linea_fija_beneficio',
                'attr_promocion_corta_desc',
                'attr_internet_beneficio',
                'attr_canales_beneficio']
CEN_PREFFIXES = ['cen_', 'c_cen_esim_support', 'pageTitle']
DESCRIPCION_PREFFIXES = ['descripcion_']
PLAN_PREFFIXES = ['plan_']
HOGAR_PREFFIXES = ['hogar_']

PRODUCT_OPTION_PLAN = 'planesPostpagoOptions'

# %% Carga de datos (Google Sheet)

import csv
import io
import os

import gspread
import pandas as pd

# Fuente unica: el Google Sheet de carga inicial de NI y sus 4 pestanas
SHEET_ID = os.environ.get('NI_SHEET_ID', "1rWHw_0w1R182zzNgyis7ygY5xsGX9bwT1k-mLjALceY")

# Credenciales de la cuenta de servicio (solo se usan fuera de Colab)
RUTA_CREDENCIALES = os.path.expanduser("~/.config/gspread/service_account.json")

# (nombre de la pestana, posicion de respaldo si el nombre llegara a cambiar)
HOJA_EQUIPOS    = ('BASE EQUIPOS_ACC_EQUIPOS HOGAR', 0)   # prepago, pospago y accesorios
HOJA_PLANES     = ('PLANES POSTPAGO', 1)                  # planes y plan fijo
HOJA_RELACIONES = ('price_master_claroni', 2)             # relacion telefono-plan
HOJA_CATEGORIAS = ('CATEGORY_SALES', 3)                   # arbol de categorias del catalogo de ventas


def agregar_ubicacion_imagenes(image_settings):
    """<external-location> si IMAGE_EXTERNAL_BASE_URL tiene valor; si no, <internal-location> (como NI)."""
    import xml.etree.ElementTree as ET
    if IMAGE_EXTERNAL_BASE_URL:
        externa = ET.SubElement(image_settings, 'external-location')
        ET.SubElement(externa, 'http-url').text = IMAGE_EXTERNAL_BASE_URL
        ET.SubElement(externa, 'https-url').text = IMAGE_EXTERNAL_BASE_URL
    else:
        ET.SubElement(image_settings, 'internal-location', {'base-path': IMAGE_BASE_PATH})


def conectar():
    """En Colab autentica con la sesion del usuario; en local, con la cuenta de servicio."""
    try:
        from google.auth import default
        from google.colab import auth
        auth.authenticate_user()
        credenciales, _ = default()
        return gspread.authorize(credenciales)
    except ImportError:
        if not os.path.exists(RUTA_CREDENCIALES):
            raise FileNotFoundError(
                f"No se encontraron las credenciales en {RUTA_CREDENCIALES}")
        return gspread.service_account(filename=RUTA_CREDENCIALES)


spreadsheet = conectar().open_by_key(SHEET_ID)
pestanas = {ws.title: ws for ws in spreadsheet.worksheets()}
print("Pestanas encontradas:", list(pestanas))


def leer_hoja(hoja):
    """Devuelve la pestana como dataframe, con los valores tal cual figuran en el Sheet.

    Se lee todo como texto a proposito: si pandas infiere los tipos, una columna
    de enteros con alguna celda vacia pasa a float64 y 24 termina saliendo como
    24.0 en el XML.
    """
    nombre, posicion = hoja
    if nombre in pestanas:
        ws = pestanas[nombre]
    else:
        titulos = list(pestanas)
        if posicion >= len(titulos):
            raise KeyError(f"No se encontro la pestana '{nombre}'. Disponibles: {titulos}")
        ws = pestanas[titulos[posicion]]
        print(f"AVISO: no existe la pestana '{nombre}', se usa '{ws.title}' (posicion {posicion})")

    buffer = io.StringIO()
    csv.writer(buffer).writerows(ws.get_all_values())
    buffer.seek(0)
    return pd.read_csv(buffer, dtype=str)


def sin_duplicados(df, nombre):
    """Un ITEM_CODE repetido generaria el mismo <product> dos veces: se queda la primera fila."""
    repetidos = df[df['ITEM_CODE'].duplicated(keep='first')]['ITEM_CODE']
    if not repetidos.empty:
        print(f"AVISO: {nombre[0]}: se descartan {len(repetidos)} filas con ITEM_CODE repetido: "
              f"{sorted(repetidos.unique())}")
    return df.drop_duplicates(subset=['ITEM_CODE'], keep='first').reset_index(drop=True)


def derivar_category_code(df):
    """Completa CATEGORY_CODE vacio con la ruta CATEGORIA TELV2/SUBCATEGORIA TELV2/CATEGORIA TERCER NIVEL.

    En el Sheet de NI la pestana de equipos trae la categoria en esas 3 columnas y el
    CATEGORY_CODE vacio. Un CATEGORY_CODE con valor se respeta tal cual.
    """
    columnas = [c for c in ('CATEGORIA TELV2', 'SUBCATEGORIA TELV2', 'CATEGORIA TERCER NIVEL') if c in df.columns]
    if not columnas:
        return df
    if 'CATEGORY_CODE' not in df.columns:
        df['CATEGORY_CODE'] = pd.NA

    def ruta(fila):
        actual = fila['CATEGORY_CODE']
        if pd.notna(actual) and str(actual).strip():
            return actual
        segmentos = [str(fila[c]).strip() for c in columnas if pd.notna(fila[c]) and str(fila[c]).strip()]
        return '/'.join(segmentos) if segmentos else pd.NA

    df['CATEGORY_CODE'] = df.apply(ruta, axis=1)
    return df


df_products_master = derivar_category_code(sin_duplicados(leer_hoja(HOJA_EQUIPOS), HOJA_EQUIPOS))
df_products_master_plan = sin_duplicados(leer_hoja(HOJA_PLANES), HOJA_PLANES)
df_products_master_relations_phone_plan = leer_hoja(HOJA_RELACIONES)
df_sales_categories = leer_hoja(HOJA_CATEGORIAS)
# df_products: df de pre, pos y otros
df_products = df_products_master
# df_products_plan_fijo: df solo de plan fijo
df_products_plan_fijo = df_products_master_plan[df_products_master_plan['ATTR_CONF_TIPOPRODUCTO'] == 'PLANFIJO'].copy()
# df_products_options: df solo de planes
df_products_options = df_products_master_plan[df_products_master_plan['ATTR_CONF_TIPOPRODUCTO'] == 'PLAN'].copy()

df_products['CEN_COLOR']    = df_products['DEF_COLOR']
df_products['CEN_STORAGE']  = df_products['DEF_CAPACIDAD']
df_products['CEN_MODALITY']  = df_products['ATTR_CONF_TIPOPRODUCTO']

df_products_plan_fijo['CEN_COLOR']    = df_products_plan_fijo['DEF_COLOR']
df_products_plan_fijo['CEN_STORAGE']  = df_products_plan_fijo['DEF_CAPACIDAD']
df_products_plan_fijo['CEN_MODALITY']  = df_products_plan_fijo['ATTR_CONF_TIPOPRODUCTO']

df_products_options['CEN_COLOR']    = df_products_options['DEF_COLOR']
df_products_options['CEN_STORAGE']  = df_products_options['DEF_CAPACIDAD']
df_products_options['CEN_MODALITY']  = df_products_options['ATTR_CONF_TIPOPRODUCTO']

# %% Limpieza de dataframes

dataframes_to_clean = [df_products, df_products_plan_fijo, df_products_options]

for df in dataframes_to_clean:

    if 'DEF_COLOR' in df.columns: df['DEF_COLOR'] = df['DEF_COLOR'].fillna('vacio')
    if 'DEF_CAPACIDAD' in df.columns: df['DEF_CAPACIDAD'] = df['DEF_CAPACIDAD'].fillna('vacio')
    if 'DEF_PANTALLA' in df.columns: df['DEF_PANTALLA'] = df['DEF_PANTALLA'].fillna('vacio')
    if 'FILT_MARCA' in df.columns: df['FILT_MARCA'] = df['FILT_MARCA'].fillna('vacio')
    if 'ATTR_CHARS_MAIN_PILA' in df.columns: df['ATTR_CHARS_MAIN_PILA'] = df['ATTR_CHARS_MAIN_PILA'].fillna('vacio')
    if 'ATTR_TECHSPECH_RESUMEN_TAMANO' in df.columns: df['ATTR_TECHSPECH_RESUMEN_TAMANO'] = df['ATTR_TECHSPECH_RESUMEN_TAMANO'].fillna('vacio')
    if 'FILT_SISTEMA_OPERATIVO' in df.columns: df['FILT_SISTEMA_OPERATIVO'] = df['FILT_SISTEMA_OPERATIVO'].fillna('vacio')
    if 'ATTR_CONF_TIPOPLAN' in df.columns: df['ATTR_CONF_TIPOPLAN'] = df['ATTR_CONF_TIPOPLAN'].fillna('vacio')
    if 'ATTR_CHARS_EXT_A_DESC' in df.columns: df['ATTR_CHARS_EXT_A_DESC'] = df['ATTR_CHARS_EXT_A_DESC'].fillna('vacio')
    if 'ATTR_CHARS_EXT_B_DESC' in df.columns: df['ATTR_CHARS_EXT_B_DESC'] = df['ATTR_CHARS_EXT_B_DESC'].fillna('vacio')
    if 'ATTR_CHARS_EXT_C_DESC' in df.columns: df['ATTR_CHARS_EXT_C_DESC'] = df['ATTR_CHARS_EXT_C_DESC'].fillna('vacio')

    if 'NAME' in df.columns: df['NAME'] = df['NAME'].str.replace('\n', '-')
    if 'DESCRIPTION' in df.columns: df['DESCRIPTION'] = df['DESCRIPTION'].str.replace('\n', '-')
    if 'ATTR_CHARS_EXT_A_DESC' in df.columns: df['ATTR_CHARS_EXT_A_DESC'] = df['ATTR_CHARS_EXT_A_DESC'].str.replace('\n', '-')
    if 'ATTR_CHARS_EXT_B_DESC' in df.columns: df['ATTR_CHARS_EXT_B_DESC'] = df['ATTR_CHARS_EXT_B_DESC'].str.replace('\n', '-')
    if 'ATTR_CHARS_EXT_C_DESC' in df.columns: df['ATTR_CHARS_EXT_C_DESC'] = df['ATTR_CHARS_EXT_C_DESC'].str.replace('\n', '-')

    if 'NAME' in df.columns: df['NAME'] = df['NAME'].str.normalize('NFKD').str.encode('ascii', errors='ignore').str.decode('utf-8')
    if 'DESCRIPTION' in df.columns: df['DESCRIPTION'] = df['DESCRIPTION'].str.normalize('NFKD').str.encode('ascii', errors='ignore').str.decode('utf-8')
    if 'ATTR_CHARS_EXT_A_DESC' in df.columns: df['ATTR_CHARS_EXT_A_DESC'] = df['ATTR_CHARS_EXT_A_DESC'].str.normalize('NFKD').str.encode('ascii', errors='ignore').str.decode('utf-8')
    if 'ATTR_CHARS_EXT_B_DESC' in df.columns: df['ATTR_CHARS_EXT_B_DESC'] = df['ATTR_CHARS_EXT_B_DESC'].str.normalize('NFKD').str.encode('ascii', errors='ignore').str.decode('utf-8')
    if 'ATTR_CHARS_EXT_C_DESC' in df.columns: df['ATTR_CHARS_EXT_C_DESC'] = df['ATTR_CHARS_EXT_C_DESC'].str.normalize('NFKD').str.encode('ascii', errors='ignore').str.decode('utf-8')

# Padres (pre, pos y otros)
df_products_base_codes = df_products.drop_duplicates(subset=['PRODUCT_CODE_TELV2'])
# Padres (plan fijo)
df_products_base_codes_plan_fijo = df_products_plan_fijo.drop_duplicates(subset=['PRODUCT_CODE'])
# Padres (plan)
df_products_base_codes_plan = df_products_options.drop_duplicates(subset=['PRODUCT_CODE'])

