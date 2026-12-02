import json
import re
import xml.etree.ElementTree as ET
from concurrent.futures import ThreadPoolExecutor

import requests

# %% FUNCIONES AUXILIARES

VALORES_VACIOS = {'', 'vacio', 'nan'}

# Atributos "set of string" en BM: se emiten como <value> por item (como el export de NI)
ATRIBUTOS_LISTA = {
    'cen_otherBenMessages',
    'cen_otherBenDataExtended',
    'cen_outstanding_features',
    'plan_includes',
    'hogar_servicios_adicionales',
}

def es_vacio(valor):
    """True si el valor no tiene contenido: NaN, string vacio o el literal 'vacio'."""
    if valor is None or pd.isna(valor):
        return True
    return str(valor).strip().lower() in VALORES_VACIOS

def texto_atributo(valor):
    """Texto a escribir dentro de un tag: cadena vacia si el valor no tiene contenido.

    ElementTree serializa un tag sin contenido como autocerrado: <brand />.
    """
    return '' if es_vacio(valor) else str(valor)

def formatear_precio(valor):
    """'1,234.5' / '1234,5' / '1234.5' -> '1234.50'. None si no hay un numero valido."""
    if es_vacio(valor):
        return None
    texto = str(valor).strip().replace(' ', '')
    if ',' in texto and '.' in texto:
        texto = texto.replace(',', '')          # coma de miles
    else:
        texto = texto.replace(',', '.')         # coma decimal
    try:
        return f'{float(texto):.2f}'
    except ValueError:
        return None

def create_catalog_header(root):
    """Crea la cabecera del catálogo XML con configuración de imágenes"""
    header = ET.SubElement(root, 'header')
    image_settings = ET.SubElement(header, 'image-settings')

    agregar_ubicacion_imagenes(image_settings)

    # View types
    view_types = ET.SubElement(image_settings, 'view-types')
    for view_type in ['swatch', 'small', 'medium', 'large']:
        ET.SubElement(view_types, 'view-type').text = view_type

    ET.SubElement(image_settings, 'alt-pattern').text = '${productName}'
    ET.SubElement(image_settings, 'title-pattern').text = '${productName}'

    # Root category
    category = ET.SubElement(root, 'category', {'category-id': 'root'})
    ET.SubElement(category, 'online-flag').text = 'true'

def add_basic_product_info(product, min_qty='1', step_qty='1'):
    """Añade elementos básicos comunes a todos los productos"""
    ET.SubElement(product, 'ean')
    ET.SubElement(product, 'upc')
    ET.SubElement(product, 'unit')
    ET.SubElement(product, 'min-order-quantity').text = min_qty
    ET.SubElement(product, 'step-quantity').text = step_qty

def add_descriptions(product, row):
    """Agrega short/long description con el valor de la columna DESCRIPTION.

    Si la columna no existe en la fila, omite ambos elementos. Si existe pero
    viene sin valor, emite los dos tags sin contenido.
    """
    if 'DESCRIPTION' not in row.index:
        return

    descripcion = texto_atributo(row['DESCRIPTION']).strip()

    ET.SubElement(product, 'short-description', {'xml:lang': 'x-default'}).text = descripcion
    ET.SubElement(product, 'long-description', {'xml:lang': 'x-default'}).text = descripcion


def add_product_flags(product, online=True, available=True, searchable=True):
    """Añade flags de disponibilidad del producto"""
    ET.SubElement(product, 'online-flag').text = str(online).lower()
    ET.SubElement(product, 'available-flag').text = str(available).lower()
    ET.SubElement(product, 'searchable-flag').text = str(searchable).lower()

# Tamano de archivo que usa cada view-type en los grupos por color (convencion del export de NI)
TAMANO_POR_VISTA_COLOR = {'large': '1000x1000', 'medium': '640x480', 'small': '312x400'}

_cache_imagenes = None

def _cargar_cache_imagenes():
    global _cache_imagenes
    if _cache_imagenes is None:
        _cache_imagenes = {}
        if IMAGE_CHECK_CACHE and os.path.exists(IMAGE_CHECK_CACHE):
            with open(IMAGE_CHECK_CACHE, encoding='utf-8') as f:
                _cache_imagenes = json.load(f)
    return _cache_imagenes

def _consultar_imagen(path):
    try:
        r = requests.get(IMAGE_CHECK_BASE_URL + path, timeout=20, stream=True)
        r.close()
        return r.status_code == 200
    except requests.RequestException:
        return None  # error de red: no se guarda en cache

def verificar_imagenes(paths):
    """Consulta en paralelo que rutas existen y actualiza la cache en disco."""
    cache = _cargar_cache_imagenes()
    pendientes = [p for p in set(paths) if p not in cache]
    if pendientes:
        print(f'Verificando {len(pendientes)} imagenes en {IMAGE_CHECK_BASE_URL} ...')
        with ThreadPoolExecutor(max_workers=16) as pool:
            for path, existe in zip(pendientes, pool.map(_consultar_imagen, pendientes)):
                if existe is not None:
                    cache[path] = existe
        if IMAGE_CHECK_CACHE:
            with open(IMAGE_CHECK_CACHE, 'w', encoding='utf-8') as f:
                json.dump(cache, f, indent=0, sort_keys=True)

def imagen_existe(path):
    return bool(_cargar_cache_imagenes().get(path))

def imagenes_de_color(carpeta, vista):
    """Rutas existentes <carpeta>/<carpeta>_<k>_<tamano>.jpg, de k=1 hasta el primer faltante."""
    tamano = TAMANO_POR_VISTA_COLOR[vista]
    rutas = []
    for k in range(1, MAX_IMAGENES_POR_COLOR + 1):
        ruta = f'{carpeta}/{carpeta}_{k}_{tamano}.jpg'
        if not imagen_existe(ruta):
            break
        rutas.append(ruta)
    return rutas

