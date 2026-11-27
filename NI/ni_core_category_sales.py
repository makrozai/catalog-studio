# %% Catalogo de ventas: categorias
import xml.etree.ElementTree as ET


# df_sales_categories se carga en la cabecera desde la pestana CATEGORY_SALES


# Crear el elemento raíz del XML
root = ET.Element('catalog')
root.set('xmlns', 'http://www.demandware.com/xml/impex/catalog/2006-10-31')
root.set('catalog-id', SALES_CATALOG_NAME)


# Crear el elemento 'header'
header = ET.SubElement(root, 'header')


# Crear el elemento 'image-settings' dentro de 'header'
image_settings = ET.SubElement(header, 'image-settings')


# Crear elementos dentro de 'image-settings'
agregar_ubicacion_imagenes(image_settings)


view_types = ET.SubElement(image_settings, 'view-types')
for view_type in ['large', 'medium', 'small', 'swatch']:
    view = ET.SubElement(view_types, 'view-type')
    view.text = view_type


ET.SubElement(image_settings, 'alt-pattern').text = '${productname}'
ET.SubElement(image_settings, 'title-pattern').text = '${productname}'


# Crear los elementos 'category'
categories = [
    {
        "category-id": "root",
        "display-name": "Sales Catalog",
        "custom-attributes": [
            {"attribute-id": "enableCompare", "value": "false"},
            {"attribute-id": "showInMenu", "value": "true"}
        ],
        "refinement-definitions": [
            # Los 3 primeros con nombre y orden tal como estan en el export de NI_catalog_storefront
            {
                "type": "attribute",
                "bucket-type": "none",
                "attribute-id": "attr_tipo_tecnologia",
                "system": "false",
                "display-name": "Tipo de plan",
                "value-set": "search-result",
                "sort-mode": "value-count",
                "sort-direction": "descending",
                "cutoff-threshold": "5"
            },
            {
                "type": "attribute",
                "bucket-type": "none",
                "attribute-id": "attr_conf_modalidad",
                "system": "false",
                "display-name": "Modalidad",
                "value-set": "search-result",
                "sort-mode": "value-count",
                "sort-direction": "descending",
                "cutoff-threshold": "5"
            },
            {
                "type": "attribute",
                "bucket-type": "none",
                "attribute-id": "attr_chars_titulo_internet",
                "system": "false",
                "display-name": "Internet",
                "value-set": "search-result",
                "sort-mode": "value-count",
                "sort-direction": "descending",
                "cutoff-threshold": "5"
            },
            {
                "type": "attribute",
                "bucket-type": "none",
                "attribute-id": "brand",
                "system": "true",
                "display-name": "Marca",
                "value-set": "search-result",
                "sort-mode": "value-name",
                "sort-direction": "ascending",
                "cutoff-threshold": "5"
            },
            {
                "type": "attribute",
                "bucket-type": "none",
                "attribute-id": "cenPromotions",
                "system": "false",
                "display-name": "Promociones",
                "value-set": "search-result",
                "sort-mode": "value-name",
                "sort-direction": "ascending",
                "cutoff-threshold": "5"
            },
            {
                "type": "promotion",
                "bucket-type": "none",
                "display-name": "Promociones",
                "sort-mode": "value-count",
                "sort-direction": "ascending",
                "cutoff-threshold": "5"
            },
            {
                "type": "attribute",
                "bucket-type": "values",
                "attribute-id": "cen_storage",
                "system": "false",
                "display-name": "Capacidad de almacenamiento",
                "value-set": "search-result",
                "sort-mode": "value-name",
                "sort-direction": "ascending",
                "unbucketed-values-mode": "show-values",
                "cutoff-threshold": "5"
            },
            {
                "type": "attribute",
                "bucket-type": "none",
                "attribute-id": "cen_color",
                "system": "false",
                "display-name": "Color",
                "value-set": "search-result",
                "sort-mode": "value-name",
                "sort-direction": "ascending",
                "cutoff-threshold": "5"
            },
            {
                "type": "attribute",
                "bucket-type": "none",
                "attribute-id": "cenReleaseYear",
                "system": "false",
                "display-name": "Año",
                "value-set": "search-result",
                "sort-mode": "value-name",
                "sort-direction": "ascending",
                "cutoff-threshold": "5"
            },
            {
                "type": "price",
                "bucket-type": "none",
                "display-name": "Precio",
                "sort-mode": "value-count",
                "sort-direction": "ascending",
                "cutoff-threshold": "0"
            }
        ]
    }
]


