"""Tests de NI/ni_staging_merge.py con catalogos minimos (sin Sheet ni red).

Correr desde la raiz del repo:  .venv/Scripts/python -m unittest discover -s NI/tests -v
"""
import os
import sys
import unittest
import xml.etree.ElementTree as ET

sys.path.insert(0, os.path.join(os.path.dirname(__file__), '..'))
import ni_staging_merge as m  # noqa: E402

NS = 'http://www.demandware.com/xml/impex/catalog/2006-10-31'
XL = '{http://www.w3.org/XML/1998/namespace}lang'


def cat(body, catalog_id):
    return ET.fromstring(f'<catalog xmlns="{NS}" catalog-id="{catalog_id}"><header/>{body}</catalog>')


def q(tag):
    return f'{{{NS}}}{tag}'


def children(el):
    return [c.tag.split('}')[1] for c in el]


GEN_MASTER = '''
<product product-id="P1">
  <display-name xml:lang="x-default">Phone One SHEET</display-name>
  <online-flag>true</online-flag>
  <images><image-group view-type="large"><image path="gen.jpg"/></image-group></images>
  <brand>Samsung</brand>
  <custom-attributes><custom-attribute attribute-id="cen_color">Negro</custom-attribute></custom-attributes>
  <variations><variants><variant product-id="V1"/></variants></variations>
  <store-attributes/>
</product>
<product product-id="V1">
  <display-name xml:lang="x-default">Phone One 128</display-name>
  <online-flag>true</online-flag>
  <brand>Samsung</brand>
  <custom-attributes><custom-attribute attribute-id="cen_color">Negro</custom-attribute></custom-attributes>
  <options/>
  <store-attributes/>
</product>
<product product-id="A1">
  <online-flag>true</online-flag>
  <brand>Samsung</brand>
  <custom-attributes/>
  <store-attributes/>
</product>
<product product-id="X1">
  <online-flag>true</online-flag>
  <brand>Xiaomi</brand>
  <custom-attributes/>
  <store-attributes/>
</product>
<product product-id="NEW1">
  <online-flag>true</online-flag>
  <images><image-group view-type="large"><image path="new.jpg"/></image-group></images>
  <brand>Apple</brand>
  <custom-attributes/>
  <store-attributes/>
</product>
'''

STG_MASTER = '''
<product product-id="P1">
  <display-name xml:lang="x-default">Phone One STAGING</display-name>
  <online-flag>false</online-flag>
  <images><image-group view-type="large"><image path="stg.jpg"><alt xml:lang="x-default">Alt P1</alt></image></image-group></images>
  <brand>Samsung</brand>
  <page-attributes><page-title xml:lang="x-default">SEO P1</page-title></page-attributes>
  <custom-attributes><custom-attribute attribute-id="cen_color">Azul</custom-attribute></custom-attributes>
  <store-attributes/>
</product>
<product product-id="V1">
  <online-flag>true</online-flag>
  <brand>Samsung</brand>
  <page-attributes><page-title xml:lang="x-default">SEO V1</page-title></page-attributes>
  <custom-attributes/>
  <options/>
  <classification-category catalog-id="NI_catalog_storefront">samsung</classification-category>
  <pinterest-enabled-flag>false</pinterest-enabled-flag>
  <store-attributes/>
</product>
<product product-id="A1">
  <online-flag>true</online-flag>
  <page-attributes/>
  <custom-attributes/>
</product>
<product product-id="ONLYSTG">
  <online-flag>true</online-flag>
</product>
'''

GEN_SALES = '''
<category category-id="root"><display-name xml:lang="x-default">Sales</display-name></category>
<category category-id="telefonos">
  <display-name xml:lang="x-default">telefonos</display-name>
  <description xml:lang="x-default">Desc SHEET</description>
  <online-flag>true</online-flag>
  <parent>root</parent>
  <template/>
  <page-attributes/>
  <custom-attributes>
    <custom-attribute attribute-id="enableCompare">false</custom-attribute>
    <custom-attribute attribute-id="showInMenu">true</custom-attribute>
  </custom-attributes>
</category>
<category category-id="accesorios-moviles">
  <display-name xml:lang="x-default">accesorios-moviles</display-name>
  <online-flag>true</online-flag>
  <parent>root</parent>
  <page-attributes/>
  <custom-attributes/>
</category>
<category-assignment category-id="telefonos" product-id="P1"><primary-flag>true</primary-flag></category-assignment>
<category-assignment category-id="telefonos" product-id="V1"><primary-flag>true</primary-flag></category-assignment>
<category-assignment category-id="accesorios-moviles" product-id="A1"><primary-flag>true</primary-flag></category-assignment>
<category-assignment category-id="accesorios-moviles" product-id="X1"><primary-flag>true</primary-flag></category-assignment>
'''