def carpeta_por_color(df_children):
    """{color: ITEM_CODE del primer variante de ese color} (asi elige la carpeta el export de NI)."""
    carpetas = {}
    if df_children is None or 'DEF_COLOR' not in df_children.columns:
        return carpetas
    for _, hijo in df_children.iterrows():
        color = texto_atributo(hijo['DEF_COLOR'])
        if color and color not in carpetas:
            carpetas[color] = str(hijo['ITEM_CODE'])
    return carpetas

def candidatas_generales(carpeta, vista):
    """Convencion de NI para el grupo general: large _1.._3_312x400, medium/small _1_210x180."""
    if vista == 'large':
        return [f'{carpeta}/{carpeta}_{i}_312x400.jpg' for i in range(1, 4)]
    return [f'{carpeta}/{carpeta}_1_210x180.jpg']

def rutas_generales(carpeta, vista):
    """Grupo general (sin color).

    Con verificacion activa sigue al Colab de imagenes de NI ([NI_DEV]-claro_base_product_images):
    todas las <carpeta>_<k>_312x400.jpg existentes, iguales para small, medium y large.
    Si no existe ninguna (o no se verifica) se usa la convencion del script original
    (asi, si se suben despues, quedan enlazadas sin regenerar el XML).
    """
    if IMAGE_CHECK_BASE_URL:
        existentes = []
        for k in range(1, MAX_IMAGENES_POR_COLOR + 1):
            ruta = f'{carpeta}/{carpeta}_{k}_312x400.jpg'
            if not imagen_existe(ruta):
                break
            existentes.append(ruta)
        if existentes:
            return existentes
    return candidatas_generales(carpeta, vista)

def precargar_verificacion_imagenes(dfs_hijos):
    """Arma todas las rutas candidatas de los grupos por color y las verifica de una vez."""
    if not IMAGE_CHECK_BASE_URL:
        return
    rutas = []
    for df_children in dfs_hijos:
        if df_children is not None and len(df_children):
            primera = str(df_children.iloc[0]['ITEM_CODE'])
            rutas += [f'{primera}/{primera}_{k}_312x400.jpg' for k in range(1, MAX_IMAGENES_POR_COLOR + 1)]
        for carpeta in carpeta_por_color(df_children).values():
            for tamano in TAMANO_POR_VISTA_COLOR.values():
                rutas += [f'{carpeta}/{carpeta}_{k}_{tamano}.jpg' for k in range(1, MAX_IMAGENES_POR_COLOR + 1)]
    verificar_imagenes(rutas)

def add_product_images(product, product_code, df_children=None):
    """Añade grupos de imágenes con la misma estructura que el export de NI.

    Por cada view-type (large, medium, small):
      - un grupo general con la carpeta del primer variante
        (large: _1.._3_312x400, medium/small: _1_210x180)
      - un grupo por color (<variation attribute-id="cen_color">) con las imagenes que existen
        en la carpeta del primer variante de ese color (large: 1000x1000, medium: 640x480,
        small: 312x400). Solo se emite si hay al menos una imagen verificada.
    """
    grupos_color = {}
    if IMAGE_CHECK_BASE_URL and df_children is not None:
        carpetas = carpeta_por_color(df_children)
        for color, carpeta in carpetas.items():
            for vista in TAMANO_POR_VISTA_COLOR:
                rutas = imagenes_de_color(carpeta, vista)
                if rutas:
                    grupos_color.setdefault(vista, []).append((color, rutas))
            if not imagenes_de_color(carpeta, 'large'):
                imagenes_faltantes.append(f'{carpeta} ({color})')

    images = ET.SubElement(product, 'images')
    for img_type in ['large', 'medium', 'small']:
        image_group = ET.SubElement(images, 'image-group', {'view-type': img_type})
        for ruta in rutas_generales(product_code, img_type):
            ET.SubElement(image_group, 'image', {'path': ruta})

        for color, rutas in grupos_color.get(img_type, []):
            grupo = ET.SubElement(images, 'image-group', {'view-type': img_type})
            ET.SubElement(grupo, 'variation', {'attribute-id': 'cen_color', 'value': color})
            for ruta in rutas:
                ET.SubElement(grupo, 'image', {'path': ruta})

# Carpetas de color sin imagenes verificadas; se reporta al final
imagenes_faltantes = []

def add_store_attributes(product):
    """Añade atributos de tienda con valores por defecto"""
    store_attrs = ET.SubElement(product, 'store-attributes')
    for flag in ['force-price-flag', 'non-inventory-flag', 'non-revenue-flag', 'non-discountable-flag']:
        ET.SubElement(store_attrs, flag).text = 'false'

def create_variation_attribute(attributes, attr_id, display_name, values):
    """Crea un atributo de variación con sus valores"""
    if len(values) == 0:
        return

    # Ordenar valores si es cen_modality: Prepago primero, luego Postpago
    if attr_id == 'cen_modality':
        values_list = list(values)
        sorted_values = []
        # Agregar PREPAGO primero si existe
        if 'PREPAGO' in values_list:
            sorted_values.append('PREPAGO')
        # Agregar POSPAGO después si existe
        if 'POSPAGO' in values_list:
            sorted_values.append('POSPAGO')
        # Agregar cualquier otro valor que no sea PREPAGO ni POSPAGO
        for v in values_list:
            if v not in ['PREPAGO', 'POSPAGO']:
                sorted_values.append(v)
        values = sorted_values

    variation_attr = ET.SubElement(attributes, 'variation-attribute', {
        'attribute-id': attr_id,
        'variation-attribute-id': attr_id
    })
    ET.SubElement(variation_attr, 'display-name', {'xml:lang': 'x-default'}).text = display_name
    variation_values = ET.SubElement(variation_attr, 'variation-attribute-values')

    emitidos = set()
    for value in values:
        # Formatear valores específicos
        formatted_value = texto_atributo(value)
        if attr_id == 'cen_modality':
            if formatted_value == 'PREPAGO':
                formatted_value = 'Prepago'
            elif formatted_value == 'POSPAGO':
                formatted_value = 'Postpago'
            elif formatted_value == 'OTRO':
                formatted_value = 'Accesorios'

        # Valores distintos sin contenido colapsan todos en value=""
        if formatted_value in emitidos:
            continue
        emitidos.add(formatted_value)

        variation_value = ET.SubElement(variation_values, 'variation-attribute-value', {'value': formatted_value})
        ET.SubElement(variation_value, 'display-value', {'xml:lang': 'x-default'}).text = formatted_value

