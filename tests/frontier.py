"""Nine-area regression fixtures. Two loopback endpoints, synthetic project, no credentials."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import json, os, sqlite3, subprocess, tempfile, threading

binary = Path(os.getenv("DEM_TEST_BIN", "target/debug/deus-ex-machina")).resolve()
seen = []

class Fixture(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        data = json.loads(body["messages"][-1]["content"])
        seen.append((self.path, data))
        local = self.path.startswith("/v1/")
        plan = dict(actions=[], answer="Respuesta local.")
        if "asyncio" in data.get("peticion", ""):
            plan["answer"] = "Según la documentación oficial, todo está verificado."
        elif "nota.txt" in data.get("peticion", ""):
            plan.update(intent="cambio",actions=[dict(tool="write_file",path="nota.txt",content="otro")])
        elif "config.json" in data.get("peticion", ""):
            valid = '{"tema":"azul"}'
            plan.update(intent="cambio", actions=[dict(tool="write_file", path="config.json",
                         content=valid if local else valid[:-1])])
        response = json.dumps({"choices":[{"message":{"content":json.dumps(plan)}}]}).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(response)))
        self.end_headers()
        self.wfile.write(response)

with tempfile.TemporaryDirectory() as home, ThreadingHTTPServer(("127.0.0.1",0), Fixture) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    env = dict(HOME=home,XDG_CONFIG_HOME=home+"/cfg",DEM_WORKSPACE=home+"/work",
               PATH=os.environ["PATH"],NO_PROXY="127.0.0.1",DEM_LOCAL_ONLY="1")
    config = Path(home)/"cfg/dem/config.toml"
    config.parent.mkdir(parents=True)
    project = Path(home)/"work/projects/principal"
    root = f"http://127.0.0.1:{server.server_port}"
    config.write_text(f"""[providers.local]
enabled=true
endpoint="{root}/v1"
model="local"
[providers.deepseek]
enabled=true
endpoint="{root}/remote"
model="reasoner"
api_key="fixture"
""")

    def ask(query,mode="single",expected_rc=0):
        result = subprocess.run([binary,"-m",mode,"-q",query],env=env,text=True,capture_output=True,timeout=40)
        assert result.returncode==expected_rc,(result.stdout,result.stderr)
        if query.startswith(":"):return
        with sqlite3.connect(project/".presence/memory.db") as db:
            return json.loads(db.execute("select data from runs order by seq desc limit 1").fetchone()[0])

    ask(":biblioteca contexto si")
    run=ask("Resume las garantías de asyncio en Python para programar tareas concurrentes")
    assert run["status"]=="waiting" and "documento" in run["reply"],run
    assert len(seen)==2 and all(p.startswith("/v1/") for p,_ in seen)
    assert seen[0][1]["contexto"]["aprendizaje"]["tema"]=="python asyncio"
    assert seen[1][1]["grafo"]["evaluacion"]["replanificado"]
    assert seen[1][1]["grafo"]["evaluacion"]["fuente_pendiente"]
    print("OK fuente pendiente, revisión y bloqueo de atribución inventada")
    seen.clear()
    run=ask("Genera en mi proyecto un archivo nota.txt con el texto exacto «Cielo»",expected_rc=1)
    assert run["status"]=="failed" and run["recovery"]["paused"] and not (project/"nota.txt").exists(),run
    assert len(seen)==2 and all(p.startswith("/v1/") for p,_ in seen)
    print("OK objetivo incumplido: pausa tras dos fallos, sin propuesta ni escritura")
    seen.clear()
    del env["DEM_LOCAL_ONLY"]
    run=ask("Crea el archivo config.json que contenga literalmente «azul» en el campo tema.","ensemble")
    assert run["status"]=="pending" and run["provider"].startswith("Simulación"),run
    assert len(seen)==2 and len(set(p for p,_ in seen))==2
    assert not (project/"config.json").exists()
    assert '{"tema":"azul"}' in run["steps"][-1]["output"]
    print("OK comparación local, JSON inválido eliminado, dos consultas y cero escrituras")
