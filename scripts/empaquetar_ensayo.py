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
    files['README.md'] = f"""# DEM · Ensayo privado para Android ARM64

Revisión: {revision}. No es un APK ni una publicación.

1. Extrae el ZIP en una carpeta de tu directorio personal de Termux, no en Descargas.
2. Desde esa carpeta, ejecuta `bash ensayo.sh`.
3. Si el navegador no se abre, usa el enlace local que imprime DEM.

`bash ensayo.sh --comprobar` comprueba la integridad sin iniciar DEM.
`bash ensayo.sh --sin-abrir` inicia DEM sin abrir el navegador.
La copia usa un espacio de ensayo separado y no reemplaza tu DEM instalado.
Consulta docs/HCE.md para habilitar HCE e inferencia local opcional.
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
