"""Fusiona en los XML generados de NI las configuraciones hechas a mano en staging.

Entrada: master y sales generados desde el Sheet + el export (backup) de staging.
Regla general: el Sheet gana en todo lo que genera; staging solo completa lo que el
Sheet no genera. Los productos que solo existen en staging no se agregan ni se borran.

Lo que se toma de staging:
- Master, por producto en comun: <images> (con alt/title), <page-attributes> (SEO) y
  <classification-category>; ademas los custom attributes con valor que el generado no trae
  (ni vacios). Si el generado trae el atributo, gana el Sheet.
- Sales, por categoria en comun: display-names (todos los idiomas), <page-attributes> y
  custom attributes (showInMenu, cenCategoryTitle, ...). La descripcion sale del Sheet.
- Sales: categorias que solo existen en staging (marcas, renovacion, ...) completas, y sus
  asignaciones para productos que siguen en el master generado.
- Sales: productos sin ninguna asignacion en el generado heredan las de staging (cuando su
  categoria existe en el arbol fusionado).
- Sales: categorias de marca. Todo producto asignado cuya <brand> coincide con el id de una
  categoria se asigna a ella; si la categoria de marca no cuelga de root (samsung bajo
  telefonos), solo los productos ya asignados a esa categoria padre.

Uso:  python NI/ni_staging_merge.py <master_gen> <sales_gen> <master_stg> <sales_stg> <master_out> <sales_out> [reporte.json]
"""
import copy
import json
import re
import sys
import unicodedata
import xml.etree.ElementTree as ET

NS = 'http://www.demandware.com/xml/impex/catalog/2006-10-31'
XML_LANG = '{http://www.w3.org/XML/1998/namespace}lang'

# Orden de los hijos segun el XSD de catalogo (solo los que se insertan importan)
ORDEN_PRODUCTO = [
    'ean', 'upc', 'unit', 'unit-quantity', 'min-order-quantity', 'step-quantity', 'display-name',
    'short-description', 'long-description', 'store-force-price-flag', 'store-non-inventory-flag',
    'store-non-revenue-flag', 'store-non-discountable-flag', 'online-flag', 'online-from', 'online-to',
    'available-flag', 'searchable-flag', 'searchable-if-unavailable-flag', 'images', 'tax-class-id',
    'brand', 'manufacturer-name', 'manufacturer-sku', 'search-placement', 'search-rank',
    'sitemap-included-flag', 'sitemap-changefrequency', 'sitemap-priority', 'page-attributes',
    'custom-attributes', 'bundled-products', 'retail-set-products', 'product-set-products', 'options',
    'variations', 'product-links', 'classification-category', 'pinterest-enabled-flag',
    'facebook-enabled-flag', 'store-attributes',
]
ORDEN_CATEGORIA = [
    'display-name', 'description', 'online-flag', 'online-from', 'online-to', 'variation-groups',
    'parent', 'position', 'thumbnail', 'image', 'template', 'search-placement', 'search-rank',
    'sitemap-included-flag', 'sitemap-changefrequency', 'sitemap-priority', 'page-attributes',
    'custom-attributes', 'category-links', 'refinement-definitions',
]


def q(tag):
    return f'{{{NS}}}{tag}'


def local(el):
    return el.tag.split('}', 1)[-1]


def insertar_en_orden(padre, nuevo, orden):
    """Inserta `nuevo` antes del primer hijo que va despues segun `orden` (o al final)."""
    posicion = orden.index(local(nuevo))
    for i, hijo in enumerate(list(padre)):
        nombre = local(hijo)
        if nombre in orden and orden.index(nombre) > posicion:
            padre.insert(i, nuevo)
            return
    padre.append(nuevo)


def reemplazar(padre, nuevo, orden):
    """Reemplaza todos los hijos con el tag de `nuevo` por una copia de `nuevo`."""
    for viejo in padre.findall(nuevo.tag):
        padre.remove(viejo)
    insertar_en_orden(padre, copy.deepcopy(nuevo), orden)


def por_id(root, tag, atributo):
    return {el.get(atributo): el for el in root.findall(q(tag))}


def texto_attr(custom_attribute):
    """Valor comparable: listas unidas por salto de linea y fines de linea normalizados."""
    valores = custom_attribute.findall(q('value'))
    if valores:
        texto = '\n'.join((v.text or '').strip() for v in valores)
    else:
        texto = (custom_attribute.text or '').strip()
    return texto.replace('\r\n', '\n').replace('\r', '\n')


