"""Restart a disposable Daemon while a loopback model is still planning."""
import fcntl
import json
import os
import re
import selectors
import subprocess
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.request import Request, urlopen

BIN = Path(os.getenv("DEM_TEST_BIN", "target/debug/deus-ex-machina")).resolve()
entered = threading.Event()
release = threading.Event()
calls = []


class Model(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        calls.append(json.loads(request["prompt"])["peticion"])
        if len(calls) == 1:
            entered.set()
            release.wait(30)
        data = json.dumps({"response": json.dumps(
            {"goal": "Prueba local", "answer": "Sin acciones", "actions": []})}).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        try:
            self.wfile.write(data)
        except (BrokenPipeError, ConnectionResetError):
            pass


def stop(proc, hard=False):
    if proc.poll() is None:
        (proc.kill if hard else proc.terminate)()
    try:
        proc.communicate(timeout=8)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.communicate(timeout=8)
        raise


with tempfile.TemporaryDirectory() as home, ThreadingHTTPServer(("127.0.0.1", 0), Model) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        env = dict(os.environ, HOME=home, XDG_CONFIG_HOME=home + "/cfg",
                   DEM_WORKSPACE=home + "/work", NO_PROXY="127.0.0.1")
        for provider in ("OPENAI", "GEMINI", "DEEPSEEK", "MIMO"):
            env.pop(provider + "_API_KEY", None)
        cfg = Path(home) / "cfg/dem/config.toml"
        cfg.parent.mkdir(parents=True)
        cfg.write_text('[agent]\nmode="fallback"\n[providers.local]\nenabled=true\n'
                       f'model="local"\nendpoint="http://127.0.0.1:{server.server_port}"\n')

        def launch():
            proc = subprocess.Popen([BIN, "--daemon", "-w", "0"], env=env, stdout=subprocess.PIPE)
            try:
                with selectors.DefaultSelector() as selector:
                    selector.register(proc.stdout, selectors.EVENT_READ)
                    output = b""
                    deadline = time.monotonic() + 10
                    while time.monotonic() < deadline:
                        if not selector.select(max(0, deadline - time.monotonic())):
                            break
                        data = os.read(proc.stdout.fileno(), 4096)
                        if not data:
                            break
                        output += data
                        match = re.search(rb"(http://127\.0\.0\.1:\d+)/#key=(\w+)&project=principal\n", output)
                        if match:
                            return proc, *[field.decode() for field in match.groups()]
                raise AssertionError("Daemon no publicó su enlace local")
            except BaseException:
                stop(proc, hard=True)
                raise

        def api(path, payload=None):
            req = Request(base + "/api/gateway/v1" + path,
                          data=None if payload is None else json.dumps(payload).encode(),
                          headers={"Authorization": "Bearer " + token, "Content-Type": "application/json"})
            with urlopen(req, timeout=8) as response:
                assert response.status == (202 if payload is not None else 200)
                return json.load(response)

        prefix = "/projects/principal"
        original = "Resume el propósito del faro de prueba en una oración"
        control = "Explica la idea de una biblioteca de prueba en una oración"
        proc, base, token = launch()
        try:
            run = api(prefix + "/query", {"query": original})["run"]
            run_url = prefix + "/runs/" + run
            assert entered.wait(8), "El modelo local nunca recibió la consulta"
            assert api(run_url)["status"] == "planning"
            assert api("/status")["active_tasks"] == 1
        finally:
            stop(proc, hard=True)
            release.set()

        # A live CLI session can own this project even with no Daemon tasks.
        writer = Path(env["DEM_WORKSPACE"]) / "projects/principal/.presence/writer"
        with writer.open("rb") as handle:
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
            proc, base, token = launch()
            try:
                assert api(run_url)["status"] == "planning"
                assert calls == [original], calls
            finally:
                stop(proc)

        proc, base, token = launch()
        try:
            assert api("/status")["active_tasks"] == 0
            first = api(run_url)["status"]
            assert calls == [original], calls
            control_id = api(prefix + "/query", {"query": control})["run"]
            deadline = time.monotonic() + 8
            while time.monotonic() < deadline:
                if api(prefix + "/runs/" + control_id)["status"] == "done":
                    break
                time.sleep(.04)
            else:
                raise AssertionError("La consulta de control no terminó")
            after = api(run_url)["status"]
            assert calls == [original, control], calls
            print(f"Primera lectura: {first}; tras el control: {after}; reejecuciones: 0", flush=True)
            assert (first, after) == ("interrupted", "interrupted")
        finally:
            stop(proc)
    finally:
        release.set()
        server.shutdown()
