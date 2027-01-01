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

PACKAGE = tomllib.loads((ROOT/'Cargo.toml').read_text())['package']
VERSION = PACKAGE['version']
REPO = PACKAGE['repository']
HITS = 'https://hits.dwyl.com/' + REPO.removeprefix('https://github.com/')
PREFIX = f'DEM-v{VERSION}-'
ANDROID = 'Termux-Android'
DIST = ROOT/'dist'
MANIFEST = 'packaging/archivos.txt'


def require(condition, msg):
    if not condition:
        raise ValueError(msg)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def content(name):
    p = ROOT/name
    require('..' not in Path(name).parts and str(p.relative_to(ROOT)) == name and p.resolve() == p, f'Ruta no válida en el paquete {name}')
    require(p.is_file(), f'Falta {name}')
    return p.read_bytes()


def check_readme(text):
    # La etiqueta y el activo son el contrato de la descarga. La prosa puede cambiar.
    tag = f'{REPO}/releases/tag/v{VERSION}'
    asset = f'{REPO}/releases/download/v{VERSION}/{PREFIX}{ANDROID}.zip'
    beta_asset = f'{REPO}/releases/download/v42-beta.1/DEM42-Beta-Privada-1.zip'
    urls = set(re.findall(r'https://[^\s<>"\')]+', text))
    require(asset in urls and tag in urls, 'Revisa la descarga de Termux y la etiqueta pública')
    require(all(url in {asset, beta_asset} for url in urls if url.startswith(REPO + '/releases/download/')),
            'Hay enlaces de descarga que no pertenecen al paquete publicado')
    require({HITS, HITS+'.svg'} <= urls, 'Falta el contador original de visitas')
    versions = set(re.findall(r'\bv(\d+\.\d+\.\d+)\b', text))
    require(versions == {VERSION}, 'La versión del README y Cargo.toml no coincide')


def embedded_paths(files):
    embedded = files['src/source.rs'].decode().split('= embedded!(',1)[1].split(');',1)[0]
    paths = re.findall(r'"([^"]+)"',embedded)
    require(paths and 'src/source.rs' in paths, 'Revisa las rutas integradas en DEM Core')
    return paths


def check_license(files):
    require(PACKAGE.get('license') == 'PolyForm-Noncommercial-1.0.0'
            and files.get('LICENSE', b'').startswith(b'# PolyForm Noncommercial License 1.0.0\n')
            and b'Required Notice: Copyright (c) 2026 git5' in files['LICENSE'].splitlines()
            and bool(files.get('THIRD_PARTY_NOTICES.txt')), 'Revisa la licencia y los avisos de terceros')


def sources():
    names = content(MANIFEST).decode().splitlines()
    require(names == sorted(set(names)) and MANIFEST in names, 'Revisa la lista de distribución')
    for name in names:
        p = Path(name)
        require(not set(p.parts) & {'.git', 'dist', 'target', 'target-arm', 'bin', 'dem-workspace', '.presence'}, name)
        require(p.name != 'config.toml' and not p.name.startswith('.env'), name)
        require(p.suffix not in {'.db','.key','.pem','.sqlite','.log','.zip','.bak'}, name)
    files = {name:content(name) for name in names}
    sample = tomllib.loads(files['config.toml.example'].decode())
    require(all(not row.get('api_key') for row in sample['providers'].values()), 'Vacía las claves del ejemplo')
    require(VERSION == V, 'La versión del kit de pruebas y Cargo.toml no coincide')
    check_readme(files['README.md'].decode() + '\n' + files['GUIA-v2.md'].decode())
    for doc in ('README.md', 'README.en.md'):
        require(b'DEM42-Beta-Privada-1.zip' in files[doc] and b'docs/V42.md' in files[doc], doc)
    check_license(files)
    require(LEMA.encode() in files['studio/index.html'], 'Revisa la identidad en Studio')
    for path in embedded_paths(files):
        require(path in files, f'Falta el archivo integrado {path}')
    return files


def termux_sources(src):
    # La copia de Termux debe poder recompilar todos los include_str! de DEM Core.
    out = {n:v for n,v in src.items() if n.startswith(('src/','studio/','tests/','scripts/bench'))
           or n in ('Cargo.toml','Cargo.lock','config.toml.example','install.sh',
                    'LICENSE','THIRD_PARTY_NOTICES.txt','scripts/build-android.sh','scripts/hce-local.py','scripts/s1_calibration.py','docs/DOT.md','docs/PLAN-ANDROID.md','docs/ESTUDIO.md','docs/PLUGINS.md','docs/AUDITORIA.md','docs/MCP.md','docs/HCE.md')}
    out.update((name, src[name]) for name in embedded_paths(src))
    return out


def termux(src):
    out = termux_sources(src)
    out['README.md'] = src['docs/GUIA.md'].replace(b'../VERIFICACION.md', b'VERIFICACION.md').replace(b'(DOT.md)',b'(docs/DOT.md)').replace(b'(PLAN-ANDROID.md)',b'(docs/PLAN-ANDROID.md)').replace(b'(ESTUDIO.md)',b'(docs/ESTUDIO.md)').replace(b'(PLUGINS.md)',b'(docs/PLUGINS.md)').replace(b'(AUDITORIA.md)',b'(docs/AUDITORIA.md)')
    out['VERIFICACION.md'] = src['VERIFICACION.md'].replace(b'docs/GUIA.md',b'README.md')
    for n in ('abrir.sh','comprobar.sh','LEEME.txt'):
        out[n] = src['packaging/'+n]
    folder = 'bin/android-arm64/'
    if (ROOT/folder/'dem-idioma.dmv').is_file():
        vectors = content(folder+'dem-idioma.dmv')
        require(digest(vectors) == '4e7e1b5ce6d9d3cf967f4d36715bba5f826e616b1d5da553a060d4157d8bbb44',
                'El vocabulario no coincide con el modelo verificado')
        out[folder+'dem-idioma.dmv'] = vectors
        out['docs/IDIOMA-LICENSE.txt'] = src['docs/IDIOMA-LICENSE.txt']
    app = content(folder+'dem')
    require(app.startswith(b'\x7fELF\x02\x01') and int.from_bytes(app[18:20],'little')==183
            and b'/system/bin/linker64' in app, 'Se necesita un binario Android ARM64')
    for name in embedded_paths(src):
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
            info = ZipInfo(p, (2026,12,13,0,0,0))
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
        pack(ANDROID,termux(src))
