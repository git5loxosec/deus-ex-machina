"""Independent post-consolidation acceptance, synthetic loopback only.

Run with DEM_TEST_BIN=/path/to/dem python3 tests/acceptance_reconciliation.py.
--fixtures-only checks transport fixtures, NOT the Rust implementation.
"""
import argparse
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
from urllib.error import HTTPError
from urllib.request import ProxyHandler, Request, build_opener

BIN = Path(os.getenv("DEM_TEST_BIN", "target/debug/deus-ex-machina")).resolve()
OPENER = build_opener(ProxyHandler({}))
A = "Explica el concepto de faro de prueba ALFA7342 en una oración"
B = "Explica el concepto de atlas de prueba BETA9268 en una oración"
C = "Explica la función de un reloj de prueba GAMMA1839 en una oración"


class Sentinel(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        raw = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        with self.server.guard:
            self.server.calls.append((self.path, raw))
        if self.path == "/api/generate":
            # Diagnostic input is a bare string; actual planning uses a JSON envelope.
            try:
                prompt = json.loads(raw["prompt"])
            except (KeyError, ValueError):
                prompt = {}
            if not isinstance(prompt, dict):
                prompt = {}
            task = prompt.get("peticion")
            if task in (A, B):
                self.server.entered[task].set()
                self.server.release[task].wait(25)
            answer = "SENTINEL_" + {A: "ALFA", B: "BETA", C: "GAMMA"}.get(task, "OK")
            body = {"response": json.dumps({"intent": "consulta", "goal": "Prueba local",
                    "answer": answer, "actions": [], "more": False}), "done": True, "done_reason": "stop"}
        elif self.path.startswith("/gemini/"):
            body = {"candidates": [{"content": {"parts": [{"text": "{\"ok\":true}"}]},
                                    "finishReason": "STOP"}]}
        else:
            body = {"choices": [{"message": {"content": "{\"ok\":true}"},
                                 "finish_reason": "stop"}]}
        data = json.dumps(body).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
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


def launch(env):
    proc = subprocess.Popen([BIN, "--daemon", "-w", "0"], env=env, stdout=subprocess.PIPE)
    try:
        with selectors.DefaultSelector() as selector:
            selector.register(proc.stdout, selectors.EVENT_READ)
            output = b""
            deadline = time.monotonic() + 12
            while time.monotonic() < deadline and selector.select(max(0, deadline - time.monotonic())):
                chunk = os.read(proc.stdout.fileno(), 4096)
                if not chunk:
                    break
                output += chunk
                match = re.search(rb"(http://127\.0\.0\.1:\d+)/#key=(\w+)&project=principal", output)
                if match:
                    return proc, *[field.decode() for field in match.groups()]
        raise AssertionError("No local daemon address")
    except BaseException:
        stop(proc, hard=True)
        raise


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--fixtures-only", action="store_true")
    args = parser.parse_args()
    if not args.fixtures_only and not BIN.is_file():
        parser.error("Compiled DEM required; set DEM_TEST_BIN, or use --fixtures-only")
    with tempfile.TemporaryDirectory() as d, ThreadingHTTPServer(("127.0.0.1", 0), Sentinel) as http:
        http.calls = []
        http.guard = threading.Lock()
        http.entered = {task: threading.Event() for task in (A, B)}
        http.release = {task: threading.Event() for task in (A, B)}
        threading.Thread(target=http.serve_forever, daemon=True).start()
        base = f"http://127.0.0.1:{http.server_port}"
        root = Path(d)
        cfg = root / "cfg/dem/config.toml"
        cfg.parent.mkdir(parents=True)
        # Allowlist the environment: no real API credentials, opt-ins, proxies or model paths.
        env = {k: os.environ[k] for k in ("PATH", "LANG", "LD_LIBRARY_PATH", "TZ") if k in os.environ}
        env.update(HOME=d, XDG_CONFIG_HOME=str(root / "cfg"),
                   DEM_WORKSPACE=str(root / "work"), NO_PROXY="127.0.0.1")
        providers = ("gemini", "deepseek", "mimo", "openai", "nvidia")
        def write(legacy=(), local=False, hf=False):
            cfg.write_text("[providers]\n" + "".join(
                f'[providers.{name}]\nenabled=true\napi_key="fixture-not-a-real-key"\n'
                f'model="synthetic"\nendpoint="{base}/{name}"\n' for name in legacy)
                + (f'[providers.huggingface]\nenabled=true\napi_key="fixture"\nendpoint="{base}/hf"\n' if hf else "")
                + (f'[providers.local]\nenabled=true\nmodel="fixture"\nendpoint="{base}"\n' if local else ""))
        def cli(line, **overrides):
            return subprocess.run([BIN, "-q", line], env={**env, **overrides},
                                  text=True, capture_output=True, timeout=20)
        def paths():
            with http.guard:
                return [path for path, body in http.calls]
        def clear():
            with http.guard:
                http.calls.clear()

        try:
            for path in ("/api/generate", "/gemini/synthetic:generateContent", "/deepseek/chat/completions"):
                with OPENER.open(Request(base + path, data=b'{"prompt":"diagnostic"}'), timeout=3) as response:
                    assert response.status == 200 and json.load(response)
            assert len(paths()) == 3
            clear()
            print("PASS sentinel fixtures (loopback, legacy and local response formats)")
            if args.fixtures_only:
                print("NOT RUN: DEM cost-policy and cross-project runtime assertions")
                return

            # Positive control proves the test could observe configured legacy sends.
            for family in providers:
                write(legacy=(family,))
                r = cli(":api", DEM_COST_POLICY="configured")
                assert r.returncode == 0 and len(paths()) == 1 and paths()[0].startswith("/" + family + "/"), (r.stderr, paths())
                clear()
            # An enabled HF with forbidden destination and explicit billing opt-in
            # must be skipped before candidate validation when free-only is active.
            for policy, override in (("free-only", "0"), ("local-only", "0"), ("typo", "0"),
                                     ("", "0"), ("configured", "1")):
                write(legacy=providers, hf=True, local=True)
                r = cli(":api", DEM_COST_POLICY=policy, DEM_LOCAL_ONLY=override, DEM_ALLOW_PAID_HF="1")
                assert r.returncode == 0 and paths() == ["/api/generate"], (policy, r.stderr, paths())
                clear()
                write(legacy=providers, hf=True)
                r = cli(":api", DEM_COST_POLICY=policy, DEM_LOCAL_ONLY=override, DEM_ALLOW_PAID_HF="1")
                assert r.returncode != 0 and not paths(), (policy, r.stdout, paths())
            print("PASS policy: legacy positive controls, paid routes excluded, no remote fallback")

            write(local=True)
            env["DEM_COST_POLICY"] = "local-only"
            r = cli(":new qa-beta")
            assert r.returncode == 0, r.stderr
            proc, url, token = launch(env)

            def api(path, data=None, expected=200):
                req = Request(url + "/api/gateway/v1" + path,
                              data=None if data is None else json.dumps(data).encode(),
                              headers={"Authorization": "Bearer " + token, "Content-Type": "application/json"})
                try:
                    with OPENER.open(req, timeout=6) as response:
                        assert response.status == expected
                        return json.load(response)
                except HTTPError as err:
                    assert err.code == expected, (path, err.code, expected)
                    return None

            def poll(path, state):
                deadline = time.monotonic() + 12
                while time.monotonic() < deadline:
                    row = api(path)
                    if row["status"] == state:
                        return row
                    assert row["status"] not in ("failed", "stopped"), row
                    time.sleep(.05)
                raise AssertionError((path, state, row))

            a, b = "/projects/principal", "/projects/qa-beta"
            try:
                aid = api(a + "/query", {"query": A}, 202)["run"]
                bid = api(b + "/query", {"query": B}, 202)["run"]
                ar, br = a + "/runs/" + aid, b + "/runs/" + bid
                assert http.entered[A].wait(10) and http.entered[B].wait(10)
                assert api("/status")["active_tasks"] == 2
                api(b + "/runs/" + aid, expected=400)
                api(a + "/runs/" + bid, expected=400)
                api(a + "/query", {"query": C}, expected=400)
                # Finish B while A is still planning, then crash the daemon.
                http.release[B].set()
                assert "SENTINEL_BETA" in poll(br, "done")["reply"]
                assert api(ar)["status"] == "planning"
                stop(proc, hard=True)
            finally:
                stop(proc, hard=True)
                http.release[A].set()
                http.release[B].set()
            proc, url, token = launch(env)
            try:
                assert api(ar)["status"] == "interrupted"
                assert api(br)["status"] == "done"
                cid = api(a + "/query", {"query": C}, 202)["run"]
                assert "SENTINEL_GAMMA" in poll(a + "/runs/" + cid, "done")["reply"]
                assert api(ar)["status"] == "interrupted"
                with http.guard:
                    inputs = [json.loads(x["prompt"]) for p, x in http.calls if p == "/api/generate"]
                assert sorted(x["peticion"] for x in inputs) == sorted([A, B, C]), inputs
                for entry in inputs:
                    project = entry["proyecto"]["id"]
                    serialized = json.dumps(entry)
                    assert ("BETA9268" not in serialized if project == "principal" else
                            "ALFA7342" not in serialized and "GAMMA1839" not in serialized), entry
                print("PASS concurrent project isolation, daemon restart, no automatic replay")
            finally:
                stop(proc)
        finally:
            for event in http.release.values():
                event.set()
            http.shutdown()


if __name__ == "__main__":
    main()
