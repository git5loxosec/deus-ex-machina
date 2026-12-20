"""Background delivery on the production polling interval (Linux, fake Termux clients)."""
import json, os, runpy, sqlite3, subprocess, tempfile, time
from pathlib import Path
from urllib.request import Request, urlopen
from collections import Counter

Lab = runpy.run_path(str(Path(__file__).with_name("android.py")))["Lab"]
short = os.getenv("DEM_SOAK_SHORT") == "1"
period = 1 if short else 60
with tempfile.TemporaryDirectory() as home:
    lab = Lab(home)
    lab.install()
    if not short:
        lab.env.pop("DEM_TEST_SHORT")
    for name in ("Faro", "Taller", "Silencio"):
        lab.run(":new " + name)
    projects = ("principal", "faro", "taller")
    for project in (*projects, "silencio"):
        if project != "silencio":
            lab.run(":android avisos si", project=project)
        for n in range(2):
            lab.run(f":aviso Mensaje privado {project} {n+1} | en 1 hora", project=project)
    now = int(time.time())
    first, second = now + 3, now + period + 4
    for project in (*projects, "silencio"):
        path = Path(home) / "work/projects" / project / ".presence/memory.db"
        with sqlite3.connect(path) as db:
            board = json.loads(db.execute("SELECT value FROM prefs WHERE key='agenda'").fetchone()[0])
            assert len(board["items"]) == 2
            for item, due in zip(board["items"], (first, second)):
                item["due"] = due
            db.execute("UPDATE prefs SET value=? WHERE key='agenda'", (json.dumps(board),))
    assert not lab.calls("notification")
    def launch():
        base, token = lab.start(daemon=True).split("/#key=")
        def call(route, data=None):
            req = Request(base + "/api/" + route,
                headers={"Authorization":"Bearer " + token.split("&")[0], "Content-Type":"application/json"},
                data=None if data is None else json.dumps(data).encode())
            with urlopen(req, timeout=8) as response:
                return json.load(response)
        return call

    def await_count(count, limit):
        end = time.monotonic() + limit
        while time.monotonic() < end:
            rows = lab.calls("notification")
            if len(rows) >= count:
                assert len(rows) == count, rows
                return
            time.sleep(.1 if short else .5)
        raise AssertionError(("Avisos no entregados", len(lab.calls("notification")), count))

    started = time.monotonic()
    call = launch()
    try:
        await_count(3, period + 12)
        print(f"Primera ola: 3 avisos en {time.monotonic()-started:.1f} s", flush=True)
        await_count(6, period + 12)
        print(f"Segunda ola: 6 avisos acumulados en {time.monotonic()-started:.1f} s", flush=True)
        rows = lab.calls("notification")
        ids = [row[row.index("--id")+1] for row in rows]
        assert len(set(ids)) == 6
        assert all("Mensaje privado" not in str(row) for row in rows)
        for project in projects:
            cutoff = time.monotonic() + 8
            while True:
                result = call("gateway/v1/projects/" + project + "/capabilities")
                if result["android"]["notification_receipts"] == 2:
                    break
                assert time.monotonic() < cutoff, result["android"]
                time.sleep(.05)
            assert result["android"]["pending_or_unconfirmed"] == 0
            assert result["proactivity"]["total"] == 2
        quiet = call("gateway/v1/projects/silencio/capabilities")
        assert quiet["android"]["notification_receipts"] == 0
        assert quiet["proactivity"]["total"] == 2
        call("projects/faro/android", {"op":"dismiss", "task":1})
        assert len(lab.calls("notification-remove")) == 1
        assert call("gateway/v1/projects/faro/capabilities")["android"]["notification_receipts"] == 1
        assert call("gateway/v1/projects/taller/capabilities")["android"]["notification_receipts"] == 2
        if Path(f"/proc/{lab.proc.pid}/status").exists():
            status = Path(f"/proc/{lab.proc.pid}/status").read_text().splitlines()
            print(next(s for s in status if s.startswith("VmRSS:")), flush=True)
    finally:
        lab.stop()
    call = launch()
    try:
        time.sleep(2 if short else 3)
        assert len(lab.calls("notification")) == 6
        assert len(lab.calls("notification-remove")) == 1
        assert call("gateway/v1/projects/faro/capabilities")["android"]["notification_receipts"] == 1
        assert call("gateway/v1/projects/principal/capabilities")["android"]["notification_receipts"] == 2
        print("OK · 6 avisos, 3 proyectos, 1 proyecto sin avisos, retiro aislado, reinicio sin duplicados",flush=True)
    finally:
        lab.stop()
