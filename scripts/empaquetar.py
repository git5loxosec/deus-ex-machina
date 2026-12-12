#!/usr/bin/env python3
"""Construye los tres ZIP desde una lista explícita, sin recorrer el directorio personal."""
import argparse
import hashlib
from pathlib import Path
import re
import stat
import sys
import tomllib
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'qa'))
from cuaderno import build
from casos import V, LEMA

VERSION = tomllib.loads((ROOT/'Cargo.toml').read_text())['package']['version']
PREFIX = f'DEM-v{VERSION}-'
DIST = ROOT/'dist'
MANIFEST = 'packaging/archivos.txt'


def require(condition, msg):
    if not condition:
        raise ValueError(msg)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def content(name):
    p = ROOT/name
    require(str(p.relative_to(ROOT)) == name and p.resolve() == p, f'Ruta no válida en el paquete {name}')
    require(p.is_file(), f'Falta {name}')
    return p.read_bytes()


def sources():
    names = content(MANIFEST).decode().splitlines()
    require(names == sorted(set(names)) and MANIFEST in names, 'Revisa la lista de distribución')
    for name in names:
        p = Path(name)
        require(not set(p.parts) & {'.git', 'dist', 'target', 'bin', 'dem-workspace', '.presence'}, name)
        require(p.name != 'config.toml' and not p.name.startswith('.env'), name)
        require(p.suffix not in {'.db','.key','.pem','.sqlite','.log','.zip','.bak'}, name)
    files = {name:content(name) for name in names}
    sample = tomllib.loads(files['config.toml.example'].decode())
    require(all(not row.get('api_key') for row in sample['providers'].values()), 'Vacía las claves del ejemplo')
    require(VERSION == V and ('DEM v'+V).encode() in files['README.md'], 'Actualiza versión y documentación')
    require(LEMA.encode() in files['studio/index.html'], 'Revisa la identidad en Studio')
    embedded = files['src/source.rs'].decode().split('= embedded!(',1)[1].split(');',1)[0]
    for path in re.findall(r'"([^"]+)"',embedded):
        require(path in files, f'Falta el archivo integrado {path}')
    return files


def termux(src):
    # El binario debe proceder de la compilación Android correspondiente al mismo código.
    out = {n:v for n,v in src.items() if n.startswith(('src/','studio/','tests/','scripts/bench'))
           or n in ('Cargo.toml','Cargo.lock','config.toml.example','install.sh',
                    'THIRD_PARTY_NOTICES.txt','scripts/build-android.sh')}
    out['README.md'] = src['docs/GUIA.md'].replace(b'../VERIFICACION.md', b'VERIFICACION.md')
    out['VERIFICACION.md'] = src['VERIFICACION.md'].replace(b'docs/GUIA.md',b'README.md')
    for n in ('abrir.sh','LEEME.txt'):
        out[n] = src['packaging/'+n]
    folder = 'bin/android-arm64/'
    app = content(folder+'dem')
    require(app.startswith(b'\x7fELF\x02\x01') and int.from_bytes(app[18:20],'little')==183
            and b'/system/bin/linker64' in app, 'Se necesita un binario Android ARM64')
    embedded = src['src/source.rs'].decode().split('= embedded!(',1)[1].split(');',1)[0]
    for name in re.findall(r'"([^"]+)"',embedded):
        require(src[name] in app, f'Recompila Android después de modificar {name}')
    require(digest(app) == content(folder+'SHA256SUMS').decode().split()[0], 'No coincide la suma del ejecutable')
    out[folder+'dem'] = app
    out[folder+'SHA256SUMS'] = (digest(app)+'  dem\n').encode()
    return out


def pack(label, data):
    name = DIST/(PREFIX+label+'.zip')
    manifest = ''.join(f'{digest(b)}  ./{p}\n' for p,b in sorted(data.items())).encode()
    data = {**data, 'SHA256SUMS.txt':manifest}
    tmp = name.with_suffix('.tmp')
    with ZipFile(tmp, 'w') as z:
        for p,b in sorted(data.items()):
            info = ZipInfo(p, (2026,12,12,0,0,0))
            info.create_system = 3
            mode = 0o755 if p.endswith(('.sh','/dem')) else 0o644
            info.external_attr = (stat.S_IFREG | mode) << 16
            z.writestr(info,b,compress_type=ZIP_DEFLATED,compresslevel=9)
    with ZipFile(tmp) as z:
        require(z.testzip() is None and sorted(z.namelist()) == sorted(data), 'Error al verificar ZIP')
        require(all(z.read(n)==v for n,v in data.items()), 'Contenido alterado')
    tmp.replace(name)
    print(digest(name.read_bytes()),name.name)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--sin-android',action='store_true',help='Solo preparar el repositorio y el kit de pruebas')
    args = parser.parse_args()
    DIST.mkdir(exist_ok=True)
    src = sources()
    pack('GitHub',src)
    pack('Pruebas',build())
    if not args.sin_android:
        pack('Termux',termux(src))