def custom_attrs(el):
    contenedor = el.find(q('custom-attributes'))
    if contenedor is None:
        return {}
    return {c.get('attribute-id'): texto_attr(c) for c in contenedor.findall(q('custom-attribute'))}


def tiene_contenido(el):
    return el is not None and len(el) > 0


def normalizar_marca(texto):
    texto = unicodedata.normalize('NFKD', texto or '').encode('ascii', 'ignore').decode()
    return re.sub(r'\s+', '-', texto.strip().lower())


# %% Master

def merge_master(gen_root, stg_root):
    generados = por_id(gen_root, 'product', 'product-id')
    staging = por_id(stg_root, 'product', 'product-id')
    reporte = {
        'solo_staging': sorted(set(staging) - set(generados)),
        'solo_generado': sorted(set(generados) - set(staging)),
        'imagenes_de_staging': [], 'seo_de_staging': [], 'classification_de_staging': [],
        'atributos_de_staging': {}, 'diferencias_atributos': {}, 'online_flag_distinto': [],
    }

    for pid in sorted(set(generados) & set(staging)):
        gen, stg = generados[pid], staging[pid]

        imagenes = stg.find(q('images'))
        if tiene_contenido(imagenes):
            reemplazar(gen, imagenes, ORDEN_PRODUCTO)
            reporte['imagenes_de_staging'].append(pid)

        seo = stg.find(q('page-attributes'))
        if tiene_contenido(seo):
            reemplazar(gen, seo, ORDEN_PRODUCTO)
            reporte['seo_de_staging'].append(pid)

        clasificacion = stg.find(q('classification-category'))
        if clasificacion is not None and (clasificacion.text or '').strip():
            reemplazar(gen, clasificacion, ORDEN_PRODUCTO)
            reporte['classification_de_staging'].append(pid)

        for attr in completar_atributos(gen, stg):
            reporte['atributos_de_staging'].setdefault(attr, []).append(pid)

        # Reporte de lo que el Sheet cambia respecto de staging (el Sheet gana). Se calcula
        # despues de completar, asi que solo lista atributos que el XML generado trae.
        attrs_gen, attrs_stg = custom_attrs(gen), custom_attrs(stg)
        for attr in sorted(attrs_gen):
            if attrs_gen.get(attr, '') != attrs_stg.get(attr, ''):
                reporte['diferencias_atributos'].setdefault(attr, []).append(pid)
        flag_gen, flag_stg = gen.find(q('online-flag')), stg.find(q('online-flag'))
        if flag_gen is not None and flag_stg is not None and flag_gen.text != flag_stg.text:
            reporte['online_flag_distinto'].append(pid)

    reporte['atributos_de_staging'] = {k: sorted(v) for k, v in sorted(reporte['atributos_de_staging'].items())}
    return reporte


def completar_atributos(gen, stg):
    """Copia a `gen` los custom attributes de `stg` con valor que `gen` no trae (ni vacios).

    Si el generado trae el atributo, aunque sea vacio, gana el Sheet. Devuelve los ids copiados.
    """
    attrs_stg = stg.find(q('custom-attributes'))
    if attrs_stg is None:
        return []
    contenedor = gen.find(q('custom-attributes'))
    existentes = set() if contenedor is None else \
        {c.get('attribute-id') for c in contenedor.findall(q('custom-attribute'))}
    copiados = []
    for attr in attrs_stg.findall(q('custom-attribute')):
        attr_id = attr.get('attribute-id')
        if attr_id in existentes or not texto_attr(attr).strip():
            continue
        if contenedor is None:
            contenedor = ET.Element(q('custom-attributes'))
            insertar_en_orden(gen, contenedor, ORDEN_PRODUCTO)
        contenedor.append(copy.deepcopy(attr))
        existentes.add(attr_id)
        copiados.append(attr_id)
    return copiados


# %% Sales

def refinements(categoria):
    """Firma comparable de los refinements de una categoria (tipo + atributo, en orden)."""
    return [(r.get('type'), r.get('attribute-id'))
            for r in categoria.findall(f"{q('refinement-definitions')}/{q('refinement-definition')}")]


