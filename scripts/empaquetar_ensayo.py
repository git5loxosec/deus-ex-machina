#!/usr/bin/env python3
"""Prepare one isolated Android ARM64 trial ZIP from exact checked-out sources."""
import argparse
import re
import subprocess

import empaquetar as pkg


def contents(sources, revision):
    if re.fullmatch(r'[0-9a-f]{40}', revision) is None:
        raise ValueError('Usa el SHA completo de la revisión de ensayo.')
    files = pkg.termux(sources)
    if 'bin/android-arm64/dem-idioma.dmv' not in files:
        raise ValueError('Falta el vocabulario verificado para el ensayo.')
    # The private trial has one launcher and does not install globally.
    for old in ('abrir.sh', 'install.sh', 'LEEME.txt'):
        files.pop(old, None)
    files['ensayo.sh'] = sources['packaging/ensayo.sh']
    files['pruebas-termux.py'] = sources['packaging/pruebas-termux.py']
    files['README.md'] = f"""# DEM · Ensayo privado para Android ARM64

Revisión: {revision}. No es un APK ni una publicación.

1. Extrae el ZIP en una carpeta de tu directorio personal de Termux, no en Descargas.
2. Cuando decidas probar en el teléfono, ejecuta `python pruebas-termux.py`.
3. El comando comprueba integridad, memoria local y batería si la API está disponible.
   Studio y las observaciones físicas son opcionales; lo no comprobado queda pendiente.
   El informe JSON se guarda en la misma carpeta, sin enviar datos ni tocar DEM instalado.

`python pruebas-termux.py --verificar` verifica archivos e identifica la revisión sin ejecutar DEM.
`bash ensayo.sh` abre el ensayo separado de Studio sin correr el cuestionario.
`bash ensayo.sh --comprobar` comprueba la integridad sin iniciar DEM.
`bash ensayo.sh --sin-abrir` inicia DEM sin abrir el navegador.
La copia usa un espacio de ensayo separado y no reemplaza tu DEM instalado.
Las funciones de Android requieren el complemento Termux:API compatible y sus clientes.
Una prueba del binario en emulación no equivale a probar este ZIP en un teléfono.
""".encode()
    return files


def main():
    options = argparse.ArgumentParser(description=__doc__)
    options.add_argument('--revision', required=True)
    args = options.parse_args()

    def git(*cmd):
        return subprocess.check_output(['git', '-C', pkg.ROOT, *cmd], text=True).strip()

    if git('rev-parse', 'HEAD') != args.revision or git('status', '--porcelain', '--untracked-files=no'):
        options.error('El árbol debe coincidir con la revisión y no tener cambios guardados ni pendientes.')
    pkg.DIST.mkdir(exist_ok=True)
    return pkg.pack('Termux-Ensayo-' + args.revision[:7], contents(pkg.sources(), args.revision))


if __name__ == '__main__':
    main()
