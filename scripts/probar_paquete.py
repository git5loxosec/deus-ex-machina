#!/usr/bin/env python3
"""Contratos de la portada y de los paquetes. Se ejecuta sin red ni credenciales."""
from pathlib import Path, PurePosixPath
import os
import tempfile
from zipfile import ZipFile
import posixpath
import re
import subprocess
import unittest
from urllib.parse import unquote
import xml.etree.ElementTree as ET

import empaquetar as pkg
import empaquetar_ensayo as trial
import package_v42_beta2 as beta2
from unittest.mock import patch


class Publicacion(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.files = pkg.sources()
        cls.readme = cls.files['README.md'].decode() + '\n' + cls.files['GUIA-v2.md'].decode()
        cls.asset = f'{pkg.PREFIX}{pkg.ANDROID}.zip'

    def test_ensayo_no_instala_globalmente_y_valida_integridad(self):
        rev = 'a' * 40
        fixture = {'bin/android-arm64/dem': b'fixture', 'bin/android-arm64/dem-idioma.dmv': b'vectores',
                   'install.sh': b'instalador original', 'abrir.sh': b'arranque original'}
        with patch.object(pkg, 'termux', return_value=fixture):
            files = trial.contents(self.files, rev)
        self.assertIn(rev.encode(), files['README.md'])
        self.assertNotIn('install.sh', files)
        self.assertNotIn('abrir.sh', files)
        with tempfile.TemporaryDirectory() as folder:
            work = Path(folder)
            for n, data in files.items():
                dest = work / n
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(data)
            (work/'SHA256SUMS.txt').write_text(''.join(f'{pkg.digest(v)}  ./{n}\n' for n, v in files.items()))
            command = ['bash', str(work/'ensayo.sh'), '--comprobar']
            subprocess.run(command, check=True, capture_output=True, timeout=5)
            (work/'bin/android-arm64/dem').write_bytes(b'alterado')
            self.assertNotEqual(subprocess.run(command, capture_output=True, timeout=5).returncode, 0)

    def test_termux_includes_s1_calibration_dependency(self):
        files = pkg.termux_sources(self.files)
        for n in ("scripts/hce-local.py", "scripts/bench-kev.py", "scripts/s1_calibration.py",
                  "tests/hce_s1_calibration.py"):
            self.assertIn(n, files)

    def test_redaccion_independiente_de_la_version(self):
        # Formato de la portada que acompañaba a v2.0.0 en GitHub.
        text = (
            f'[![Visitas al repositorio]({pkg.HITS}.svg)]({pkg.HITS})\n'
            f'[Descargar v{pkg.VERSION} para Termux]({pkg.REPO}/releases/download/v{pkg.VERSION}/{self.asset}) '
            f'[Ver publicación]({pkg.REPO}/releases/tag/v{pkg.VERSION})'
        )
        pkg.check_readme(text)
        pkg.check_readme(self.readme)

    def test_descarga_de_beta_publica_junto_a_la_estable(self):
        beta_asset = f'{pkg.REPO}/releases/download/v42-beta.1/DEM42-Beta-Privada-1.zip'
        self.assertIn(beta_asset, self.readme)
        pkg.check_readme(self.readme)

    def test_empaqueta_beta2_con_fuentes_y_manifiestos_actualizados(self):
        with tempfile.TemporaryDirectory() as folder:
            work = Path(folder)
            base_path = work/'beta1.zip'
            source_path = work/'sources.zip'
            binary_path = work/'dem'
            output_path = work/'beta2.zip'
            old_binary = b'previous executable'
            lib = b'onnx runtime'
            model = b'local model'
            old_dem_hash = beta2.digest(old_binary)
            lib_hash = beta2.digest(lib)
            old_launcher = (
                f"'{old_dem_hash}  dem' '{lib_hash}  libonnxruntime.so'"
            ).encode()
            old_manifest = (
                f'{old_dem_hash}  dem\n{beta2.digest(old_launcher)}  abrir.sh\n'
                f'{lib_hash}  libonnxruntime.so\n{beta2.digest(model)}  models/model.bin\n'
            ).encode()
            old_manifest_hash = beta2.digest(old_manifest)
            old_open_hash = beta2.digest(old_launcher)
            old_installer = (
                f'DEM42-Beta-Privada-1.zip {old_manifest_hash} {old_open_hash} '
                'Revisa DEM42-Beta-Privada-1.zip.'
            ).encode()
            with ZipFile(base_path, 'w') as archive:
                for name, data in {
                    'dem': old_binary,
                    'abrir.sh': old_launcher,
                    'iniciar.sh': old_installer,
                    'SHA256SUMS': old_manifest,
                    'libonnxruntime.so': lib,
                    'models/model.bin': model,
                }.items():
                    archive.writestr(name, data)
            source_files = {'README.md': b'current DEM source'}
            source_manifest = ''.join(
                f'{beta2.digest(data)}  ./{name}\n'
                for name, data in sorted(source_files.items())
            ).encode()
            with ZipFile(source_path, 'w') as archive:
                for name, data in source_files.items():
                    archive.writestr(name, data)
                archive.writestr('SHA256SUMS.txt', source_manifest)
            binary = bytearray(64)
            binary[:6] = b'\x7fELF\x02\x01'
            binary[18:20] = (183).to_bytes(2, 'little')
            binary.extend(b'/system/bin/linker64\x00candidate')
            binary_path.write_bytes(binary)

            beta2.make_package(
                base_path, source_path, binary_path, output_path,
                expected_base_sha256=beta2.file_digest(base_path),
                expected_manifest_sha256=None,
            )

            with ZipFile(output_path) as archive:
                self.assertEqual(archive.read('dem'), bytes(binary))
                self.assertEqual(archive.read('codigo/README.md'), source_files['README.md'])
                installer = archive.read('iniciar.sh')
                self.assertIn(b'DEM42-Beta-Privada-2.zip', installer)
                self.assertNotIn(b'DEM42-Beta-Privada-1.zip', installer)
                self.assertIn(b'Revisa DEM42-Beta-Privada-2.zip.', installer)
                self.assertIn(beta2.digest(archive.read('SHA256SUMS')).encode(),
                              installer)
            self.assertTrue(Path(f'{output_path}.sha256').is_file())

    def test_version_incoherente(self):
        with self.assertRaises(ValueError):
            pkg.check_readme(self.readme + '\nDEM v99.99.99')

    def test_descarga_incorrecta(self):
        with self.assertRaises(ValueError):
            pkg.check_readme(self.readme.replace(self.asset, 'inexistente.zip'))

    def test_contador_original(self):
        with self.assertRaises(ValueError):
            pkg.check_readme(self.readme.replace(pkg.HITS, 'https://example.invalid'))

    def test_contador_visible(self):
        self.assertIn(f'<a href="{pkg.HITS}"><img src="{pkg.HITS}.svg"', self.readme)
        self.assertIn('<br>', self.readme.split(pkg.HITS, 1)[0])

    def test_enlaces_locales(self):
        links = re.compile(r'(?:\]\(|(?:href|src)=")([^")]+)')
        for document in ['GUIA-v2.md', 'README.en.md', 'README.md', 'docs/GUIA.md', 'docs/PUBLICAR.md', 'docs/ARQUITECTURA.md', 'docs/DOT.md', 'docs/PLAN-ANDROID.md', 'docs/PLUGINS.md', 'docs/AUDITORIA.md', 'docs/ESTUDIO.md', 'VERIFICACION.md', 'CHANGELOG.md', 'SECURITY.md']:
            text = self.files[document].decode()
            for url in links.findall(text):
                path = unquote(url.split('#')[0])
                if not path or '://' in path:
                    continue
                resolved = posixpath.normpath(str(PurePosixPath(document).parent / path))
                with self.subTest(doc=document, url=url):
                    self.assertIn(resolved, self.files)

    def test_cabecera(self):
        svg = ET.fromstring(self.files['docs/media/dem.svg'])
        self.assertEqual(svg.tag, '{http://www.w3.org/2000/svg}svg')
        self.assertIn('Autonomous Cognitive Presence', ''.join(svg.itertext()))

    def bloque(self, titulo):
        section = self.readme.split('### '+titulo, 1)[1].split('\n### ', 1)[0]
        block = re.search(r'```bash\n(.*?)\n```', section, re.S)
        self.assertIsNotNone(block, titulo)
        return block.group(1)

    def test_instrucciones_de_instalacion(self):
        for heading in ['Termux · Si DEM ya está instalado', 'Termux ARM64 · Instalar el ZIP precompilado',
                        'Termux · Compilar desde GitHub', 'Linux de escritorio · Compilar desde GitHub']:
            snippet = self.bloque(heading)
            self.assertIn(snippet, self.files['docs/GUIA.md'].decode())
            subprocess.run(['bash', '-n'], input=snippet, check=True, text=True)
        self.assertIn(self.bloque('Termux ARM64 · Instalar el ZIP precompilado'),
                      self.files['packaging/LEEME.txt'].decode())
        self.assertEqual(self.bloque('Termux · Si DEM ya está instalado'), '"$PREFIX/bin/dem" --open')

    def probar_instalacion(self, termux):
        # El instalador real se ejecuta en un HOME temporal con Git, pkg y Cargo simulados.
        heading = ('Termux' if termux else 'Linux de escritorio')+' · Compilar desde GitHub'
        snippet = self.bloque(heading)
        with tempfile.TemporaryDirectory() as tmp:
            home = Path(tmp)/'Mi directorio'
            prefix = home/'com.termux/files/usr'
            tools = home/'tools'
            tools.mkdir(parents=True)
            env = dict(HOME=str(home), PATH=str(tools)+os.pathsep+os.environ['PATH'],
                       DEM_SRC=str(pkg.ROOT), DEM_VERSION='DEM v'+pkg.VERSION)
            if termux:
                env['PREFIX'] = str(prefix)
            for name, stub in {
                'pkg': 'test "$*" = "install git rust clang"',
                'git': 'test "$*" = "clone '+pkg.REPO+'.git"\nmkdir deus-ex-machina\n'
                       'cp "$DEM_SRC/Cargo.toml" "$DEM_SRC/install.sh" deus-ex-machina/',
                'cargo': 'mkdir -p target/release\ncat > target/release/deus-ex-machina <<\'APP\'\n'
                         '#!/usr/bin/env bash\nif [[ "$1" = --version ]]; then echo "$DEM_VERSION"; '
                         'else printf "%s|%s\\n" "$0" "$1" > "$HOME/arranque"; fi\nAPP\n'
                         'chmod +x target/release/deus-ex-machina'
            }.items():
                p = tools/name
                p.write_text('#!/usr/bin/env bash\nset -eu\n'+stub+'\n')
                p.chmod(0o755)
            result = subprocess.run(['bash', '-c', snippet], env=env, cwd=home,
                                    capture_output=True, text=True, timeout=15)
            self.assertEqual(result.returncode, 0, result.stderr)
            expected = (prefix if termux else home/'.local')/'bin/dem'
            self.assertEqual((home/'arranque').read_text().strip(),
                             str(expected)+'|'+('--open' if termux else ''))
            self.assertIn('DEM instalado en '+str(expected), result.stdout)

    def test_clon_termux(self):
        self.probar_instalacion(True)

    def test_clon_linux(self):
        self.probar_instalacion(False)

    def test_abrir_en_termux_arm64(self):
        # Los scripts son los distribuidos. Un lanzador de prueba sustituye solo al ELF de Android.
        with tempfile.TemporaryDirectory() as path:
            home = Path(path)/'Directorio privado'
            root = home/'DEM de prueba'
            tools = home/'com.termux/files/usr/bin'
            tools.mkdir(parents=True)
            binary = root/'bin/android-arm64/dem'
            binary.parent.mkdir(parents=True)
            env = dict(HOME=str(home), PREFIX=str(tools.parent), PATH=str(tools)+os.pathsep+os.environ['PATH'])
            (tools/'uname').write_text('#!/usr/bin/env bash\necho aarch64\n')
            (tools/'uname').chmod(0o755)
            installed = tools/'dem'
            installed.write_text('anterior')
            for src in ('packaging/abrir.sh', 'install.sh', 'Cargo.toml'):
                (root/Path(src).name).write_bytes(self.files[src])
            binary.write_text('#!/usr/bin/env bash\nset -eu\nif [[ "$1" = --version ]]; then echo "DEM v'+pkg.VERSION+
                              '"; else printf "%s|%s" "$0" "$1" > "$HOME/inicio"; fi\n')
            (binary.parent/'SHA256SUMS').write_text(pkg.digest(binary.read_bytes())+'  dem\n')
            sums = ''.join(pkg.digest(p.read_bytes())+'  ./'+p.relative_to(root).as_posix()+'\n'
                           for p in sorted(root.rglob('*')) if p.is_file())
            (root/'SHA256SUMS.txt').write_text(sums)
            def launch():
                return subprocess.run(['bash', str(root/'abrir.sh')], env=env, cwd=home,
                                      capture_output=True, text=True, timeout=15)
            for _ in range(2):
                result = launch()
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual((home/'inicio').read_text(), str(installed)+'|--open')
                (home/'inicio').unlink()
            backups = list(tools.glob('dem.bak-*'))
            self.assertEqual(len(backups), 1)
            self.assertEqual(backups[0].read_text(), 'anterior')
            expected = installed.read_bytes()
            binary.write_bytes(b'incompleto')
            self.assertNotEqual(launch().returncode, 0)
            self.assertFalse((home/'inicio').exists())
            self.assertEqual(installed.read_bytes(), expected)

    def test_cuaderno_incluye_flujo(self):
        kit = pkg.build()
        self.assertEqual(kit['flujo.py'], self.files['tests/flow.py'])
        self.assertEqual(kit['AUDITORIA.md'], self.files['docs/AUDITORIA.md'])
        self.assertIn('python flujo.py --cli', kit['GUIA.txt'].decode())

    def test_descargas_duplicadas(self):
        snippet = self.bloque('Termux ARM64 · Instalar el ZIP precompilado')
        snippet = snippet.replace('/sdcard/Download', '"$HOME/Descargas"')
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / 'Descargas'
            folder.mkdir()
            env = dict(PATH=os.environ['PATH'], HOME=tmp)
            def execute():
                return subprocess.run(['bash', '-c', snippet], env=env, capture_output=True, text=True)
            self.assertNotEqual(execute().returncode, 0)
            for name, stamp in [(self.asset, 100), (self.asset[:-4]+' (1).zip', 200),
                                (pkg.PREFIX+'Termux.zip', 300)]:
                file = folder / name
                with ZipFile(file, 'w') as z:
                    z.writestr('abrir.sh', f'echo {stamp}\n')
                os.utime(file, (stamp, stamp))
            result = execute()
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stdout.strip(), '200')

    def test_termux_incluye_fuentes_de_recompilacion(self):
        files = pkg.termux_sources(self.files)
        for path in pkg.embedded_paths(self.files):
            with self.subTest(path=path):
                self.assertEqual(files[path], self.files[path])
        self.assertIn('qa/ANDROID.html', files)

    def test_gateway_en_fuentes(self):
        embedded = self.files['src/source.rs'].decode().split('= embedded!(', 1)[1].split(');', 1)[0]
        for path in ('tests/gateway.py', 'tests/gateway_restart.py', 'tests/gateway_agenda.py'):
            with self.subTest(path=path):
                self.assertIn(path, self.files)
                self.assertIn(f'"{path}"', embedded)

    def test_termux_exige_licencia_y_avisos_correctos(self):
        contents = pkg.termux_sources(self.files)
        pkg.check_license(contents)
        for inconsistent in (
            dict(contents, LICENSE=b'MIT License\n'),
            dict(contents, LICENSE=b''),
            dict(contents, LICENSE=contents['LICENSE'].replace(b'Required Notice: Copyright (c) 2026 git5', b'')),
            dict(contents, **{'THIRD_PARTY_NOTICES.txt': b''}),
        ):
            with self.assertRaises(ValueError):
                pkg.check_license(inconsistent)
        with patch.dict(pkg.PACKAGE, license='MIT'), self.assertRaises(ValueError):
            pkg.check_license(contents)

    def test_sin_datos_de_ejecucion(self):
        self.assertIn('LICENSE', self.files)
        self.assertFalse(any(name.startswith(('bin/', 'target/', 'dist/')) for name in self.files))
        self.assertNotIn('config.toml', self.files)
        self.assertEqual(pkg.PACKAGE['name'], 'deus-ex-machina')


if __name__ == '__main__':
    unittest.main()