# Función para agregar atributos personalizados
def add_custom_attributes(parent_element, attributes):
    custom_attributes = ET.SubElement(parent_element, 'custom-attributes')
    for attr in attributes:
        ET.SubElement(custom_attributes, 'custom-attribute', {'attribute-id': attr['attribute-id']}).text = attr['value']


# Función para agregar definiciones de refinamiento
def add_refinement_definitions(parent_element, definitions):
    refinement_definitions = ET.SubElement(parent_element, 'refinement-definitions')
    for definition in definitions:
        refinement_def = ET.SubElement(refinement_definitions, 'refinement-definition')
        for key, value in definition.items():
            if key == 'bucket-definitions':
                bucket_defs = ET.SubElement(refinement_def, 'bucket-definitions')
                for bucket in value:
                    bucket_elem = ET.SubElement(bucket_defs, 'price-bucket')
                    bucket_elem.set('currency', bucket['currency'])
                    ET.SubElement(bucket_elem, 'display-name', {'xml:lang':'x-default'}).text = bucket['display-name']
                    ET.SubElement(bucket_elem, 'threshold').text = bucket['threshold']
            elif key == 'type' or key == 'bucket-type' or key == 'system' or key == 'attribute-id':
              refinement_def.set(key, value)
            elif key == 'display-name':
              ET.SubElement(refinement_def, key, {'xml:lang':'x-default'}).text = value
            else :
              ET.SubElement(refinement_def, key).text = str(value)


# AMC-COMMENT: Creacion de categoria root
for category in categories:
  category_elem = ET.SubElement(root, 'category', {'category-id': category['category-id']})
  ET.SubElement(category_elem, 'display-name', attrib={'xml:lang': 'x-default'}).text = category['display-name']
  ET.SubElement(category_elem, 'online-flag').text = 'true'
  add_custom_attributes(category_elem, category.get('custom-attributes', []))
  add_refinement_definitions(category_elem, category.get('refinement-definitions', []))


# AMC-COMMENT: Definir estructura de árbol de categorías desde la pestana CATEGORY_SALES
# La hoja es la fuente de verdad: cada fila declara su NAME y de quien cuelga en PARENT_CODE.
def filas_validas_de_categorias(df):
    """Descarta las filas cuyo CATEGORY_CODE no coincide con su ruta real en el arbol.

    En la pestana de HN conviven el arbol vigente (telefonos/pospago,
    equipos-y-accesorios/accesorios-moviles/tablets, ...) y filas de un arbol viejo
    (prepago/celulares/apple/16promax, otros/accesorios/..., postpago/..., planserviciofijo/...)
    que generan decenas de categorias sin productos visibles en el menu.
    Una fila es valida si su CATEGORY_CODE es exactamente la cadena de PARENT_CODE hasta root
    seguida de su NAME. Asi se conservan tambien las categorias vigentes aun vacias (como en NI).
    """
    def datos(fila):
        nombre = str(fila['NAME']).strip()
        codigo = str(fila['CATEGORY_CODE']).strip().strip('/')
        padre = None if pd.isna(fila['PARENT_CODE']) else str(fila['PARENT_CODE']).strip()
        return nombre, codigo, padre

    # 1) Coherencia local: el ultimo segmento es el NAME y el anteultimo es el PARENT_CODE
    candidatas = {}
    for idx, fila in df.iterrows():
        nombre, codigo, padre = datos(fila)
        segmentos = codigo.split('/')
        if segmentos[-1] == nombre and padre == (segmentos[-2] if len(segmentos) > 1 else None):
            candidatas[idx] = (nombre, codigo, padre)
    padre_de = {nombre: padre for nombre, _, padre in candidatas.values()}

    # 2) Coherencia completa: subiendo por los padres hasta root se reconstruye el CATEGORY_CODE.
    #    Un padre sin fila propia (equipos-y-accesorios, planes-pospago, ...) cuelga de root.
    def ruta(nombre):
        cadena, visitados = [], set()
        while nombre and nombre not in visitados:
            visitados.add(nombre)
            cadena.append(nombre)
            nombre = padre_de.get(nombre)
        return '/'.join(reversed(cadena))

    validas, descartadas = [], []
    for idx, fila in df.iterrows():
        nombre, codigo, _ = datos(fila)
        if idx in candidatas and ruta(nombre) == codigo:
            validas.append(idx)
        else:
            descartadas.append(f'{codigo} -> {nombre}')
    return df.loc[validas], descartadas