STG_SALES = '''
<category category-id="root"><display-name xml:lang="x-default">Sales Catalog</display-name></category>
<category category-id="telefonos">
  <display-name xml:lang="x-default">Telefonos</display-name>
  <display-name xml:lang="es-NI">Telefonos NI</display-name>
  <description xml:lang="x-default">Desc STAGING</description>
  <online-flag>true</online-flag>
  <parent>root</parent>
  <template/>
  <page-attributes><page-title xml:lang="x-default">SEO telefonos</page-title></page-attributes>
  <custom-attributes>
    <custom-attribute attribute-id="showInMenu">false</custom-attribute>
    <custom-attribute attribute-id="cenCategoryTitle">Titulo</custom-attribute>
  </custom-attributes>
</category>
<category category-id="accesorios-moviles"><display-name xml:lang="x-default">Accesorios moviles</display-name><parent>root</parent></category>
<category category-id="samsung">
  <display-name xml:lang="x-default">samsung</display-name>
  <online-flag>true</online-flag>
  <parent>telefonos</parent>
</category>
<category category-id="xiaomi">
  <display-name xml:lang="x-default">Xiaomi</display-name>
  <online-flag>true</online-flag>
  <parent>root</parent>
</category>
<category category-id="apple">
  <display-name xml:lang="x-default">Apple</display-name>
  <parent>root</parent>
</category>
<category category-id="renovacion">
  <display-name xml:lang="x-default">Renovacion</display-name>
  <parent>root</parent>
  <custom-attributes><custom-attribute attribute-id="showInMenu">false</custom-attribute></custom-attributes>
</category>
<category-assignment category-id="samsung" product-id="P1"/>
<category-assignment category-id="renovacion" product-id="V1"/>
<category-assignment category-id="renovacion" product-id="ONLYSTG"/>
<category-assignment category-id="accesorios-moviles" product-id="NEW1"/>
<category-assignment category-id="telefonos" product-id="FALLBACK"><primary-flag>true</primary-flag></category-assignment>
<category-assignment category-id="accesorios-moviles" product-id="FALLBACK"><primary-flag>true</primary-flag></category-assignment>
<category-assignment category-id="borrada" product-id="FALLBACK"/>
'''


def product(root, pid):
    return root.find(f"{q('product')}[@product-id='{pid}']")


def category(root, cid):
    return root.find(f"{q('category')}[@category-id='{cid}']")


def assignments(root):
    return {(a.get('category-id'), a.get('product-id')): a.find(q('primary-flag')) is not None
            for a in root.findall(q('category-assignment'))}


