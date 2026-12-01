"""Genera los XML de eliminacion del catalogo storefront HN comparando un export de SFCC
contra el sales vigente.

Uso:
    python HN/hn_eliminar_sales.py <export_storefront.xml> <sales_vigente.xml> <salida_prefijo>

Salida:
    <prefijo>-sales-ELIMINAR.xml  categorias y asignaciones del export que no estan en el sales vigente
Se importa en Catalogs > Import con modo DELETE.
"""
import sys
import xml.etree.ElementTree as ET

NS_URI = 'http://www.demandware.com/xml/impex/catalog/2006-10-31'
NS = '{' + NS_URI + '}'


def leer(path):
    root = ET.parse(path).getroot()
    asign = {(e.get('category-id'), e.get('product-id')) for e in root.findall(NS + 'category-assignment')}
    cats = {e.get('category-id'): e.findtext(NS + 'parent') for e in root.findall(NS + 'category')}
    return root.get('catalog-id'), asign, cats


def profundidad(cat, padres):
    d, vistos = 0, set()
    while cat in padres and padres[cat] and cat not in vistos:
        vistos.add(cat)
        cat = padres[cat]
        d += 1
    return d


def escribir(path, catalog_id, items):
    ET.register_namespace('', NS_URI)
    root = ET.Element(NS + 'catalog', {'catalog-id': catalog_id})
    for tag, attrs in items:
        ET.SubElement(root, NS + tag, attrs)
    ET.indent(root, space='    ')
    ET.ElementTree(root).write(path, encoding='utf-8', xml_declaration=True)


def main(export_path, sales_path, prefijo):
    catalog_id, ex_asig, ex_cats = leer(export_path)
    _, nv_asig, nv_cats = leer(sales_path)

    viejas = set(ex_cats) - set(nv_cats)
    colgadas = [c for c, p in nv_cats.items() if p in viejas]
    if colgadas:
        sys.exit(f'ERROR: categorias vigentes cuelgan de categorias a borrar: {colgadas}')

    asig = sorted(ex_asig - nv_asig)
    # hijas antes que padres
    cats = sorted(viejas, key=lambda c: (-profundidad(c, ex_cats), c))

    # el XSD exige <category> antes que <category-assignment>
    escribir(f'{prefijo}-sales-ELIMINAR.xml', catalog_id,
             [('category', {'category-id': c}) for c in cats]
             + [('category-assignment', {'category-id': c, 'product-id': p}) for c, p in asig])
    print(f'{len(asig)} asignaciones y {len(cats)} categorias a eliminar')


if __name__ == '__main__':
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