def marcas_de_productos(master_root):
    """product-id -> marca normalizada; un padre sin <brand> hereda la de sus variantes."""
    productos = por_id(master_root, 'product', 'product-id')
    marcas = {}
    for pid, producto in productos.items():
        brand = producto.find(q('brand'))
        if brand is not None and (brand.text or '').strip():
            marcas[pid] = normalizar_marca(brand.text)
    for pid, producto in productos.items():
        if pid in marcas:
            continue
        for variante in producto.findall(f"{q('variations')}/{q('variants')}/{q('variant')}"):
            if variante.get('product-id') in marcas:
                marcas[pid] = marcas[variante.get('product-id')]
                break
    return marcas


def nueva_asignacion(gen_root, categoria, producto, primaria=False):
    asignacion = ET.Element(q('category-assignment'), {'category-id': categoria, 'product-id': producto})
    if primaria:
        ET.SubElement(asignacion, q('primary-flag')).text = 'true'
    return asignacion


def merge_sales(gen_root, stg_root, master_root):
    categorias_gen = por_id(gen_root, 'category', 'category-id')
    categorias_stg = por_id(stg_root, 'category', 'category-id')
    productos_master = set(por_id(master_root, 'product', 'product-id'))
    reporte = {'categorias_con_textos_de_staging': [], 'categorias_de_staging': [],
               'asignaciones_de_staging': [], 'fallback_staging': {}, 'marcas': {},
               'refinements_distintos': []}

    # 1) Categorias en comun: textos y custom attributes de staging
    for cid in sorted(set(categorias_gen) & set(categorias_stg)):
        gen, stg = categorias_gen[cid], categorias_stg[cid]
        if cid == 'root':
            if refinements(gen) != refinements(stg):
                reporte['refinements_distintos'].append(cid)
            continue
        nombres = stg.findall(q('display-name'))
        if nombres:
            for viejo in gen.findall(q('display-name')):
                gen.remove(viejo)
            for i, nombre in enumerate(nombres):
                gen.insert(i, copy.deepcopy(nombre))
        seo = stg.find(q('page-attributes'))
        if tiene_contenido(seo):
            reemplazar(gen, seo, ORDEN_CATEGORIA)
        attrs_stg = stg.find(q('custom-attributes'))
        if tiene_contenido(attrs_stg):
            contenedor = gen.find(q('custom-attributes'))
            if contenedor is None:
                contenedor = ET.Element(q('custom-attributes'))
                insertar_en_orden(gen, contenedor, ORDEN_CATEGORIA)
            existentes = {c.get('attribute-id'): c for c in contenedor.findall(q('custom-attribute'))}
            for attr in attrs_stg.findall(q('custom-attribute')):
                if attr.get('attribute-id') in existentes:
                    contenedor.remove(existentes[attr.get('attribute-id')])
                contenedor.append(copy.deepcopy(attr))
        reporte['categorias_con_textos_de_staging'].append(cid)

    # 2) Categorias que solo estan en staging, despues de la ultima categoria generada
    hijos = list(gen_root)
    posicion = max(i for i, h in enumerate(hijos) if local(h) == 'category') + 1 \
        if categorias_gen else len(hijos)
    solo_staging = [c for cid, c in categorias_stg.items() if cid not in categorias_gen]
    for i, categoria in enumerate(solo_staging):
        gen_root.insert(posicion + i, copy.deepcopy(categoria))
    reporte['categorias_de_staging'] = sorted(c.get('category-id') for c in solo_staging)
    categorias = set(categorias_gen) | set(categorias_stg)

    asignaciones = {(a.get('category-id'), a.get('product-id')) for a in gen_root.findall(q('category-assignment'))}

    def agregar(categoria, producto, primaria=False):
        if (categoria, producto) in asignaciones or categoria not in categorias:
            return False
        asignaciones.add((categoria, producto))
        gen_root.append(nueva_asignacion(gen_root, categoria, producto, primaria))
        return True

    # 3) Fallback: productos del master sin ninguna asignacion heredan las de staging
    #    (un producto admite una sola categoria primaria: se respeta la primera)
    asignados = {p for _, p in asignaciones}
    con_primaria = set()
    for asig in stg_root.findall(q('category-assignment')):
        pid, cid = asig.get('product-id'), asig.get('category-id')
        if pid in productos_master and pid not in asignados:
            primaria = asig.find(q('primary-flag')) is not None and pid not in con_primaria
            if agregar(cid, pid, primaria):
                reporte['fallback_staging'].setdefault(pid, []).append(cid)
                if primaria:
                    con_primaria.add(pid)

    # 4) Asignaciones de staging a categorias que solo existen en staging
    solo_staging_ids = set(reporte['categorias_de_staging'])
    for asig in stg_root.findall(q('category-assignment')):
        pid, cid = asig.get('product-id'), asig.get('category-id')
        if cid in solo_staging_ids and pid in productos_master and agregar(cid, pid):
            reporte['asignaciones_de_staging'].append(f'{cid}:{pid}')

    # 5) Categorias de marca por <brand>
    padre_de = {}
    for cid in categorias:
        elemento = categorias_gen.get(cid, categorias_stg.get(cid))
        padre = elemento.find(q('parent'))
        padre_de[cid] = (padre.text or '').strip() if padre is not None else 'root'
    asignado_a = {}
    for cid, pid in asignaciones:
        asignado_a.setdefault(pid, set()).add(cid)

    marcas = marcas_de_productos(master_root)
    for pid in sorted(asignado_a):
        marca = marcas.get(pid)
        if not marca or marca not in categorias or marca not in categorias_stg:
            continue
        padre = padre_de.get(marca, 'root')
        if padre != 'root' and padre not in asignado_a[pid]:
            continue
        agregar(marca, pid)
    for cid, pid in asignaciones:
        if cid in marcas.values() and cid in categorias_stg and marcas.get(pid) == cid:
            reporte['marcas'].setdefault(cid, []).append(pid)
    reporte['marcas'] = {k: sorted(v) for k, v in sorted(reporte['marcas'].items())}

    # El XSD pide las asignaciones despues de categorias/productos: se reordenan al final
    for asig in gen_root.findall(q('category-assignment')):
        gen_root.remove(asig)
        gen_root.append(asig)
    return reporte


