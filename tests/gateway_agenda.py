"""Typed Agenda retries stay idempotent after a local Daemon restart."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import fcntl
import http.client
import json
import os
import re
import selectors
import sqlite3
import subprocess
import tempfile
import threading
import time
from pathlib import Path
from urllib.error import HTTPError
from urllib.parse import urlsplit
from urllib.request import Request, urlopen

BIN = Path(os.getenv("DEM_TEST_BIN", "target/debug/deus-ex-machina")).resolve()
ENDPOINT = "/api/gateway/v1/projects/principal/agenda/items"


def stop(proc):
    proc.kill()
    proc.communicate(timeout=12)


def launch(env):
    proc = subprocess.Popen([BIN, "--daemon", "-w", "0"], env=env, stdout=subprocess.PIPE)
    try:
        with selectors.DefaultSelector() as selector:
            selector.register(proc.stdout, selectors.EVENT_READ)
            output = b""
            deadline = time.monotonic() + 15
            while selector.select(max(0, deadline - time.monotonic())):
                data = os.read(proc.stdout.fileno(), 4096)
                if not data:
                    break
                output += data
                found = re.search(rb"(http://127\.0\.0\.1:\d+)/#key=(\w+)&project=principal\n", output)
                if found:
                    return proc, found[1].decode(), found[2].decode()
        raise AssertionError("No se obtuvo el enlace local")
    except BaseException:
        stop(proc)
        raise


with tempfile.TemporaryDirectory() as folder:
    home = Path(folder)
    cfg = home / "cfg/dem/config.toml"
    cfg.parent.mkdir(parents=True)
    cfg.write_text("[providers]\n")
    env = {k: os.environ[k] for k in ("PATH", "LANG", "LD_LIBRARY_PATH") if k in os.environ}
    env.update(HOME=folder, XDG_CONFIG_HOME=str(home / "cfg"),
               DEM_WORKSPACE=str(home / "work"), TMPDIR=folder, NO_PROXY="127.0.0.1")
    dbfile = home / "work/projects/principal/.presence/memory.db"
    operation = dict(operation="test-agenda-operation-1", title="Revisar el faro sintético")

    def request(payload, status=200, auth=True):
        headers = {"Content-Type": "application/json"}
        if auth:
            headers["Authorization"] = "Bearer " + key
        try:
            with urlopen(Request(base + ENDPOINT, json.dumps(payload).encode(), headers), timeout=15) as response:
                assert response.status == status, response.status
                return json.load(response)
        except HTTPError as e:
            assert e.code == status, (e.code, e.read())

    def tasks():
        if not dbfile.exists():
            return []
        with closing(sqlite3.connect(dbfile.as_uri() + "?mode=ro", uri=True)) as db:
            # A cold project creates its schema with the first request.
            if not db.execute("SELECT 1 FROM sqlite_master WHERE type='table' AND name='prefs'").fetchone():
                return []
            row = db.execute("SELECT value FROM prefs WHERE key='agenda'").fetchone()
            return [] if not row else json.loads(row[0])["items"]

    proc, base, key = launch(env)
    try:
        request(operation, 401, auth=False)
        request(dict(operation, reminder=True), 422)
        assert tasks() == []
        # Send but never consume the response. Kill only once the write is observed.
        addr = urlsplit(base)
        wire = http.client.HTTPConnection(addr.hostname, addr.port, timeout=10)
        try:
            wire.request("POST", ENDPOINT, json.dumps(operation).encode(),
                         {"Content-Type": "application/json", "Authorization": "Bearer " + key})
            deadline = time.monotonic() + 10
            while not (saved := tasks()):
                assert time.monotonic() < deadline, "No se guardó la tarea"
                time.sleep(.03)
            assert len(saved) == 1 and saved[0]["title"] == operation["title"]
            original = saved[0]["id"]
        finally:
            wire.close()
    finally:
        stop(proc)

    proc, base, key = launch(env)
    try:
        assert request(operation)["item"] == original
        request(dict(operation, title="Otro título"), 409)
        assert len(tasks()) == 1
        second = dict(operation, operation="test-agenda-operation-2")
        with (dbfile.parent / "writer").open("a") as held:
            fcntl.flock(held, fcntl.LOCK_EX | fcntl.LOCK_NB)
            assert request(operation)["item"] == original
            request(dict(operation, title="Otro título"), 409)
            request(second, 400)
            assert len(tasks()) == 1

        # Simulate multiple clients sending the same new operation together.
        ready = threading.Barrier(6)

        def retry(_):
            ready.wait(timeout=10)
            return request(second)["item"]

        with ThreadPoolExecutor(max_workers=6) as clients:
            receipts = list(clients.map(retry, range(6)))
        other = receipts[0]
        assert receipts == [other] * 6, receipts
        assert other != original
        assert [t["id"] for t in tasks()] == [original, other]
        # Inject a local failure at the receipt INSERT, after Agenda was updated
        # in the transaction. Neither should persist if the receipt write fails.
        broken = dict(operation, operation="test-agenda-operation-3")
        with sqlite3.connect(dbfile) as db:
            db.execute("""CREATE TRIGGER fixture_reject_receipt BEFORE INSERT ON prefs
                          WHEN NEW.key = 'agenda:add:test-agenda-operation-3'
                          BEGIN SELECT RAISE(ABORT, 'fixture'); END""")
        request(broken, 400)
        assert [t["id"] for t in tasks()] == [original, other]
        with sqlite3.connect(dbfile) as db:
            db.execute("DROP TRIGGER fixture_reject_receipt")
        third = request(broken)["item"]
        assert [t["id"] for t in tasks()] == [original, other, third]
    finally:
        stop(proc)
print("OK · Agenda Gateway, recibos durante escritura y seis envíos simultáneos sin duplicados tras reinicio")
