"""Orquestación acotada: dependencias, verificación, aprobación y Gateway."""
import json
import os
import re
import subprocess
import tempfile
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen

BIN = Path(os.getenv("DEM_TEST_BIN", "target/debug/deus-ex-machina")).resolve()

with tempfile.TemporaryDirectory() as home:
    env = dict(os.environ, HOME=home, XDG_CONFIG_HOME=home + "/cfg",
               DEM_WORKSPACE=home + "/work", NO_PROXY="127.0.0.1")
    for provider in ("OPENAI", "GEMINI", "DEEPSEEK", "MIMO"):
        env.pop(provider + "_API_KEY", None)
    cfg = Path(home) / "cfg/dem/config.toml"
    cfg.parent.mkdir(parents=True)
    cfg.write_text("[providers]\n")

    def cli(query, success=True):
        result = subprocess.run([BIN, "-q", query], env=env, text=True,
                                capture_output=True, timeout=20)
        assert (result.returncode == 0) == success, (query, result.stderr)
        return result.stdout

    cli(":plan Lote | Crea el archivo a.txt con el texto Alfa | Crea el archivo b.txt con el texto Beta")
    cli(":plan Lote | Crea el archivo c.txt con el texto Gamma | Crea el archivo d.txt con el texto Delta")
    project = Path(env["DEM_WORKSPACE"]) / "projects/principal"
    for path, value in (("a.txt", "Alfa"), ("b.txt", "Beta"), ("d.txt", "Delta")):
        (project / path).write_text(value)

    limited = json.loads(cli(":orquestar 1 1"))
    assert limited["status"] == "limit" and limited["next"] == 2, limited
    assert limited["completed"] == [1] and len(limited["steps"]) == 1
    assert limited["steps"][0]["specialist"] == "generalist_local"
    complete = json.loads(cli(":orquestar 1"))
    assert complete["status"] == "complete" and complete["completed"] == [1, 2]
    assert [r["task"] for r in complete["steps"]] == [2]
    assert (project / "a.txt").read_text() == "Alfa"
    again = json.loads(cli(":orquestar 1"))
    assert again["steps"] == [] and again["completed"] == [1, 2]
    assert not (project / "c.txt").exists()

    (project / "a.txt").write_text("Modificado")
    stale = json.loads(cli(":orquestar 1"))
    assert stale["status"] == "stale" and stale["next"] == 1 and stale["steps"] == []
    cli(":orquestar 2", success=False)
    cli(":orquestar 1 9", success=False)

    waiting = json.loads(cli(":orquestar 3"))
    assert waiting["status"] == "approval" and waiting["next"] == 3, waiting
    assert len(waiting["steps"]) == 1 and not waiting["steps"][0]["verified"]
    assert not (project / "c.txt").exists()
    ticket = re.search(r":approve (\w+)", cli(":pending"))[1]
    cli(":approve " + ticket)
    assert (project / "c.txt").read_text() == "Gamma"

    cli(":plan Energía | Crea el archivo e.txt con el texto E | Crea el archivo f.txt con el texto F")
    cli(":energia 5 cargando")
    charge = json.loads(cli(":orquestar 5"))
    assert charge["status"] == "charge_check_required" and charge["steps"] == [], charge
    assert not (project / "e.txt").exists()

    app = subprocess.Popen([BIN, "--serve", "-w", "0"], env=env,
                           stdout=subprocess.PIPE, text=True)
    try:
        for _ in range(3):
            line = app.stdout.readline().strip()
        match = re.fullmatch(r"(http://127\.0\.0\.1:\d+)/#key=(\w+)&project=principal", line)
        assert match, "No se obtuvo enlace local"
        base, token = match.groups()
        path = base + "/api/gateway/v1/projects/principal/orchestrate"
        payload = json.dumps({"root": 3, "limit": 4}).encode()

        def api(auth=True):
            headers = {"Content-Type": "application/json"}
            if auth:
                headers["Authorization"] = "Bearer " + token
            return urlopen(Request(path, data=payload, headers=headers), timeout=15)

        try:
            api(False)
            raise AssertionError("Gateway aceptó una petición no autorizada")
        except HTTPError as error:
            assert error.code == 401
        with api() as response:
            result = json.load(response)
        assert result["status"] == "complete" and result["completed"] == [3, 4], result
        assert [r["task"] for r in result["steps"]] == [4]
    finally:
        app.terminate()
        app.wait(timeout=8)
    print("OK · límites, planes aislados, verificación, reanudación, aprobación y Gateway")