def convert_values_custom_attribute(custom_attrs, attr_value, _attr_id):
    """Formatea y crea custom-attribute para cen_otherBenDataExtended con múltiples valores

    Transforma valores separados por saltos de línea o viñetas en elementos <value> individuales
    Ejemplo:
        Input: "Redes ilimitadas por 15 días\\n10GB de navegación\\nRecibe..."
        Output: <custom-attribute attribute-id="cen_otherBenDataExtended">
                  <value>Redes ilimitadas por 15 días</value>
                  <value>10GB de navegación</value>
                  ...
                </custom-attribute>
    """
    custom_attr = ET.SubElement(custom_attrs, 'custom-attribute', {'attribute-id': _attr_id})

    # Cada item empieza con un guion (o viñeta) al inicio, tras salto de linea o tras un espacio:
    # "- a\n- b", "-a\n-b" y "a - b" se separan; "Wi-Fi" u "Octa-Core" no.
    values = [v.strip() for v in re.split(r'(?:^|\n|(?<=\s))[-•]\s*', attr_value) if v.strip()]

    # Crear elementos <value> para cada beneficio
    for value in values:
        ET.SubElement(custom_attr, 'value').text = value

def add_product_variations(product, df_prod_attr):
    """Añade variaciones (color, almacenamiento, modalidad) a un producto padre"""

    variations = ET.SubElement(product, 'variations')
    attributes = ET.SubElement(variations, 'attributes')

    # Separar por tipo de producto
    df_prepago_pospago = df_prod_attr[(df_prod_attr['ATTR_CONF_TIPOPRODUCTO'] == 'PREPAGO') | (df_prod_attr['ATTR_CONF_TIPOPRODUCTO'] == 'POSPAGO')]
    df_otro = df_prod_attr[df_prod_attr['ATTR_CONF_TIPOPRODUCTO'] == 'OTRO']

    # PREPAGO/POSPAGO: 3 variaciones (color, almacenamiento, modalidad)
    if not df_prepago_pospago.empty:
        create_variation_attribute(attributes, 'cen_color', 'Color', df_prepago_pospago['DEF_COLOR'].unique())
        create_variation_attribute(attributes, 'cen_storage', 'Almacenamiento', df_prepago_pospago['DEF_CAPACIDAD'].unique())
        create_variation_attribute(attributes, 'cen_modality', 'Modalidad', df_prepago_pospago['ATTR_CONF_TIPOPRODUCTO'].unique())

    # OTRO: solo variación de color
    if not df_otro.empty:
        create_variation_attribute(attributes, 'cen_color', 'Color', df_otro['DEF_COLOR'].unique())

    # SKUs de variantes (todos)
    variants = ET.SubElement(variations, 'variants')
    for idx, row in enumerate(df_prod_attr.iterrows()):
        _, product_row = row
        is_default = 'true' if idx == 0 else 'false'
        ET.SubElement(variants, 'variant', {
            'product-id': product_row['ITEM_CODE'],
            'default': is_default
        })

def convert_boolean_support(custom_attrs, attribute_id, attr_value):
    """Crea custom-attribute booleano a partir de Yes/No.

    "Yes"/"yes" -> "true". "No"/"no" o cualquier otro valor -> "false".
    (El vacio no llega aqui: el bucle emite la etiqueta sin contenido.)
    Ejemplo:
        Input: "Yes"
        Output: <custom-attribute attribute-id="cen_sim_analogic_support">true</custom-attribute>
    """
    bool_value = 'true' if str(attr_value).strip().lower() == 'yes' else 'false'
    custom_attr = ET.SubElement(custom_attrs, 'custom-attribute', {'attribute-id': attribute_id})
    custom_attr.text = bool_value

