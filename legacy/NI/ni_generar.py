"""Genera los XML de NI desde el Sheet y les fusiona las configuraciones de staging, en un paso.

Uso (desde la raiz del repo):
    .venv/Scripts/python NI/ni_generar.py [--salida DIR] [--backup-master PATH] [--backup-sales PATH]

1. Corre el generador del master y el de sales (cabecera + script, como en NI/CONTEXT.md)
   con el mismo interprete, dentro de la carpeta de salida (default salida_ni/<YYYY-MM-DD>).
   Quedan los crudos `NI-cargaX-master.xml` / `NI-cargaX-sales.xml` (sin merge, como evidencia).
2. Fusiona staging (por default el backup mas nuevo de backup-ni/) con ni_staging_merge y escribe
   `NI-<fecha>-master.xml` y `NI-<fecha>-sales.xml` (estos son los que se importan),
   `reporte-staging.json`, `generador.log` y `LEEME.txt`.
"""
import argparse
import datetime
import glob
import json
import os
import subprocess
import sys

AQUI = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(AQUI)
sys.path.insert(0, AQUI)
import ni_staging_merge  # noqa: E402

CABECERA = os.path.join(AQUI, 'ni_core_cabecera_master_sales.py')
GENERADORES = [('master', os.path.join(AQUI, 'ni_core_master_sales.py')),
               ('sales', os.path.join(AQUI, 'ni_core_category_sales.py'))]
LINEAS_ERROR = 40


def ultimo_backup(carpeta, patron):
    """El `*<patron>*.xml` de `carpeta` con mtime mas reciente; FileNotFoundError si no hay."""
    candidatos = glob.glob(os.path.join(carpeta, f'*{patron}*.xml'))
    if not candidatos:
        raise FileNotFoundError(f'No hay archivos *{patron}*.xml en {carpeta}')
    return max(candidatos, key=os.path.getmtime)


def correr_generador(nombre, script, salida, log):
    with open(CABECERA, encoding='utf-8') as f:
        codigo = f.read()
    with open(script, encoding='utf-8') as f:
        codigo += '\n' + f.read()
    entorno = dict(os.environ, PYTHONIOENCODING='utf-8')
    print(f'== Generando {nombre} ...', flush=True)
    proceso = subprocess.run([sys.executable, '-'], input=codigo, cwd=salida, env=entorno,
                             capture_output=True, text=True, encoding='utf-8', errors='replace')
    log.write(f'== {nombre} (exit {proceso.returncode})\n{proceso.stdout}\n{proceso.stderr}\n')
    for linea in proceso.stdout.splitlines():
        if linea.startswith(('Generado', 'AVISO')):
            print('  ' + linea)
    if proceso.returncode != 0:
        cola = '\n'.join(proceso.stderr.splitlines()[-LINEAS_ERROR:])
        print(f'ERROR: el generador de {nombre} fallo (exit {proceso.returncode}):\n{cola}', file=sys.stderr)
        return False
    return True


def leeme(fecha, master, sales, backup_master, backup_sales, texto_resumen):
    return f"""Carga NI {fecha}

Archivos para importar en Business Manager (Merchant Tools > Products and Catalogs > Import & Export):
1. {os.path.basename(master)}  -> catalogo NI_master_catalog
2. {os.path.basename(sales)}  -> catalogo NI_catalog_storefront
3. Reindexar la busqueda del sitio NI.

Los NI-cargaX-*.xml son la salida cruda del Sheet, sin merge de staging (solo evidencia: no importarlos).
Staging usado: {os.path.basename(backup_master)} / {os.path.basename(backup_sales)}
Detalle completo en reporte-staging.json; salida de los generadores en generador.log.

Resumen del merge:
{texto_resumen}
"""


def main(argv=None):
    fecha = datetime.date.today().isoformat()
    parser = argparse.ArgumentParser(description='Genera master + sales de NI y fusiona staging.')
    parser.add_argument('--salida', default=os.path.join(REPO, 'salida_ni', fecha))
    parser.add_argument('--backup-master')
    parser.add_argument('--backup-sales')
    args = parser.parse_args(argv)
    if hasattr(sys.stdout, 'reconfigure'):
        sys.stdout.reconfigure(errors='replace')

    try:
        backup_master = args.backup_master or ultimo_backup(os.path.join(REPO, 'backup-ni'), 'master')
        backup_sales = args.backup_sales or ultimo_backup(os.path.join(REPO, 'backup-ni'), 'storefront')
    except FileNotFoundError as error:
        print(f'ERROR: {error}', file=sys.stderr)
        return 1
    salida = os.path.abspath(args.salida)
    os.makedirs(salida, exist_ok=True)
    print(f'Salida: {salida}\nStaging: {backup_master} / {backup_sales}')

    with open(os.path.join(salida, 'generador.log'), 'w', encoding='utf-8') as log:
        for nombre, script in GENERADORES:
            if not correr_generador(nombre, script, salida, log):
                return 1

    prefijo = os.environ.get('NI_PREFIJO_SALIDA', 'NI-cargaX')
    crudo_master = os.path.join(salida, f'{prefijo}-master.xml')
    crudo_sales = os.path.join(salida, f'{prefijo}-sales.xml')
    master = os.path.join(salida, f'NI-{fecha}-master.xml')
    sales = os.path.join(salida, f'NI-{fecha}-sales.xml')
    reporte = ni_staging_merge.merge_files(crudo_master, crudo_sales, backup_master, backup_sales, master, sales)
    with open(os.path.join(salida, 'reporte-staging.json'), 'w', encoding='utf-8') as f:
        json.dump(reporte, f, indent=2, ensure_ascii=False)
    texto_resumen = ni_staging_merge.resumen(reporte)
    with open(os.path.join(salida, 'LEEME.txt'), 'w', encoding='utf-8') as f:
        f.write(leeme(fecha, master, sales, backup_master, backup_sales, texto_resumen))

    print('== Merge con staging')
    print(texto_resumen)
    print(f'Listo: {master}\n       {sales}\n(ver LEEME.txt para el orden de importacion)')
    return 0


if __name__ == '__main__':
    sys.exit(main())