class MergeMasterTest(unittest.TestCase):
    def setUp(self):
        self.gen = cat(GEN_MASTER, 'NI_master_catalog')
        self.stg = cat(STG_MASTER, 'NI_master_catalog')
        self.report = m.merge_master(self.gen, self.stg)

    def test_sheet_wins_on_generated_fields(self):
        p1 = product(self.gen, 'P1')
        self.assertEqual(p1.find(q('display-name')).text, 'Phone One SHEET')
        self.assertEqual(p1.find(q('online-flag')).text, 'true')
        self.assertEqual(p1.find(f"{q('custom-attributes')}/{q('custom-attribute')}").text, 'Negro')

    def test_staging_images_replace_generated_with_alt(self):
        imgs = product(self.gen, 'P1').findall(q('images'))
        self.assertEqual(len(imgs), 1)
        image = imgs[0].find(f"{q('image-group')}/{q('image')}")
        self.assertEqual(image.get('path'), 'stg.jpg')
        self.assertEqual(image.find(q('alt')).text, 'Alt P1')

    def test_new_product_keeps_generated_images(self):
        image = product(self.gen, 'NEW1').find(f"{q('images')}/{q('image-group')}/{q('image')}")
        self.assertEqual(image.get('path'), 'new.jpg')

    def test_page_attributes_copied_in_schema_order(self):
        p1 = product(self.gen, 'P1')
        self.assertEqual(p1.find(f"{q('page-attributes')}/{q('page-title')}").text, 'SEO P1')
        self.assertEqual(children(p1), ['display-name', 'online-flag', 'images', 'brand', 'page-attributes',
                                        'custom-attributes', 'variations', 'store-attributes'])

    def test_empty_staging_page_attributes_not_copied(self):
        self.assertIsNone(product(self.gen, 'A1').find(q('page-attributes')))

    def test_classification_category_copied_before_store_attributes(self):
        v1 = product(self.gen, 'V1')
        cc = v1.find(q('classification-category'))
        self.assertEqual((cc.get('catalog-id'), cc.text), ('NI_catalog_storefront', 'samsung'))
        self.assertEqual(children(v1), ['display-name', 'online-flag', 'brand', 'page-attributes',
                                        'custom-attributes', 'options', 'classification-category',
                                        'store-attributes'])

    def test_staging_only_products_not_added(self):
        self.assertIsNone(product(self.gen, 'ONLYSTG'))
        self.assertEqual(self.report['solo_staging'], ['ONLYSTG'])
        self.assertEqual(self.report['solo_generado'], ['NEW1', 'X1'])

    def test_report_lists_sheet_vs_staging_differences(self):
        self.assertEqual(self.report['diferencias_atributos'].get('cen_color'), ['P1', 'V1'])
        self.assertIn('P1', self.report['online_flag_distinto'])


GEN_MASTER_ATTRS = '''
<product product-id="C1">
  <online-flag>true</online-flag>
  <brand>Samsung</brand>
  <custom-attributes>
    <custom-attribute attribute-id="cen_color">Negro</custom-attribute>
    <custom-attribute attribute-id="cen_vacio"/>
  </custom-attributes>
  <store-attributes/>
</product>
<product product-id="C2">
  <online-flag>true</online-flag>
  <brand>Samsung</brand>
  <options/>
  <store-attributes/>
</product>
<product product-id="NEW2">
  <online-flag>true</online-flag>
  <custom-attributes/>
</product>
'''

STG_MASTER_ATTRS = '''
<product product-id="C1">
  <online-flag>true</online-flag>
  <custom-attributes>
    <custom-attribute attribute-id="cen_color">Azul</custom-attribute>
    <custom-attribute attribute-id="cen_vacio">Valor staging</custom-attribute>
    <custom-attribute attribute-id="pre_price">100.00</custom-attribute>
    <custom-attribute attribute-id="cen_sin_valor"/>
    <custom-attribute attribute-id="planesOptions"><value>plan-a</value><value>plan-b</value></custom-attribute>
  </custom-attributes>
</product>
<product product-id="C2">
  <online-flag>true</online-flag>
  <custom-attributes>
    <custom-attribute attribute-id="pre_price">200.00</custom-attribute>
    <custom-attribute attribute-id="cen_lista_vacia"><value/><value> </value></custom-attribute>
  </custom-attributes>
</product>
<product product-id="ONLYSTG2">
  <custom-attributes><custom-attribute attribute-id="pre_price">300.00</custom-attribute></custom-attributes>
</product>
'''


def attrs_of(product_el):
    contenedor = product_el.find(q('custom-attributes'))
    if contenedor is None:
        return None
    return {c.get('attribute-id'): c for c in contenedor.findall(q('custom-attribute'))}