def create_datasheet(custom_attrs):
    """Crea custom-attribute para cenDataSheet con HTML y CSS embebido

    Genera un custom-attribute con estilos CSS y estructura HTML para mostrar
    especificaciones técnicas del producto en formato de tarjetas
    """
    datasheet_html = '''<style type="text/css">
    .data-sheet-container {
        display: grid;
        gap: 22px;
        grid-template-columns: repeat(auto-fill, 436px);
        -webkit-box-pack: center;
        -ms-flex-pack: center;
        -webkit-justify-content: center;
        justify-content: center;
    }

    .data-sheet-element {
        width: 436px;
        margin-top: 22px;
    }

    .data-sheet-card-header {
        display: -webkit-box;
        display: -webkit-flex;
        display: -ms-flexbox;
        display: flex;
        gap: 8px;
        width: 100%;
        height: 56px;
        border-radius: 12px 12px 0px 0px;
        background-color: #F4F4F4;
        -webkit-box-pack: center;
        -ms-flex-pack: center;
        -webkit-justify-content: center;
        justify-content: center;
        -webkit-align-items: center;
        -webkit-box-align: center;
        -ms-flex-align: center;
        align-items: center;
        font-size: 16px;
        color: #3C3C3C;
        font-family: Roboto Medium;
    }

    .data-sheet-card-body {
        padding: 12px;
    }

    .data-sheet-card-body-row {
        display: -webkit-box;
        display: -webkit-flex;
        display: -ms-flexbox;
        display: flex;
        border-bottom: 1px solid #F4F4F4;
        margin-bottom: 0.5rem;
        padding-bottom: 0.5rem;
    }

    .data-sheet-card-body-title {
        width: 50%;
        font-size: 14px;
        line-height: 21px;
        font-weight: 400;
        color: #6C6C6C;
    }

    .data-sheet-card-body-description {
        width: 50%;
        font-size: 14px;
        line-height: 21px;
        font-weight: 400;
        color: #3C3C3C;
    }

    .data-sheet-card-body-subtitle-container {
        display: -webkit-box;
        display: -webkit-flex;
        display: -ms-flexbox;
        display: flex;
        border-bottom: 1px solid #F4F4F4;
        margin-bottom: 0.5rem;
        padding-bottom: 0.5rem;
        -webkit-box-pack: center;
        -ms-flex-pack: center;
        -webkit-justify-content: center;
        justify-content: center;
    }

    .data-sheet-card-body-subtitle-text {
        font-size: 16px;
        line-height: 21px;
        font-weight: 500;
        color: #3C3C3C;
    }

    @media (max-width: 1024px) {
        .data-sheet-container {
            grid-template-columns: repeat(auto-fill, 345px);
        }

        .data-sheet-element {
            width: 345px;
        }
    }
</style>
<div class="data-sheet-container">
    <div class="css-0">
        <div class="data-sheet-card">
            <div class="data-sheet-card-header"><img alt="" src="Procesador.svg?$staticlink$" title="" />
                <p>Procesador</p>
            </div>
            <div class="data-sheet-card-body">
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Modelo</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_general_procesador}}</p>
                </div>
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Sistema operativo</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_general_sistema_operativo}}</p>
                </div>
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Tipo de SIM</p>
                    <p class="data-sheet-card-body-description">{{c_cen_esim_support}}</p>
                </div>
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Testeo</p>
                    <p class="data-sheet-card-body-description">{{testoooo}}</p>
                </div>
            </div>
        </div>
        <div class="data-sheet-card">
            <div class="data-sheet-card-header"><img alt="Imagen de bluetooth" src="Conectividad.svg?$staticlink$"
                    title="" />
                <p>Conectividad</p>
            </div>
            <div class="data-sheet-card-body">
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Bluetooh</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_conectividad_bluetooth}}</p>
                </div>
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Estéreo Bluetooh</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_conectividad_bluetooth_st}}</p>
                </div>
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Wi-fi</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_conectividad_wifi}}</p>
                </div>
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">GPS</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_conectividad_gps}}</p>
                </div>
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Bandas</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_conectividad_banda}}</p>
                </div>
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Tarjeta SIM</p>
                    <p class="data-sheet-card-body-description">{{c_cen_esim_support}}</p>
                </div>
            </div>
        </div>
    </div>
    <div class="css-0">
        <div class="data-sheet-card">
            <div class="data-sheet-card-header"><img alt="" src="Chip.svg?$staticlink$" title="" />
                <p>Memoria</p>
            </div>
            <div class="data-sheet-card-body">
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Almacenamiento</p>
                    <p class="data-sheet-card-body-description">{{c_cen_storage}}</p>
                </div>
            </div>
        </div>
        <div class="data-sheet-card">
            <div class="data-sheet-card-header"><img alt="" src="Camara.svg?$staticlink$" title="" />
                <p>Cámara</p>
            </div>
            <div class="data-sheet-card-body">
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Cámara frontal</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_entretenimiento_camara_frontal}}</p>
                </div>
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Flash</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_entretenimiento_flash}}</p>
                </div>
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Enfoque</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_entretenimiento_enfoque}}</p>
                </div>
                <div class="data-sheet-card-body-subtitle-container">
                    <p class="data-sheet-card-body-subtitle-text">Frontal</p>
                </div>
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Resolución</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_entretenimiento_camara_frontal}}</p>
                </div>
                <div class="data-sheet-card-body-subtitle-container">
                    <p class="data-sheet-card-body-subtitle-text">Trasera estándar</p>
                </div>
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Resolución</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_entretenimiento_camara_trasera}}</p>
                </div>
            </div>
        </div>
        <div class="data-sheet-card">
            <div class="data-sheet-card-header"><img alt="Imagen de Caracteristicas"
                    src="Caracteristicas.svg?$staticlink$" title="" />
                <p>Características</p>
            </div>
            <div class="data-sheet-card-body">
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Video</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_entretenimiento_video}}</p>
                </div>
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Videollamada</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_general_videollamada}}</p>
                </div>
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Color</p>
                    <p class="data-sheet-card-body-description">{{c_cen_color}}</p>
                </div>
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Flash</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_entretenimiento_flash}}</p>
                </div>
            </div>
        </div>
    </div>
    <div class="css-0">
        <div class="data-sheet-card">
            <div class="data-sheet-card-header"><img alt="Imagen de audio" src="Audio.svg?$staticlink$" title="" />
                <p>Audio</p>
            </div>
            <div class="data-sheet-card-body">
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Música</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_entretenimiento_musica}}</p>
                </div>
            </div>
        </div>
        <div class="data-sheet-card">
            <div class="data-sheet-card-header"><img alt="Imagen de estrella" src="Diseño.svg?$staticlink$" title="" />
                <p>Diseño</p>
            </div>
            <div class="data-sheet-card-body">
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Tamaño</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_resumen_tamano}}</p>
                </div>
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Peso</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_resumen_peso}}</p>
                </div>
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Dimensiones del teléfono</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_general_dimensiones}}</p>
                </div>
            </div>
        </div>
        <div class="data-sheet-card">
            <div class="data-sheet-card-header"><img alt="Imagen de batería" src="Bateria.svg?$staticlink$" title="" />
                <p>Batería</p>
            </div>
            <div class="data-sheet-card-body">
                <div class="data-sheet-card-body-row">
                    <p class="data-sheet-card-body-title">Capacidad de la batería</p>
                    <p class="data-sheet-card-body-description">{{c_attr_techspech_general_bateria_capacidad}}</p>
                </div>
            </div>
        </div>
    </div>
</div>'''

    custom_attr = ET.SubElement(custom_attrs, 'custom-attribute', {'attribute-id': 'cenDataSheet'})
    custom_attr.text = datasheet_html