df_sales_categories_validas, categorias_descartadas = filas_validas_de_categorias(df_sales_categories)
if categorias_descartadas:
    print(f'AVISO: se descartan {len(categorias_descartadas)} filas de CATEGORY_SALES que no '
          f'coinciden con su ruta (arbol viejo):')
    for c in categorias_descartadas:
        print('   ', c)

category_hierarchy = {}
category_descriptions = {}

for index, category in df_sales_categories_validas.iterrows():
    category_name = str(category['NAME']).strip()
    parent_code = category['PARENT_CODE']
    category_hierarchy[category_name] = 'root' if pd.isna(parent_code) else str(parent_code).strip()

    if pd.notna(category['DESCRIPTION']):
        category_descriptions[category_name] = str(category['DESCRIPTION'])

# AMC-COMMENT: Las ramas principales que solo figuran como PARENT_CODE (sin fila propia
# en la hoja) se deducen y cuelgan de root
ramas_deducidas = set()
for parent_code in df_sales_categories_validas['PARENT_CODE'].dropna().unique():
    if str(parent_code).strip() not in category_hierarchy:
        category_hierarchy[str(parent_code).strip()] = 'root'
        ramas_deducidas.add(str(parent_code).strip())

# Una rama deducida que ningun producto usa (p.ej. planserviciofijo/planesclarohogar, del arbol
# viejo pero coherente) se descarta completa. Las vacias dentro de ramas usadas se conservan, como en NI.
ramas_usadas = set()
for df_uso in (df_products, df_products_plan_fijo, df_products_options):
    for codigo in df_uso['CATEGORY_CODE'].dropna():
        for ruta in str(codigo).split('\n'):
            segmentos = [s for s in ruta.strip().split('/') if s]
            if segmentos:
                ramas_usadas.add(segmentos[0])

def raiz_de(categoria):
    vistos = set()
    while category_hierarchy.get(categoria, 'root') != 'root' and categoria not in vistos:
        vistos.add(categoria)
        categoria = category_hierarchy[categoria]
    return categoria

ramas_sin_uso = ramas_deducidas - ramas_usadas
if ramas_sin_uso:
    eliminar = [c for c in category_hierarchy if raiz_de(c) in ramas_sin_uso]
    print(f'AVISO: se descartan ramas sin productos {sorted(ramas_sin_uso)}: {sorted(eliminar)}')
    for c in eliminar:
        del category_hierarchy[c]


def profundidad_de_categoria(categoria):
    """Cuantos niveles hay entre la categoria y root."""
    niveles = 0
    visitadas = set()
    while categoria in category_hierarchy and categoria not in visitadas:
        visitadas.add(categoria)
        categoria = category_hierarchy[categoria]
        niveles += 1
    return niveles


# AMC-COMMENT: Creacion de categorias (<category category-id="col.NAME">)
# Se emiten de la mas general a la mas especifica para que el padre exista antes que el hijo
for category_name in sorted(category_hierarchy, key=lambda nombre: (profundidad_de_categoria(nombre), nombre)):
    category_elem = ET.SubElement(root, 'category', {'category-id': category_name})
    ET.SubElement(category_elem, 'display-name', attrib={'xml:lang': 'x-default'}).text = category_name

    # Agregar description si la hoja la trae
    if category_name in category_descriptions:
        ET.SubElement(category_elem, 'description', attrib={'xml:lang': 'x-default'}).text = category_descriptions[category_name]

    ET.SubElement(category_elem, 'online-flag').text = 'true'
    ET.SubElement(category_elem, 'parent').text = category_hierarchy[category_name]

    # Agregar elementos vacíos
    ET.SubElement(category_elem, 'template')
    ET.SubElement(category_elem, 'page-attributes')

    add_custom_attributes(category_elem,  [
            {"attribute-id": "enableCompare", "value": "false"},
            {"attribute-id": "showInMenu", "value": "true"}
        ])


# %% Asignacion de productos a categorias

# df_products: df de pre, pos y otros
    # df_prepago_pospago: df de pre y pospago
    # df_otros: df de otros (accesorios)
# df_products_plan_fijo: df solo de plan fijo
# df_products_options: df solo de planes