# %% Archivos

def escribir(root, ruta):
    ET.register_namespace('', NS)
    arbol = ET.ElementTree(root)
    ET.indent(arbol, space='    ')
    arbol.write(ruta, encoding='utf-8', xml_declaration=True)


def merge_files(master_gen, sales_gen, master_stg, sales_stg, master_out, sales_out):
    ET.register_namespace('', NS)
    master = ET.parse(master_gen).getroot()
    sales = ET.parse(sales_gen).getroot()
    reporte = {
        'master': merge_master(master, ET.parse(master_stg).getroot()),
        'sales': merge_sales(sales, ET.parse(sales_stg).getroot(), master),
    }
    escribir(master, master_out)
    escribir(sales, sales_out)
    return reporte


def resumen(reporte):
    m, s = reporte['master'], reporte['sales']
    lineas = [
        f"Master: imagenes de staging en {len(m['imagenes_de_staging'])} productos, "
        f"SEO en {len(m['seo_de_staging'])}, classification-category en {len(m['classification_de_staging'])}",
        f"Master: solo en staging (no se tocan): {m['solo_staging']}",
        f"Master: nuevos respecto de staging: {m['solo_generado']}",
        f"Master: online-flag distinto al de staging (gana el Sheet): {m['online_flag_distinto']}",
        f"Master: atributos completados desde staging: "
        f"{ {k: len(v) for k, v in m['atributos_de_staging'].items()} }",
        f"Master: atributos que el Sheet cambia respecto de staging: "
        f"{ {k: len(v) for k, v in m['diferencias_atributos'].items()} }",
        f"Sales: categorias con textos de staging: {len(s['categorias_con_textos_de_staging'])}; "
        f"categorias agregadas de staging: {s['categorias_de_staging']}",
        f"Sales: productos con categorias heredadas de staging: {s['fallback_staging']}",
        f"Sales: asignaciones a categorias de staging: {len(s['asignaciones_de_staging'])}",
        f"Sales: marcas: { {k: len(v) for k, v in s['marcas'].items()} }",
    ]
    if s['refinements_distintos']:
        lineas.append('AVISO: los refinements de root difieren de staging (se mantienen los generados)')
    return '\n'.join(lineas)


if __name__ == '__main__':
    if len(sys.argv) not in (7, 8):
        print(__doc__)
        sys.exit(2)
    rep = merge_files(*sys.argv[1:7])
    print(resumen(rep))
    if len(sys.argv) == 8:
        with open(sys.argv[7], 'w', encoding='utf-8') as f:
            json.dump(rep, f, indent=2, ensure_ascii=False)