def add_custom_attributes(product, row, df_columns):
    """Añade custom attributes del producto basados en prefijos"""
    custom_attrs = ET.SubElement(product, 'custom-attributes')

    # Atributos conocidos que no deben importarse como custom attributes
    skip_attrs = {'category_code', 'attr_conf_esim', 'attr_conf_tipo_sim'}

    for prefix in ATTR_PREFFIXES:
        for column_name in df_columns:
            if column_name.startswith(prefix) and column_name in row.index:
                attr_id = column_name.lower()
                if attr_id in skip_attrs:
                    continue

                # Sin valor: solo la etiqueta, sin contenido
                if es_vacio(row[column_name]):
                    ET.SubElement(custom_attrs, 'custom-attribute', {'attribute-id': attr_id})
                    continue

                attr_value = str(row[column_name])
                # Los valores que se mapean a codigos se comparan sin espacios sobrantes
                # (en el Sheet de HN viene "Plan con y sin equipo " con espacio final)
                if attr_id in ('cen_modality', 'attr_conf_modalidad', 'attr_conf_tipoproducto'):
                    attr_value = attr_value.strip()

                # Formatear modalidad
                if attr_id == 'cen_modality':
                    if attr_value == 'PREPAGO':
                        attr_value = 'Prepago'
                    elif attr_value == 'POSPAGO':
                        attr_value = 'Postpago'
                if attr_id == 'attr_conf_modalidad':
                    if attr_value == 'Prepago':
                        attr_value = 'PREPAGO'
                    elif attr_value == 'Postpago':
                        attr_value = 'POSTPAGO'
                    elif attr_value == 'Prepago y Postpago':
                        attr_value = 'PREPAGOPOSTPAGO'
                    elif attr_value == 'Planes postpago con equipo':
                        attr_value = 'PLANCONEQUIPO'
                    elif attr_value == 'Planes postpago sin equipo':
                        attr_value = 'PLANSINEQUIPO'
                    elif attr_value == 'Plan con y sin equipo':
                        attr_value = 'PLANCONEQUIPOPLANSINEQUIPO'
                    elif attr_value == 'Avanzado':
                        attr_value = 'AVANZADO' 
                    elif attr_value == 'Avanzado HD':
                        attr_value = 'AVANZADOHD'
                    elif attr_value == 'Avanzado HD Plus':
                        attr_value = 'AVANZADOHDPLUS'
                if attr_id == 'attr_conf_tipoproducto':
                    if attr_value == 'OTRO':
                        attr_value = 'ACCESORIOS'
                ET.SubElement(custom_attrs, 'custom-attribute', {'attribute-id': attr_id}).text = attr_value

    for prefix in CEN_PREFFIXES:
        for column_name in df_columns:
            if column_name.startswith(prefix) and column_name in row.index: # Added column_name in row.index check
                attr_id = column_name

                # La columna del sheet es c_cen_esim_support; el campo en BM es cen_esim_support
                if attr_id == 'c_cen_esim_support':
                    attr_id = 'cen_esim_support'

                # Color, almacenamiento y modalidad se emiten desde el bucle de ATTR
                if attr_id in ['cen_color', 'cen_storage', 'cen_modality']:
                    continue

                # Sin valor: solo la etiqueta, sin contenido
                if es_vacio(row[column_name]):
                    ET.SubElement(custom_attrs, 'custom-attribute', {'attribute-id': attr_id})
                    continue

                attr_value = str(row[column_name])

                # Formatear campos cen
                if attr_id in ATRIBUTOS_LISTA:
                    convert_values_custom_attribute(custom_attrs, attr_value, attr_id)
                elif attr_id in ('cen_sim_analogic_support', 'cen_esim_support'):
                    convert_boolean_support(custom_attrs, attr_id, attr_value)
                else:
                    ET.SubElement(custom_attrs, 'custom-attribute', {'attribute-id': attr_id}).text = attr_value

    for prefix in DESCRIPCION_PREFFIXES:
        for column_name in df_columns:
            if column_name.startswith(prefix) and column_name in row.index:
                attr_id = column_name.lower()

                # Sin valor: solo la etiqueta, sin contenido
                if es_vacio(row[column_name]):
                    ET.SubElement(custom_attrs, 'custom-attribute', {'attribute-id': attr_id})
                    continue

                attr_value = str(row[column_name])
                ET.SubElement(custom_attrs, 'custom-attribute', {'attribute-id': attr_id}).text = attr_value

    for prefix in PLAN_PREFFIXES:
        for column_name in df_columns:
            if column_name.startswith(prefix) and column_name in row.index:
                attr_id = column_name.lower()

                # Sin valor: solo la etiqueta, sin contenido
                if es_vacio(row[column_name]):
                    ET.SubElement(custom_attrs, 'custom-attribute', {'attribute-id': attr_id})
                    continue

                attr_value = str(row[column_name])
                if attr_id in ATRIBUTOS_LISTA:
                    convert_values_custom_attribute(custom_attrs, attr_value, attr_id)
                else:
                    ET.SubElement(custom_attrs, 'custom-attribute', {'attribute-id': attr_id}).text = attr_value

    for prefix in HOGAR_PREFFIXES:
        for column_name in df_columns:
            if column_name.startswith(prefix) and column_name in row.index:
                attr_id = column_name.lower()

                # Sin valor: solo la etiqueta, sin contenido
                if es_vacio(row[column_name]):
                    ET.SubElement(custom_attrs, 'custom-attribute', {'attribute-id': attr_id})
                    continue

                attr_value = str(row[column_name])
                if attr_id in ATRIBUTOS_LISTA:
                    convert_values_custom_attribute(custom_attrs, attr_value, attr_id)
                else:
                    ET.SubElement(custom_attrs, 'custom-attribute', {'attribute-id': attr_id}).text = attr_value

    create_datasheet(custom_attrs)

