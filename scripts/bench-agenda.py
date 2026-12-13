"""Compara las respuestas de avisos y del plan completo con 300 tareas ficticias."""
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
from urllib.parse import urlsplit, parse_qs
from urllib.request import Request, urlopen


def measure(binary, root):
    env = {key: os.environ[key] for key in ('PATH', 'LANG', 'LD_LIBRARY_PATH', 'TZ') if key in os.environ}
    env.update(HOME=root, XDG_CONFIG_HOME=root + '/cfg', DEM_WORKSPACE=root + '/work')
    subprocess.run([binary, '-q', ':tarea Revisar portada'], env=env, check=True, capture_output=True)
    path = Path(root) / 'work/projects/principal/.presence/memory.db'
    with sqlite3.connect(path) as db:
        base = json.loads(db.execute("SELECT value FROM prefs WHERE key='agenda'").fetchone()[0])['items'][0]
        items = [dict(base, id=n, title=f'Revisar la portada {n}', due=1 if n == 25 else None) for n in range(1, 301)]
        db.execute("UPDATE prefs SET value=? WHERE key='agenda'", [json.dumps(dict(items=items))])
    proc = subprocess.Popen([binary, '--serve', '-w', '0'], env=env, stdout=subprocess.PIPE, text=True)
    try:
        for _ in range(3):
            url = urlsplit(proc.stdout.readline().strip())
        headers = {'Authorization': 'Bearer ' + parse_qs(url.fragment)['key'][0]}

        def read(current):
            req = Request(f'http://{url.netloc}/api/agenda?current={current}', headers=headers)
            with urlopen(req, timeout=20) as response:
                body = response.read()
            return len(body), json.loads(body)['projects']

        full, detailed = read('principal')
        light, summary = read('')
        selected = next(row for row in detailed if row['id'] == 'principal')
        assert len(selected.pop('items')) == 300
        selected['items'] = None
        assert selected['attention'] == 1 and selected['next']['id'] == 25
        assert detailed == summary and light < full
        print(f'Agenda · {full} bytes completa · {light} bytes en segundo plano · {100*(1-light/full):.2f}% menos')
    finally:
        proc.terminate()
        proc.wait(8)


if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as root:
        measure(Path(sys.argv[1] if len(sys.argv) > 1 else 'target/debug/deus-ex-machina').resolve(), root)
