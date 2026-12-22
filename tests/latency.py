"""End-to-end Studio benchmark. Only synthetic prompts and a timed loopback model."""
import json
import os
from pathlib import Path
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import statistics
import subprocess
import tempfile
import threading
import time
from playwright.sync_api import sync_playwright

binary = Path(os.environ.get("DEM_TEST_BIN","target/debug/deus-ex-machina")).resolve()
requests=[]
class Model(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass
    def do_POST(self):
        body=json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        payload=json.loads(body['prompt'])
        requests.append((len(body['system'].encode()),len(body['prompt'].encode()),payload))
        result=dict(intent="consulta",goal="Definición",actions=[],answer=f"Respuesta sintética {len(requests)}")
        raw=json.dumps({"response":json.dumps(result)}).encode()
        time.sleep(.175)
        self.send_response(200)
        self.send_header('Content-Length',str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

with tempfile.TemporaryDirectory() as home, ThreadingHTTPServer(("127.0.0.1",0),Model) as server, sync_playwright() as driver:
    threading.Thread(target=server.serve_forever,daemon=True).start()
    env=dict(HOME=home, XDG_CONFIG_HOME=home+'/cfg', DEM_WORKSPACE=home+'/work', PATH=os.environ['PATH'])
    cfg=Path(home)/'cfg/dem/config.toml'
    cfg.parent.mkdir(parents=True)
    cfg.write_text(f'[providers.local]\nenabled=true\nmodel="test"\nendpoint="http://127.0.0.1:{server.server_port}"\n')
    proc=subprocess.Popen([binary,'--serve','-w','0'],env=env,stdout=subprocess.PIPE,text=True)
    try:
        for _ in range(3): url=proc.stdout.readline().strip()
        opts={'executable_path':os.environ['DEM_CHROMIUM']} if os.getenv("DEM_CHROMIUM") else {}
        browser=driver.chromium.launch(**opts)
        page=browser.new_page(viewport={'width':360,'height':800})
        page.goto(url)
        page.wait_for_function("document.getElementById('send').getAttribute('aria-label')==='Enviar tarea'")
        durations=[]
        for i in range(1,10):
            page.fill('#prompt',f'¿Qué es la fotosíntesis en plantas de tipo {i}?')
            start=time.monotonic()
            page.click('#send')
            page.wait_for_function("value => document.body.innerText.includes(value)",arg=f'Respuesta sintética {i}',timeout=8000)
            durations.append(round((time.monotonic()-start)*1000))
        assert len(requests)==9
        assert all(size<1500 and not req["proyecto"]["archivos"] for size,_,req in requests)
        page.fill('#prompt','Compara el coste de una arquitectura de servicios y una API monolítica en este proyecto')
        page.click('#send')
        page.wait_for_function("value => document.body.innerText.includes(value)",arg='Respuesta sintética 10',timeout=8000)
        assert requests[-1][0]>requests[0][0]
        assert any("Arquitectura" in rule for rule in requests[-1][2]["contexto"]["criterios"]["revision"])
        print("OK análisis de arquitectura conserva el contexto completo")
        print('Studio, 9 turnos, proveedor simulado de 175 ms. Latencia ms',durations,'mediana',statistics.median(durations),'máximo',max(durations),'bytes del sistema',requests[0][0],flush=True)
        browser.close()
    finally:
        proc.terminate()
        proc.wait(timeout=8)
        server.shutdown()