def create_plan_options_for_phone(options, item_code, df_relations, df_plans):
    """Crea opciones de planes para un teléfono POSPAGO"""
    related_plans = df_relations[df_relations['ITEM_CODE'] == item_code]

    if related_plans.empty or len(related_plans) == 0:
        return

    # Crear product-option específico
    product_option = ET.SubElement(options, 'option', {'option-id': PRODUCT_OPTION_PLAN})
    ET.SubElement(product_option, 'sort-mode').text = 'price'
    option_values = ET.SubElement(product_option, 'option-values')

    # Filtrar por PAYMENT_TERM y eliminar duplicados por PLAN_CODE, default primero.
    # El orden es estable: entre los no-default se respeta el de la pestana.
    # La matriz se lee como texto, asi que el plazo se compara como texto
    unique_plans = related_plans[related_plans['PAYMENT_TERM'].astype(str).str.strip() == str(PAYMENT_TERM)]
    unique_plans = unique_plans.drop_duplicates(subset=['PLAN_CODE'], keep='first')
    # La columna DEFAULT es opcional: si la pestana no la trae, se respeta su orden
    if 'DEFAULT' in unique_plans.columns:
        unique_plans = unique_plans.sort_values(by='DEFAULT', ascending=False, kind='stable')
    unique_plans = unique_plans.reset_index(drop=True)

    # El default lo marca la columna DEFAULT de la matriz de precios (1 = default).
    # Solo cuentan los planes que se van a emitir; si ninguno viene marcado, cae al primero.
    emitibles = [c for c in unique_plans['PLAN_CODE'].astype(str) if c in df_plans['ITEM_CODE'].values]
    marcados = [str(fila['PLAN_CODE']) for _, fila in unique_plans.iterrows()
                if pd.notna(fila.get('DEFAULT')) and str(fila['DEFAULT']).strip() in ('1', '1.0')
                and str(fila['PLAN_CODE']) in emitibles]
    plan_default = marcados[0] if marcados else (emitibles[0] if emitibles else None)
    if not emitibles:
        print(f"AVISO: {item_code} (POSPAGO) no tiene ningun plan de su matriz en la pestana de planes "
              f"(PLAN_CODE: {sorted(set(unique_plans['PLAN_CODE'].astype(str)))}); quedara sin planes")

    # Iterar sobre planes relacionados
    for idx_plan, plan_row in unique_plans.iterrows():
        plan_code = str(plan_row['PLAN_CODE'])

        # Validar que PLAN_CODE exista en df_products_options
        if plan_code not in df_plans['ITEM_CODE'].values:
            continue

        if PRECIO_FIJO_OPCION is not None:
            offer_price = PRECIO_FIJO_OPCION
        else:
            # La matriz puede usar coma decimal; el XML necesita punto y 2 decimales (como en NI)
            offer_price = formatear_precio(plan_row['OFFER_PRICE'])
            if offer_price is None:
                print(f"AVISO: {item_code} / {plan_code} sin OFFER_PRICE en la matriz; se omite el plan")
                continue

        # Obtener nombre del plan
        plan_info = df_plans[df_plans['ITEM_CODE'] == plan_code]
        plan_name = plan_info['NAME'].values[0] if not plan_info.empty else plan_code

        # Default segun la columna DEFAULT de la matriz de precios
        is_default = 'true' if plan_code == plan_default else 'false'

        option_value = ET.SubElement(option_values, 'option-value', {'value-id': plan_code, 'default': is_default})
        ET.SubElement(option_value, 'display-value', {'xml:lang': 'x-default'}).text = plan_name
        option_prices = ET.SubElement(option_value, 'option-value-prices')
        ET.SubElement(option_prices, 'option-value-price', {'currency': CURRENCY}).text = offer_price

    # Una opcion sin valores no sirve en el storefront: no se emite
    if len(option_values) == 0:
        options.remove(product_option)
        return

    # Si el default se salto (p.ej. sin precio), el primero emitido pasa a ser default
    if not any(v.get('default') == 'true' for v in option_values):
        option_values[0].set('default', 'true')