class MergeMasterStagingAttributesTest(unittest.TestCase):
    """S4 (L4): custom attributes que solo trae staging se copian; si el Sheet los genera, gana el Sheet."""

    def setUp(self):
        self.gen = cat(GEN_MASTER_ATTRS, 'NI_master_catalog')
        self.stg = cat(STG_MASTER_ATTRS, 'NI_master_catalog')
        self.report = m.merge_master(self.gen, self.stg)

    def test_absent_attribute_copied_from_staging(self):
        attrs = attrs_of(product(self.gen, 'C1'))
        self.assertEqual(attrs['pre_price'].text, '100.00')

    def test_list_attribute_copied_with_value_children(self):
        attr = attrs_of(product(self.gen, 'C1'))['planesOptions']
        self.assertEqual([v.text for v in attr.findall(q('value'))], ['plan-a', 'plan-b'])

    def test_generated_attribute_wins_even_if_empty(self):
        attrs = attrs_of(product(self.gen, 'C1'))
        self.assertEqual(attrs['cen_color'].text, 'Negro')
        self.assertIsNone(attrs['cen_vacio'].text)
        self.assertEqual(len(product(self.gen, 'C1').findall(f"{q('custom-attributes')}/{q('custom-attribute')}")), 4)

    def test_empty_staging_values_not_copied(self):
        self.assertNotIn('cen_sin_valor', attrs_of(product(self.gen, 'C1')))
        self.assertNotIn('cen_lista_vacia', attrs_of(product(self.gen, 'C2')))

    def test_missing_container_created_in_schema_order(self):
        c2 = product(self.gen, 'C2')
        self.assertEqual(attrs_of(c2)['pre_price'].text, '200.00')
        self.assertEqual(children(c2), ['online-flag', 'brand', 'custom-attributes', 'options', 'store-attributes'])

    def test_products_only_in_one_side_untouched(self):
        self.assertIsNone(product(self.gen, 'ONLYSTG2'))
        self.assertEqual(attrs_of(product(self.gen, 'NEW2')), {})

    def test_report_lists_attributes_taken_from_staging(self):
        self.assertEqual(self.report['atributos_de_staging'],
                         {'planesOptions': ['C1'], 'pre_price': ['C1', 'C2']})

    def test_differences_only_for_attributes_in_generated(self):
        self.assertEqual(self.report['diferencias_atributos'], {'cen_color': ['C1'], 'cen_vacio': ['C1']})

    def test_resumen_includes_staging_attribute_counts(self):
        sales = {'categorias_con_textos_de_staging': [], 'categorias_de_staging': [], 'asignaciones_de_staging': [],
                 'fallback_staging': {}, 'marcas': {}, 'refinements_distintos': []}
        texto = m.resumen({'master': self.report, 'sales': sales})
        self.assertIn("atributos completados desde staging: {'planesOptions': 1, 'pre_price': 2}", texto)


class MergeSalesTest(unittest.TestCase):
    def setUp(self):
        self.master = cat(GEN_MASTER, 'NI_master_catalog')
        self.gen = cat(GEN_SALES, 'NI_catalog_storefront')
        self.stg = cat(STG_SALES, 'NI_catalog_storefront')
        self.report = m.merge_sales(self.gen, self.stg, self.master)

    def test_common_category_takes_staging_texts_and_custom_attributes(self):
        tel = category(self.gen, 'telefonos')
        names = {d.get(XL): d.text for d in tel.findall(q('display-name'))}
        self.assertEqual(names, {'x-default': 'Telefonos', 'es-NI': 'Telefonos NI'})
        self.assertEqual(tel.find(q('description')).text, 'Desc SHEET')
        self.assertEqual(tel.find(f"{q('page-attributes')}/{q('page-title')}").text, 'SEO telefonos')
        attrs = {c.get('attribute-id'): c.text for c in tel.find(q('custom-attributes'))}
        self.assertEqual(attrs, {'enableCompare': 'false', 'showInMenu': 'false', 'cenCategoryTitle': 'Titulo'})
        self.assertEqual(children(tel)[:2], ['display-name', 'display-name'])

    def test_staging_only_categories_added_before_assignments(self):
        tags = children(self.gen)
        ids = [c.get('category-id') for c in self.gen.findall(q('category'))]
        for cid in ('samsung', 'xiaomi', 'apple', 'renovacion'):
            self.assertIn(cid, ids)
        self.assertLess(max(i for i, t in enumerate(tags) if t == 'category'),
                        min(i for i, t in enumerate(tags) if t == 'category-assignment'))
        self.assertEqual(self.report['categorias_de_staging'], ['apple', 'renovacion', 'samsung', 'xiaomi'])

    def test_brand_assignment_by_brand_respects_parent_branch(self):
        a = assignments(self.gen)
        # samsung cuelga de telefonos: solo productos ya asignados a telefonos
        self.assertIn(('samsung', 'P1'), a)
        self.assertIn(('samsung', 'V1'), a)
        self.assertNotIn(('samsung', 'A1'), a)
        # xiaomi cuelga de root: cualquier producto asignado de esa marca entra
        self.assertIn(('xiaomi', 'X1'), a)
        # NEW1 no tenia categoria en el generado: hereda la de staging y por eso entra a apple
        self.assertFalse(a[('samsung', 'V1')])
        self.assertEqual(self.report['marcas'], {'apple': ['NEW1'], 'samsung': ['P1', 'V1'], 'xiaomi': ['X1']})

    def test_staging_only_category_assignments_kept_for_known_products(self):
        a = assignments(self.gen)
        self.assertIn(('renovacion', 'V1'), a)
        self.assertNotIn(('renovacion', 'ONLYSTG'), a)

    def test_fallback_to_staging_assignments_for_products_without_category(self):
        master = cat(GEN_MASTER + '<product product-id="FALLBACK"><brand>DELL</brand></product>',
                     'NI_master_catalog')
        gen = cat(GEN_SALES, 'NI_catalog_storefront')
        report = m.merge_sales(gen, cat(STG_SALES, 'NI_catalog_storefront'), master)
        a = assignments(gen)
        self.assertTrue(a[('telefonos', 'FALLBACK')])
        self.assertFalse(a[('accesorios-moviles', 'FALLBACK')])
        self.assertNotIn(('borrada', 'FALLBACK'), a)
        self.assertEqual(report['fallback_staging']['FALLBACK'], ['telefonos', 'accesorios-moviles'])

    def test_products_without_assignment_and_not_in_master_are_ignored(self):
        self.assertNotIn('FALLBACK', self.report['fallback_staging'])
        self.assertEqual(self.report['fallback_staging'], {'NEW1': ['accesorios-moviles']})

    def test_no_duplicate_assignments(self):
        pairs = [(a.get('category-id'), a.get('product-id')) for a in self.gen.findall(q('category-assignment'))]
        self.assertEqual(len(pairs), len(set(pairs)))

    def test_generated_primary_flags_untouched(self):
        a = assignments(self.gen)
        self.assertTrue(a[('telefonos', 'P1')])
        self.assertTrue(a[('accesorios-moviles', 'A1')])


