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


class Publicacion(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.files = pkg.sources()
        cls.readme = cls.files['README.md'].decode()
        cls.asset = f'{pkg.PREFIX}Termux.zip'

    def test_redaccion_independiente_de_la_version(self):
        # Formato de la portada que acompañaba a v2.0.0 en GitHub.
        text = (
            f'[![Visitas al repositorio]({pkg.HITS}.svg)]({pkg.HITS})\n'
            f'[Descargar v{pkg.VERSION} para Termux]({pkg.REPO}/releases/download/v{pkg.VERSION}/{self.asset}) '
            f'[Ver publicación]({pkg.REPO}/releases/tag/v{pkg.VERSION})'
        )
        pkg.check_readme(text)
        pkg.check_readme(self.readme)

    def test_version_incoherente(self):
        with self.assertRaises(ValueError):
            pkg.check_readme(self.readme + '\nDEM v99.99.99')

    def test_descarga_incorrecta(self):
        with self.assertRaises(ValueError):
            pkg.check_readme(self.readme.replace(self.asset, 'inexistente.zip'))

    def test_contador_original(self):
        with self.assertRaises(ValueError):
            pkg.check_readme(self.readme.replace(pkg.HITS, 'https://example.invalid'))

    def test_enlaces_locales(self):
        links = re.compile(r'(?:\]\(|(?:href|src)=")([^")]+)')
        for document in ['README.md', 'docs/GUIA.md', 'docs/PUBLICAR.md', 'docs/ARQUITECTURA.md', 'docs/DOT.md', 'docs/PLAN-ANDROID.md']:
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

    def test_instrucciones_de_instalacion(self):
        body = re.search(r'```bash\n(\(\n.*?\n\))\n```', self.readme, re.S)
        self.assertIsNotNone(body)
        snippet = body.group(1)
        for name in ['docs/GUIA.md', 'packaging/LEEME.txt']:
            self.assertIn(snippet, self.files[name].decode(), name)
        subprocess.run(['bash', '-n'], input=snippet, check=True, text=True)

    def test_descargas_duplicadas(self):
        snippet = self.readme.split("```bash\n", 1)[1].split("\n```", 1)[0]
        snippet = snippet.replace('/sdcard/Download', '"$HOME/Descargas"')
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / 'Descargas'
            folder.mkdir()
            env = dict(PATH=os.environ['PATH'], HOME=tmp)
            def execute():
                return subprocess.run(['bash', '-c', snippet], env=env, capture_output=True, text=True)
            self.assertNotEqual(execute().returncode, 0)
            for name, stamp in [(self.asset, 100), (self.asset[:-4]+' (1).zip', 200)]:
                file = folder / name
                with ZipFile(file, 'w') as z:
                    z.writestr('abrir.sh', f'echo {stamp}\n')
                os.utime(file, (stamp, stamp))
            result = execute()
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stdout.strip(), '200')

    def test_sin_datos_de_ejecucion(self):
        self.assertIn('LICENSE', self.files)
        self.assertFalse(any(name.startswith(('bin/', 'target/', 'dist/')) for name in self.files))
        self.assertNotIn('config.toml', self.files)
        self.assertEqual(pkg.PACKAGE['name'], 'deus-ex-machina')


if __name__ == '__main__':
    unittest.main()