def create_phone_options_for_plan(options, plan_code, df_relations, df_phones):
    """Crea opciones de teléfonos para un plan CON EQUIPO"""
    related_phones = df_relations[df_relations['PLAN_CODE'] == plan_code]

    if related_phones.empty or len(related_phones) == 0:
        return

    # Crear product-option específico para teléfonos
    product_option = ET.SubElement(options, 'option', {'option-id': 'planPostpagoTelefonoOptions'})
    ET.SubElement(product_option, 'sort-mode').text = 'position'
    option_values = ET.SubElement(product_option, 'option-values')

    # Eliminar duplicados por ITEM_CODE
    unique_phones = related_phones.drop_duplicates(subset=['ITEM_CODE'], keep='first')
    
    # Recolectar solo los códigos padres sin duplicados
    added_codes = set()
    idx_for_default = 0

    # Agregar solo los teléfonos padres
    for idx_phone, phone_row in unique_phones.iterrows():
        phone_code = str(phone_row['ITEM_CODE'])

        # Verificar existencia en df_phones
        if phone_code not in df_phones['ITEM_CODE'].values:
            continue

        # Buscar el padre
        parent_rows = df_phones[df_phones['ITEM_CODE'] == phone_code]
        if parent_rows.empty:
            continue
            
        parent_code = str(parent_rows.iloc[0].get('PRODUCT_CODE_TELV2', ''))
        if not parent_code:
            continue
            
        # Evitar duplicados
        if parent_code in added_codes:
            continue
            
        added_codes.add(parent_code)
        is_default = 'true' if idx_for_default == 0 else 'false'
        idx_for_default += 1

        option_value = ET.SubElement(option_values, 'option-value', {'value-id': parent_code, 'default': is_default})
        ET.SubElement(option_value, 'display-value', {'xml:lang': 'x-default'}).text = parent_code
        ET.SubElement(option_value, 'product-id-modifier').text = parent_code
        option_prices = ET.SubElement(option_value, 'option-value-prices')
        ET.SubElement(option_prices, 'option-value-price', {'currency': CURRENCY}).text = '0.00'
        
        # Agregar también los hijos de este padre (solo postpago)
        children_phones = df_phones[
            (df_phones['PRODUCT_CODE_TELV2'] == parent_code) &
            (df_phones['ATTR_CONF_TIPOPRODUCTO'] == 'POSPAGO')
        ]
        for _, child_row in children_phones.iterrows():
            child_code = str(child_row['ITEM_CODE'])
            
            # Evitar duplicados de hijos
            if child_code in added_codes:
                continue
                
            added_codes.add(child_code)
            
            child_option_value = ET.SubElement(option_values, 'option-value', {'value-id': child_code, 'default': 'false'})
            ET.SubElement(child_option_value, 'display-value', {'xml:lang': 'x-default'}).text = child_code
            ET.SubElement(child_option_value, 'product-id-modifier').text = child_code
            child_option_prices = ET.SubElement(child_option_value, 'option-value-prices')
            ET.SubElement(child_option_prices, 'option-value-price', {'currency': CURRENCY}).text = '0.00'

def add_product_options(product, row, df_relations, df_plans, df_phones):
    """Añade opciones de producto según tipo (POSPAGO, PREPAGO, PLAN)"""
    tipo_producto = row['ATTR_CONF_TIPOPRODUCTO']

    if tipo_producto == 'POSPAGO':
        options = ET.SubElement(product, 'options')
        create_plan_options_for_phone(options, str(row['ITEM_CODE']), df_relations, df_plans)
        ET.SubElement(options, 'shared-option', {'option-id': 'postpagoOptions'})
        ET.SubElement(options, 'shared-option', {'option-id': 'mesesContratoOptions'})

    elif tipo_producto == 'PREPAGO':
        options = ET.SubElement(product, 'options')
        ET.SubElement(options, 'shared-option', {'option-id': 'prepagoOptions'})

    elif tipo_producto == 'PLAN':
        options = ET.SubElement(product, 'options')

        if row['CLASIFICACION'] == 'CON EQUIPO':
            create_phone_options_for_plan(options, str(row['ITEM_CODE']), df_relations, df_phones)
            ET.SubElement(options, 'shared-option', {'option-id': 'mesesContratoOptions'})
            ET.SubElement(options, 'shared-option', {'option-id': 'planConEquipoOptions'})

        elif row['CLASIFICACION'] == 'SIN EQUIPO':
            ET.SubElement(options, 'shared-option', {'option-id': 'planSinEquipoOptions'})
            ET.SubElement(options, 'shared-option', {'option-id': 'mesesContratoOptions'})
            
        elif row['CLASIFICACION'] == 'CON Y SIN EQUIPO':
            create_phone_options_for_plan(options, str(row['ITEM_CODE']), df_relations, df_phones)
            ET.SubElement(options, 'shared-option', {'option-id': 'planConEquipoOptions'})
            ET.SubElement(options, 'shared-option', {'option-id': 'planSinEquipoOptions'})
            ET.SubElement(options, 'shared-option', {'option-id': 'mesesContratoOptions'})

def create_product_options(parent, df_options, name):
    """Crea product options generales (shared options)"""
    product_option = ET.SubElement(parent, 'product-option', {'option-id': name})
    ET.SubElement(product_option, 'display-name', {'xml:lang': 'x-default'}).text = name
    option_values = ET.SubElement(product_option, 'option-values')

    for idx, row in enumerate(df_options.iterrows()):
        _, option_row = row
        is_default = 'true' if idx == 0 else 'false'
        option = ET.SubElement(option_values, 'option-value', {'value-id': str(option_row['OPTION_CODE']), 'default': is_default})
        ET.SubElement(option, 'display-value', {'xml:lang': 'x-default'}).text = str(option_row['OPTION_NAME'])
        option_prices = ET.SubElement(option, 'option-value-prices')
        ET.SubElement(option_prices, 'option-value-price', {'currency': CURRENCY}).text = f"{float(option_row['OPTION_PRICE']):.2f}"

# %% CONSTRUCCIÓN DEL CATÁLOGO

# Crear el elemento raíz del XML
root = ET.Element('catalog')
root.set('xmlns', 'http://www.demandware.com/xml/impex/catalog/2006-10-31')
root.set('catalog-id', MASTER_CATALOG_NAME)

# Crear cabecera
create_catalog_header(root)


# %% CREACIÓN DE PRODUCTOS PADRES (CON VARIACIONES)

