"""Gateway local y Daemon supervisado, sin modelos remotos."""
import json
import os
import re
import subprocess
import tempfile
import time
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen

BIN = Path(os.getenv("DEM_TEST_BIN", "target/debug/deus-ex-machina")).resolve()

with tempfile.TemporaryDirectory() as home:
    env = dict(os.environ, HOME=home, XDG_CONFIG_HOME=home + "/cfg",
               DEM_WORKSPACE=home + "/work", NO_PROXY="127.0.0.1")
    for key in ("OPENAI", "GEMINI", "DEEPSEEK", "MIMO"):
        env.pop(key + "_API_KEY", None)
    cfg = Path(home) / "cfg/dem/config.toml"
    cfg.parent.mkdir(parents=True)
    cfg.write_text("[providers]\n")

    def status():
        return json.loads(subprocess.check_output(
            [BIN, "--daemon-status"], env=env, text=True, timeout=8))

    assert status()["status"] == "inactive"

    def launch():
        p = subprocess.Popen([BIN, "--daemon", "-w", "0"], env=env,
                             stdout=subprocess.PIPE, text=True)
        try:
            for _ in range(3):
                line = p.stdout.readline().strip()
            match = re.fullmatch(r"(http://127\.0\.0\.1:\d+)/#key=(\w+)&project=principal", line)
            assert match, "No se obtuvo enlace local"
            return p, match.group(1), match.group(2)
        except BaseException:
            p.kill()
            p.wait(timeout=8)
            raise

    proc, base, token = launch()
    try:
        daemon = status()
        assert daemon["status"] == "running" and daemon["pid"] == proc.pid
        assert str(daemon["port"]) == base.rsplit(":", 1)[1]
        assert token not in json.dumps(daemon)
        duplicate = subprocess.run([BIN, "--daemon", "-w", "0"], env=env,
                                   capture_output=True, text=True, timeout=8)
        assert duplicate.returncode != 0

        def call(path, body=None, auth=True, origin=None, expected=200, gateway=True):
            headers = {"Content-Type": "application/json"}
            if auth:
                headers["Authorization"] = "Bearer " + token
            if origin:
                headers["Origin"] = origin
            data = None if body is None else json.dumps(body).encode()
            request = Request(base + ("/api/gateway/v1" if gateway else "/api") + path, data=data, headers=headers)
            try:
                with urlopen(request, timeout=8) as response:
                    assert response.status == expected, response.status
                    return json.load(response)
            except HTTPError as error:
                assert error.code == expected, error.code
                return {}

        call("/status", auth=False, expected=401)
        call("/status", origin="https://invalid.example", expected=401)
        assert call("/status")["daemon"]["status"] == "running"
        prefix = "/projects/principal"
        assert call(prefix + "/vision")["status"] == "unobserved"
        report = {"project":"principal","client":"vision-test","page":"presence","width":360,
                  "height":800,"visible":["send"],"selected":None,"event":"","results":[],
                  "measured":{},"painted":0,
                  "layout_proof":{"document_width":420,"controls":{"send":False}}}
        call("/live/report", report, gateway=False)
        vision = call(prefix + "/vision?client=vision-test")
        assert vision["status"] == "findings" and vision["source"] == "browser_receipt", vision
        assert vision["layout"]["horizontal_overflow"] and vision["layout"]["outside_viewport"] == ["send"]
        assert call("/projects/dem-studio/vision")["status"] == "unobserved"
        assert call(prefix + "/vision?client=other-tab")["status"] == "unobserved"
        call(prefix + "/vision", auth=False, expected=401)
        cap = call(prefix + "/capabilities")
        assert cap["defense"]["integrity_checked"] and not cap["defense"]["contained"], cap
        assert "clients" in cap["android"] and "notification_receipts" in cap["android"]
        report["painted"] = 999
        call("/live/report", report, gateway=False)
        assert call(prefix + "/vision")["status"] == "stale"
        report["layout_proof"]["controls"]["unknown"] = True
        call("/live/report", report, gateway=False, expected=400)
        run = call(prefix + "/query", {"query": ":run printf GATEWAY_SENTINEL"}, expected=202)["run"]
        for _ in range(100):
            result = call(prefix + "/runs/" + run)
            if result["status"] == "pending":
                break
            assert result["status"] not in ("failed", "done", "stopped"), result
            time.sleep(.05)
        assert result["requires_approval"] and result["run"] == run, result
        assert "ticket" not in result
        call("/projects/dem-studio/runs/" + run, expected=400)
        call(prefix + "/query", {"query": "segunda tarea"}, expected=400)
        proc.terminate()
        proc.wait(timeout=10)
        assert proc.returncode == 0
        assert status()["status"] == "stopped"
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait(timeout=8)

    proc, base, token = launch()
    try:
        pending = call(prefix + "/runs/" + run)
        assert pending["status"] == "pending" and pending["requires_approval"], pending
    finally:
        proc.kill()
        proc.wait(timeout=8)
    assert status()["status"] == "interrupted"
    proc, _, _ = launch()
    try:
        assert status()["pid"] == proc.pid
        proc.terminate()
        proc.wait(timeout=10)
        assert status()["status"] == "stopped"
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait(timeout=8)
    print("OK · Gateway local, autorización, aislamiento y recuperación de Daemon")