df_prepago_pospago = df_products[(df_products['ATTR_CONF_TIPOPRODUCTO'] == 'PREPAGO') | (df_products['ATTR_CONF_TIPOPRODUCTO'] == 'POSPAGO')]
df_otro = df_products[df_products['ATTR_CONF_TIPOPRODUCTO'] == 'OTRO']

def cadena_de_categorias(categoria):
    """Devuelve la categoria y todos sus ancestros segun el arbol, de la mas general a la mas especifica.

    Camina category_hierarchy hacia arriba hasta root (root no se asigna).
    """
    cadena = []
    actual = categoria
    while actual and actual != 'root' and actual not in cadena:
        cadena.append(actual)
        actual = category_hierarchy.get(actual)

    return list(reversed(cadena))


def categorias_de_producto(category_code):
    """Devuelve todas las categorias del arbol a las que pertenece un producto.

    El CATEGORY_CODE es la ruta de la categoria hoja
    ('equipos-y-accesorios/accesorio-movil/audifonos') y una celda puede traer
    varias rutas separadas por salto de linea. De cada ruta se toma la hoja y se
    expande su rama completa. El resultado va de la mas general a la mas especifica.
    """
    if pd.isna(category_code):
        return []

    resultado = []
    for ruta in str(category_code).split('\n'):
        segmentos = [s.strip() for s in ruta.strip().split('/') if s.strip()]
        if not segmentos:
            continue
        cadena = cadena_de_categorias(segmentos[-1])
        # La ruta tiene que existir completa en el arbol: una hoja desconocida (bateria, tablets)
        # o colgada de otro padre (accesorios-moviles/ultra-wifi) no se asigna y se avisa.
        if segmentos[-1] not in category_hierarchy or cadena != segmentos:
            rutas_fuera_del_arbol.add('/'.join(segmentos))
            continue
        for categoria in cadena:
            if categoria not in resultado:
                resultado.append(categoria)

    return resultado


rutas_fuera_del_arbol = set()


def asignar_productos(df, columna_producto):
    """Asigna cada producto a su categoria hoja y a todos sus niveles superiores."""
    asignados = set()
    primarios = set()

    for index, row in df.iterrows():
        product_id = str(row[columna_producto])

        for categoria in categorias_de_producto(row['CATEGORY_CODE']):
            if (categoria, product_id) in asignados:
                continue
            asignados.add((categoria, product_id))

            category_assignment = ET.SubElement(root, 'category-assignment')
            category_assignment.set('category-id', categoria)
            category_assignment.set('product-id', product_id)

            # Un producto solo puede tener una categoria primaria: la rama principal
            if product_id not in primarios:
                primarios.add(product_id)
                ET.SubElement(category_assignment, 'primary-flag').text = 'true'


# Telefonos: el producto padre y cada variante van a la categoria de modalidad y a telefono
asignar_productos(df_prepago_pospago, 'PRODUCT_CODE_TELV2')
asignar_productos(df_prepago_pospago, 'ITEM_CODE')

# Accesorios, plan fijo y planes: solo el producto hijo
asignar_productos(df_otro, 'ITEM_CODE')
asignar_productos(df_products_plan_fijo, 'ITEM_CODE')
asignar_productos(df_products_options, 'ITEM_CODE')


# %% Exportar XML
# Crear el árbol XML y escribirlo en un archivo
tree = ET.ElementTree(root)
ET.indent(tree, space='    ')
archivo_sales = f'{PREFIJO_SALIDA}-sales.xml'
tree.write(archivo_sales, encoding='utf-8', xml_declaration=True)

todos_los_items = (set(df_products['ITEM_CODE'].astype(str))
                   | set(df_products_plan_fijo['ITEM_CODE'].astype(str))
                   | set(df_products_options['ITEM_CODE'].astype(str)))
sin_categoria = sorted(todos_los_items - {a.get('product-id') for a in root.findall('category-assignment')})
print(f'Generado {archivo_sales}: {len(root.findall("category"))} categorias, '
      f'{len(root.findall("category-assignment"))} asignaciones')
if rutas_fuera_del_arbol:
    print(f'AVISO: rutas de CATEGORY_CODE que no existen en el arbol (no se asignan): {sorted(rutas_fuera_del_arbol)}')
if sin_categoria:
    print(f'AVISO: {len(sin_categoria)} productos sin categoria (no se veran en el storefront): {sin_categoria}')