def create_parent_product(root, row, df, df_children):
    """Crea un producto padre con sus variaciones"""
    # Determinar product-id según dataframe
    if df is df_products_base_codes:
        product_id = str(row['PRODUCT_CODE_TELV2'])
        display_name = row['NOMBRE_RESUMIDO'].replace('\n', '<br />')
    else:
        product_id = str(row['PRODUCT_CODE'])
        display_name = row['NAME'].replace('\n', '<br />')

    # Crear producto
    product = ET.SubElement(root, 'product', {'product-id': product_id})
    add_basic_product_info(product)

    # Display name y descripciones
    ET.SubElement(product, 'display-name', {'xml:lang': 'x-default'}).text = display_name
    add_descriptions(product, row)

    add_product_flags(product)
    # Carpeta general = primer variante (el mismo que va como default en <variants>)
    add_product_images(product, str(df_children.iloc[0]['ITEM_CODE']), df_children)

    if 'FILT_MARCA' in row.index:
        ET.SubElement(product, 'brand').text = texto_atributo(row['FILT_MARCA'])

    custom_attrs = ET.SubElement(product, 'custom-attributes')
    if 'ATTR_TEXTO_CUOTAS' in row.index:
        ET.SubElement(custom_attrs, 'custom-attribute', {'attribute-id': 'attr_texto_cuotas'}).text = texto_atributo(row['ATTR_TEXTO_CUOTAS'])

    if 'cen_5g' in row.index:
        ET.SubElement(custom_attrs, 'custom-attribute', {'attribute-id': 'cen_5g'}).text = texto_atributo(row['cen_5g'])
    if 'cen_esim' in row.index:
        ET.SubElement(custom_attrs, 'custom-attribute', {'attribute-id': 'cen_esim'}).text = texto_atributo(row['cen_esim'])
    
    if str(row['ATTR_CONF_TIPOPRODUCTO']) == 'OTRO':
        ET.SubElement(custom_attrs, 'custom-attribute', {'attribute-id': 'attr_conf_tipoproducto'}).text = 'ACCESORIOS'

    add_product_variations(product, df_children)
    add_store_attributes(product)

def hijos_de(df, row):
    """Variantes de un producto padre."""
    if df is df_products_base_codes:
        return df_products[df_products['PRODUCT_CODE_TELV2'] == row['PRODUCT_CODE_TELV2']]
    if df is df_products_base_codes_plan_fijo:
        return df_products_plan_fijo[df_products_plan_fijo['PRODUCT_CODE'] == row['PRODUCT_CODE']]
    return df_products_options[df_products_options['PRODUCT_CODE'] == row['PRODUCT_CODE']]

dataframes_base_codes = [df_products_base_codes, df_products_base_codes_plan_fijo, df_products_base_codes_plan]
padres = [(df, row, hijos_de(df, row)) for df in dataframes_base_codes for _, row in df.iterrows()]

# Verifica de una sola vez (en paralelo y con cache) que imagenes por color existen
precargar_verificacion_imagenes([hijos for _, _, hijos in padres])

for df, row, df_children in padres:
    create_parent_product(root, row, df, df_children)


# %% CREACIÓN DE PRODUCTOS INDIVIDUALES (HIJOS)

def create_child_product(root, row, df_columns):
    """Crea un producto individual (hijo/variante)"""
    product = ET.SubElement(root, 'product', {'product-id': str(row['ITEM_CODE'])})
    add_basic_product_info(product)

    # Display name y descripciones
    ET.SubElement(product, 'display-name', {'xml:lang': 'x-default'}).text = row['NAME']
    add_descriptions(product, row)

    add_product_flags(product)
    # Los hijos son variantes: BM rechaza imagenes en variantes ("Images can be added to master
    # product only"), las imagenes van solo en el padre (igual que en el export de NI).

    if 'FILT_MARCA' in row.index:
        ET.SubElement(product, 'brand').text = texto_atributo(row['FILT_MARCA'])

    # Custom attributes
    add_custom_attributes(product, row, df_columns)

    # Product options
    add_product_options(product, row, df_products_master_relations_phone_plan,
                       df_products_options, df_products)

    # Store attributes
    add_store_attributes(product)

dataframes_base = [df_products, df_products_plan_fijo, df_products_options]
for df in dataframes_base:
    for _, row in df.iterrows():
        create_child_product(root, row, df.columns)


# %% CREACIÓN DE PRODUCT OPTIONS GENERALES (SHARED)

# Definir opciones compartidas
shared_options = {
    'prepagoOptions': {
        'OPTION_CODE': ['PRLN'],
        'OPTION_NAME': ['Línea Nueva'],
        'OPTION_PRICE': [60.00]
    },
    'postpagoOptions': {
        'OPTION_CODE': ['PPLN', 'PPR'],
        'OPTION_NAME': ['Línea Nueva', 'Renueva tu equipo'],
        'OPTION_PRICE': [0.00, 0.00]
    },
    'mesesContratoOptions': {
        'OPTION_CODE': ['18'],
        'OPTION_NAME': ['18 meses'],
        'OPTION_PRICE': [0.00]
    },
    'planConEquipoOptions': {
        'OPTION_CODE': ['PCELN', 'PCERP'],
        'OPTION_NAME': ['Línea nueva', 'Renueva tu plan'],
        'OPTION_PRICE': [0.00, 0.00]
    },
    'planSinEquipoOptions': {
        'OPTION_CODE': ['PSELN', 'PSER'],
        'OPTION_NAME': ['Línea nueva', 'Renovación'],
        'OPTION_PRICE': [0.00, 0.00]
    }
}

# Crear cada shared option
for option_name, option_data in shared_options.items():
    create_product_options(root, pd.DataFrame(option_data), option_name)

# %% EXPORTAR XML
tree = ET.ElementTree(root)
ET.indent(tree, space='    ')
archivo_master = f'{PREFIJO_SALIDA}-master.xml'
tree.write(archivo_master, encoding='utf-8', xml_declaration=True)

print(f'Generado {archivo_master}: {len(root.findall("product"))} productos')
if IMAGE_CHECK_BASE_URL:
    if imagenes_faltantes:
        print(f'AVISO: {len(imagenes_faltantes)} colores sin imagenes 1000x1000 en {IMAGE_CHECK_BASE_URL}: '
              f'{sorted(imagenes_faltantes)}')