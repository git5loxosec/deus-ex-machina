"""Protocol smoke test: fake server, not a model performance measurement."""
import importlib.util
import json
from pathlib import Path
from http.server import BaseHTTPRequestHandler, HTTPServer
import threading

spec = importlib.util.spec_from_file_location(
    "bench", Path(__file__).resolve().parents[1] / "scripts/bench-hce.py")
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)
answers = dict(bench.CASES)


class Handler(BaseHTTPRequestHandler):
    mode = "valid"
    redirected = 0

    def do_GET(self):
        Handler.redirected += 1
        self.send_response(200)
        self.end_headers()

    def do_POST(self):
        data = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if self.mode == "redirect":
            self.send_response(302)
            self.send_header("Location", "/unexpected")
            self.end_headers()
            return
        if self.mode == "error":
            self.send_response(503)
            self.end_headers()
            return
        plan = {"answer": answers[data["messages"][-1]["content"]], "actions": []}
        if self.mode == "actions":
            plan["actions"] = [{"tool": "run_shell", "command": "echo test"}]
        if self.mode == "wrong":
            plan["answer"] = "incorrect"
        if self.mode == "malformed":
            self.send_response(200)
            self.end_headers()
            self.wfile.write(b"not-json")
            return
        out = {"choices": [{"message": {"content": json.dumps(plan)}}]}
        self.send_response(200)
        self.end_headers()
        self.wfile.write(json.dumps(out).encode())

    def log_message(self, *args):
        pass


server = HTTPServer(("127.0.0.1", 0), Handler)
thread = threading.Thread(target=server.serve_forever, daemon=True)
thread.start()
try:
    result = bench.benchmark(
        bench.endpoint(f"http://127.0.0.1:{server.server_port}/v1"), "mock")
    assert result["samples"] == len(bench.CASES)
    assert result["accuracy"] == 1
    assert result["p95_ms"] >= result["p50_ms"]
    for url in ("https://example.org/v1", "http://localhost:8080/v1",
                "http://127.0.0.1:8080@outside.test/v1"):
        try:
            bench.endpoint(url)
        except ValueError:
            continue
        raise AssertionError(url)
    for mode in ("actions", "wrong", "malformed", "redirect", "error"):
        Handler.mode = mode
        result = bench.benchmark(
            bench.endpoint(f"http://127.0.0.1:{server.server_port}/v1"), mode)
        assert result["samples"] == len(bench.CASES), mode
        assert result["accuracy"] == 0, mode
    assert Handler.redirected == 0
    print("HCE benchmark: 96 mock responses, redirects blocked, invalid actions rejected: PASS")
finally:
    server.shutdown()
    server.server_close()
    thread.join()
