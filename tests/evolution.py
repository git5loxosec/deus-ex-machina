"""Evaluación persistente y acotada de DEM; fixtures sintéticos conocidos."""
import json
import os
import sqlite3
import subprocess
import tempfile
from pathlib import Path

BIN = Path(os.getenv("DEM_TEST_BIN", "target/debug/deus-ex-machina")).resolve()

with tempfile.TemporaryDirectory() as home:
    env = dict(os.environ, HOME=home, XDG_CONFIG_HOME=home + "/cfg",
               DEM_WORKSPACE=home + "/work", NO_PROXY="127.0.0.1")
    for provider in ("OPENAI", "GEMINI", "DEEPSEEK", "MIMO"):
        env.pop(provider + "_API_KEY", None)
    cfg = Path(home) / "cfg/dem/config.toml"
    cfg.parent.mkdir(parents=True)
    cfg.write_text("[providers]\n")

    def cli(query, project="principal", success=True):
        result = subprocess.run([BIN, "--project", project, "-q", query], env=env,
                                text=True, capture_output=True, timeout=15)
        assert (result.returncode == 0) == success, (query, result.stderr)
        return json.loads(result.stdout) if success else None

    assert cli(":evolucion")["eligible"] == 0
    cli(":evolucion comparar", success=False)
    db = Path(env["DEM_WORKSPACE"]) / "projects/principal/.presence/memory.db"

    def seed(name, prompt, status, proved=False, elapsed=100, context=1000,
             model="local", evidence="", needs_review=False):
        r = {"id": name, "prompt": prompt, "status": status, "mode": "fallback",
             "provider": model, "elapsed_ms": elapsed, "context_chars": context,
             "rounds": 2, "evidence": evidence,
             "objective": {"needs_review": needs_review}, "steps": [{"tool": "check", "state": "done",
             "label": "Comprobación", "output": "correcto"}] if proved else []}
        with sqlite3.connect(db) as connection:
            connection.execute("INSERT INTO runs(id,data,todo) VALUES(?,?,NULL)",
                               (name, json.dumps(r)))

    seed("base-a", "Tarea Alfa", "done", True, 100, 1000)
    seed("base-b", "Tarea Beta", "done", True)
    seed("base-c", "Tarea Gamma", "failed")
    seed("base-d", "Tarea Delta", "done")
    seed("base-private", ":run instrucción", "done", True)
    seed("base-partial", "Otra revisión", "done", True, evidence="Resultado parcial")
    seed("base-review", "Revisión pendiente", "done", True, needs_review=True)
    with sqlite3.connect(db) as connection:
        connection.execute("INSERT INTO prefs VALUES(?,?)", ("evolution_baseline_v1", "{}"))
    cli(":evolucion comparar", success=False)
    base = cli(":evolucion base")
    assert base["eligible"] == 6 and base["verified"] == 2, base
    assert base["failed"] == 1 and base["partial"] == 1 and base["unverified"] == 2
    assert cli(":evolucion comparar")["status"] == "insufficient"
    with sqlite3.connect(db) as connection:
        saved = connection.execute("SELECT value FROM prefs WHERE key='evolution_baseline_v2'").fetchone()[0]
        assert "Tarea Alfa" not in saved and "instrucción" not in saved
        assert connection.execute("SELECT value FROM prefs WHERE key='evolution_baseline_v1'").fetchone()[0] == "{}"

    seed("new-a", "Tarea Alfa", "done", True, 80, 700)
    seed("new-b", "Tarea Beta", "failed")
    seed("new-c", "Tarea Gamma", "done", True)
    seed("new-d", "Tarea Delta", "done", True, model="different")
    seed("new-e", "Otra tarea", "done", True)
    result = cli(":evolucion comparar")
    assert result["status"] == "regression", result
    assert result["v40_review"]=="reject" and result["automatic_apply"] is False
    assert (result["matched"], result["improved"], result["regressed"]) == (3, 1, 1), result
    assert result["performance_pairs"] == 1
    assert result["elapsed_ms"] == {"baseline": 100, "candidate": 80}
    assert result["context_chars"] == {"baseline": 1000, "candidate": 700}
    assert cli(":evolucion", "dem-studio")["eligible"] == 0
    cli(":evolucion comparar", "dem-studio", success=False)
    print("OK · Evolution: persistencia, coincidencias exactas, regresiones, métricas e aislamiento")

    assert result["v41_review"]=="reject" and not result["automatic_apply"]
    with sqlite3.connect(db) as c:
        c.execute('DELETE FROM runs')
    for i in range(3):
        seed('cal'+str(i),'Demostración '+str(i),'done',True,300)
    assert cli(':evolucion base')['verified']==3
    for i in range(3):
        seed('risk'+str(i),'Demostración '+str(i),'done',True,550 if i==1 else 120)
    check=cli(':evolucion comparar')
    assert check['v41_review']=='review_latency' and not check['automatic_apply'],check
    assert check['latency_pairs']['crossed_500']==1
    for i in range(3):
        seed('faster'+str(i),'Demostración '+str(i),'done',True,160)
    check=cli(':evolucion comparar')
    assert check['v41_review']=='review' and not check['automatic_apply'],check
    print('OK V41 · rechazo, revisión de latencia y control de promoción')
