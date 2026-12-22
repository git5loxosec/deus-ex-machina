"""Exercise pending synthetic proposals in Studio's isolated trial frames."""
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile
import time
from urllib.parse import urlsplit
from playwright.sync_api import sync_playwright

binary = Path(os.getenv('DEM_TEST_BIN', 'target/debug/deus-ex-machina')).resolve()
assert not os.getenv("GEMINI_API_KEY")
cases = sorted(Path(os.environ['DEM_TRIAL_DIR']).glob('case-[0-9]'))
assert len(cases) == 5

def trial(browser, workspace):
    studio = workspace / 'projects/dem-studio'
    with tempfile.TemporaryDirectory() as home:
        env = dict(HOME=home, PATH=os.environ['PATH'], XDG_CONFIG_HOME=home+'/cfg',
                   DEM_WORKSPACE=str(workspace))
        app = subprocess.Popen([binary,'--project','dem-studio','--serve','-w','0'], env=env, stdout=subprocess.PIPE, text=True)
        page = browser.new_page(viewport={'width':360,'height':800}, service_workers='block')
        try:
            for _ in range(3):
                url = app.stdout.readline().strip()
            origin = urlsplit(url)._replace(path="", query="", fragment="").geturl()
            page.route('**/*',lambda route: route.continue_() if route.request.url.startswith(origin+'/') else route.abort())
            assert url.endswith('&project=dem-studio')
            page.goto(url)
            page.wait_for_function("sessionStorage.getItem('dem.project')==='dem-studio'",timeout=12000)
            page.locator('#labRun').click(timeout=16000)
            deadline = time.monotonic() + 45
            with sqlite3.connect(studio/'.presence/memory.db') as db:
                while time.monotonic()<deadline:
                    page.wait_for_timeout(200)
                    rec = json.loads(db.execute('SELECT data FROM runs ORDER BY seq DESC LIMIT 1').fetchone()[0])
                    checks = [s for s in rec['steps'] if s['tool']=='lab_check']
                    if rec['status']=='failed' or (rec.get('lab') or {}).get('phase')=='verified':
                        break
            assert not list((studio/'modules').glob('*.js'))
            passed = len(checks)==1 and checks[0]['state']=='done' and (rec.get('lab') or {}).get('phase')=='verified'
            if not passed:
                diagnostic = str(checks)
                print('Fallo de laboratorio',workspace.name,rec['status'],[tag for tag in
                      ('No se cumplió','Geometría','Malla','contorno','Falta','visib','render','canvas','perfil','selector','Sin apariencia','SyntaxError','is not','undefined','selector','prueba','comprobación','interacción','Error','tapado','vacío','Sin informe','contraste','pantalla') if tag in diagnostic])
            return passed
        finally:
            page.close()
            app.terminate()
            app.wait(timeout=10)

with sync_playwright() as pw:
    browser = pw.chromium.launch()
    results = []
    for case in cases:
        try:
            outcome = trial(browser,case)
        except Exception as err:
            print('Error de ensayo',case.name,type(err).__name__,flush=True)
            outcome = False
        results.append(outcome)
        print('Ensayo 320/360/768/1366',case.name,outcome,flush=True)
    browser.close()
    assert all(results), results