class MergeFilesTest(unittest.TestCase):
    def test_merge_files_writes_outputs_with_default_namespace(self):
        import tempfile
        with tempfile.TemporaryDirectory() as d:
            paths = {}
            for name, body, cid in (('gm', GEN_MASTER, 'NI_master_catalog'), ('sm', STG_MASTER, 'NI_master_catalog'),
                                    ('gs', GEN_SALES, 'NI_catalog_storefront'), ('ss', STG_SALES, 'NI_catalog_storefront')):
                paths[name] = os.path.join(d, name + '.xml')
                ET.ElementTree(cat(body, cid)).write(paths[name], encoding='utf-8', xml_declaration=True)
            out_m, out_s = os.path.join(d, 'om.xml'), os.path.join(d, 'os.xml')
            report = m.merge_files(paths['gm'], paths['gs'], paths['sm'], paths['ss'], out_m, out_s)
            with open(out_m, encoding='utf-8') as f:
                text = f.read()
            self.assertIn(f'<catalog xmlns="{NS}"', text)
            self.assertNotIn('ns0:', text)
            self.assertIn('master', report)
            self.assertIn('sales', report)
            self.assertIsNotNone(product(ET.parse(out_m).getroot(), 'P1').find(q('page-attributes')))


class UltimoBackupTest(unittest.TestCase):
    def test_picks_newest_matching_xml_by_mtime(self):
        import tempfile
        import ni_generar as g
        with tempfile.TemporaryDirectory() as d:
            def touch(name, mtime):
                ruta = os.path.join(d, name)
                with open(ruta, 'w', encoding='utf-8') as f:
                    f.write('<catalog/>')
                os.utime(ruta, (mtime, mtime))
                return ruta
            touch('backup_viejo_master_NI.xml', 1000)
            nuevo = touch('backup_nuevo_master_NI.xml', 3000)
            touch('master_notas.txt', 9000)
            storefront = touch('backup_x_storefront_NI.xml', 2000)
            self.assertEqual(g.ultimo_backup(d, 'master'), nuevo)
            self.assertEqual(g.ultimo_backup(d, 'storefront'), storefront)
            with self.assertRaises(FileNotFoundError):
                g.ultimo_backup(d, 'pricebook')


if __name__ == '__main__':
    unittest.main()
