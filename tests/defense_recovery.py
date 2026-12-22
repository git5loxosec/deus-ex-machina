"""Reabre Studio después de una contención local, con proyectos sintéticos."""
import json
import re
import sqlite3
import subprocess
import tempfile
from contextlib import contextmanager
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen

from conversation import BIN, last, settings


@contextmanager
def studio(env):
    app = subprocess.Popen(
        [BIN, "--serve", "-w", "0"], env=env, stdout=subprocess.PIPE, text=True
    )
    try:
        for _ in range(3):
            link = app.stdout.readline().strip()
        base, auth = link.split("/#key=")
        yield base, auth.split("&")[0]
    finally:
        app.terminate()
        app.wait(timeout=6)


def info(base, key):
    req = Request(base + "/api/info", headers={"Authorization": "Bearer " + key})
    try:
        with urlopen(req, timeout=10) as res:
            return res.status, json.load(res)
    except HTTPError as exc:
        return exc.code, json.load(exc)


def run(tmp):
    env = settings(tmp)
    root = Path(env["DEM_WORKSPACE"]) / "projects"

    def cli(text, project="principal", success=True):
        p = subprocess.run(
            [BIN, "--project", project, "-q", text],
            cwd=tmp, env=env, text=True, capture_output=True, timeout=30,
        )
        assert (p.returncode == 0) == success, (text, p.stdout, p.stderr)
        return p.stdout + p.stderr

    cli(":new Costa")
    cli(":remember El cuaderno del faro se llama Bruma", "costa")
    cli("Crea una página Diario del faro | Llegaron tres bolsas.", "costa")
    principal_file = root / "principal" / "notas-locales.txt"
    principal_file.write_bytes(b"Usuario original\n")
    css = cli(":css motivo #brand {color:gold}")
    ticket = re.search(r":approve (\w+)", css).group(1)
    cli(":approve " + ticket, "dem-studio")
    cli(":activate " + str(last(root / "dem-studio")["version"]), "dem-studio")
    live = root / ".live.json"
    custom = live.read_bytes()
    pending = re.search(r":approve (\w+)", cli(":css motivo #brand {color:plum}")).group(1)

    with studio(env) as (base, key):
        assert info(base, key)[0] == 200
        cli(":proteger")
        assert info(base, key)[0] == 423
    # All following CLI commands run in new OS processes.
    assert "En contención" in cli(":defensa")
    cli(":recuperar", success=False)
    assert "En contención" in cli(":defensa")
    assert live.read_bytes() == custom
    cli(":recuperar CONFIRMAR")
    assert not live.exists()
    assert any(p.read_bytes() == custom for p in root.glob(".resguardo-*-live.json"))
    assert principal_file.read_bytes() == b"Usuario original\n"
    assert "Bruma" in cli(":memory", "costa")
    db_path = root / "costa" / ".presence" / "memory.db"
    with sqlite3.connect(f"file:{db_path}?mode=ro", uri=True) as db:
        assert db.execute("SELECT title,body,revision FROM workspace_pages").fetchall() == [
            ("Diario del faro", "Llegaron tres bolsas.", 1)
        ]
    cli(":approve " + pending, "dem-studio", success=False)
    with studio(env) as (new_base, new_key):
        assert new_key != key and info(new_base, key)[0] == 401
        assert info(new_base, new_key)[0] == 200
        with urlopen(new_base, timeout=10) as res:
            html = res.read().decode()
        assert "Sesión protegida" not in html and "Deus Ex Machina" in html
    print("OK · recuperación aislada, datos preservados y autorizaciones anteriores retiradas")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as home:
        run(home)
