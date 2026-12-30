"""End-to-end retry guard, local synthetic model, no provider quota or real projects."""
import json
import os
import sqlite3
import subprocess
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

BIN = Path(os.environ.get("DEM_TEST_BIN", "target/debug/deus-ex-machina")).resolve()
cases = {"fail": [], "recover": [], "resume": [], "first-stop": [], "resume-first": [], "unrelated": []}
current = "fail"

class Model(BaseHTTPRequestHandler):
    def log_message(self, *args): pass
    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        req = json.loads(body["prompt"])
        calls = cases[current]
        calls.append(req)
        n = len(calls)
        if current == "first-stop" and n == 2:
            self.send_error(401)
            return
        action = {"tool": "patch_file", "path": "sample.txt", "find": "absent", "replace": "changed"}
        if current == "recover" and n == 2:
            action = {"tool": "read_file", "path": "sample.txt"}
        if current == "unrelated" and n == 2:
            action = {"tool": "read_file", "path": "other.txt"}
        if current == "unrelated" and n == 3:
            action = {"tool": "patch_file", "path": "sample.txt", "find": "original", "replace": "verified"}
        if current == "recover" and n == 3:
            action = {"tool": "patch_file", "path": "sample.txt", "find": "original", "replace": "verified"}
        raw = json.dumps({"response": json.dumps({"goal": "Editar ejemplo local", "actions": [action]})}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

with tempfile.TemporaryDirectory() as h, ThreadingHTTPServer(("127.0.0.1", 0), Model) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    env = {**os.environ, "HOME": h, "XDG_CONFIG_HOME": h + "/cfg",
           "DEM_WORKSPACE": h + "/work", "DEM_LOCAL_ONLY": "1", "NO_PROXY": "127.0.0.1"}
    for key in list(env):
        if key.endswith("_API_KEY"): env.pop(key)
    cfg = Path(h) / "cfg/dem/config.toml"
    cfg.parent.mkdir(parents=True)
    cfg.write_text(f'[providers.local]\nenabled=true\nmodel="test"\nendpoint="http://127.0.0.1:{server.server_port}"\n')
    db = Path(h) / "work/projects/principal/.presence/memory.db"
    def cli(q):
        return subprocess.run([BIN, "-m", "fallback", "-q", q], env=env, text=True, capture_output=True, timeout=20)
    def last():
        with sqlite3.connect(db) as c:
            return json.loads(c.execute("SELECT data FROM runs ORDER BY seq DESC LIMIT 1").fetchone()[0])
    cli(":status")
    file = db.parents[1] / "sample.txt"
    file.write_text("original")
    cli("Modifica sample.txt: sustituye original por verified")
    fail = last()
    assert fail["status"] == "failed", fail
    assert fail["recovery"]["paused"] and len(fail["recovery"]["failures"]) == 2, fail
    assert len(cases["fail"]) == 2, cases["fail"]
    assert cases["fail"][1]["diagnostico_recuperacion"]["inspection_required"]
    assert file.read_text() == "original", file.read_text()
    # A bare continuation after the ceiling cannot reset the error budget.
    # Each CLI call starts a fresh process and uses the same persistent database.
    current = "resume"
    cli(":continue " + fail["id"])
    resumed = last()
    assert resumed["status"] == "partial" and resumed["recovery"]["paused"], resumed
    assert len(cases["resume"]) == 0
    assert file.read_text() == "original"
    # One previous rejected plan followed by an unrelated transport interruption
    # must also be remembered across a linked continuation.
    current = "first-stop"
    cli("Edita sample.txt para probar otra revisión del archivo")
    prior = last()
    assert prior["status"] == "failed" and len(prior["recovery"]["failures"]) == 1, prior
    current = "resume-first"
    cli(":continue " + prior["id"])
    stopped = last()
    assert stopped["recovery"]["paused"] and len(stopped["recovery"]["failures"]) == 2, stopped
    assert len(cases["resume-first"]) == 1
    assert cases["resume-first"][0]["diagnostico_recuperacion"]["inspection_required"]
    assert file.read_text() == "original"
    # Reading an unrelated file does not satisfy the known failed patch's gate.
    current = "unrelated"
    file.with_name("other.txt").write_text("irrelevante")
    cli("Corrige sample.txt con una comprobación de contenido")
    unrelated = last()
    assert unrelated["recovery"]["paused"] and unrelated["recovery"]["target"] == "sample.txt", unrelated
    assert len(cases["unrelated"]) == 3 and file.read_text() == "original"
    assert cases["unrelated"][2]["diagnostico_recuperacion"]["inspection_required"]
    # A genuinely fresh request can correct the first failure after a real reading.
    current = "recover"
    cli("Edita el archivo sample.txt y cambia original a verified")
    pending = last()
    assert pending["status"] == "pending", pending
    assert len(cases["recover"]) == 3, cases["recover"]
    assert pending["recovery"]["failures"] and not pending["recovery"]["inspection_required"]
    assert not pending["recovery"]["paused"]
    assert file.read_text() == "original"
    cli(":approve " + pending["ticket"])
    assert file.read_text() == "verified"
    print("OK · pausa persistente al retomar, presupuesto de fallo conservado tras reinicio, corrección con evidencia tras un fallo, guardado solo después de aprobación")
    server.shutdown()
