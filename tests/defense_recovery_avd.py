"""Run defensive recovery on a disposable full Android emulator."""
import hashlib
import json
import os
from pathlib import Path
import re
import selectors
import shlex
import subprocess
import sqlite3
import tempfile
import sys
import uuid
from contextlib import contextmanager
from urllib.error import HTTPError
from urllib.request import Request, urlopen

remote = "/data/local/tmp/dem-recovery-" + uuid.uuid4().hex
workspace = remote + "/work"
projects = workspace + "/projects"


def adb(*args):
    return subprocess.check_output(["adb", *args], text=True, timeout=40).strip()


def shell(*args):
    return adb("shell", shlex.join(args))


def cli_plan(*args):
    return shlex.join([
        "env", f"HOME={remote}", f"XDG_CONFIG_HOME={remote}/cfg",
        f"DEM_WORKSPACE={workspace}", f"TMPDIR={remote}", f"{remote}/dem", *args,
    ])


def cli(query, project="principal", success=True):
    proc = subprocess.run(["adb", "shell", cli_plan("--project", project, "-q", query)],
                          capture_output=True, text=True, timeout=35)
    assert (proc.returncode == 0) == success, (query, proc.stdout, proc.stderr)
    return proc.stdout + proc.stderr


@contextmanager
def studio():
    proc = subprocess.Popen(["adb", "shell", 'printf "DEM_PID=%s\\n" "$$"; exec ' + cli_plan("--serve", "-w", "0")],
                            stdout=subprocess.PIPE)
    forwarded = None
    buffer = b""
    try:
        with selectors.DefaultSelector() as selector:
            selector.register(proc.stdout, selectors.EVENT_READ)
            for _ in range(12):
                if not selector.select(2):
                    continue
                data = os.read(proc.stdout.fileno(), 4096)
                if not data:
                    break
                buffer += data
                link = re.search(rb"http://127\.0\.0\.1:(\d+)/#key=([a-zA-Z0-9]+)&", buffer)
                if link:
                    port, key = [x.decode() for x in link.groups()]
                    forwarded = adb("forward", "tcp:0", f"tcp:{port}")
                    yield f"http://127.0.0.1:{forwarded}", key, f"127.0.0.1:{port}"
                    return
        raise RuntimeError("Studio no abrió en el emulador.")
    finally:
        pid = re.search(rb"DEM_PID=([0-9]+)", buffer)
        if pid and proc.poll() is None:
            subprocess.run(["adb", "shell", "kill", pid[1].decode()], capture_output=True, timeout=8)
        proc.terminate()
        proc.wait(timeout=8)
        if forwarded:
            adb("forward", "--remove", f"tcp:{forwarded}")


def info(base, key, host):
    request = Request(base + "/api/info", headers={"Authorization": "Bearer " + key, "Host": host})
    try:
        with urlopen(request, timeout=8) as res:
            return res.status
    except HTTPError as err:
        return err.code


def ticket(output):
    return re.search(r":approve (\w+)", output).group(1)


def verify(binary, vocab, receipt):
    assert adb("get-state") == "device"
    sdk = shell("getprop", "ro.build.version.sdk")
    assert sdk.isdecimal() and shell("getprop", "sys.boot_completed") == "1"
    assert shell("getprop", "ro.kernel.qemu") == "1"
    shell("mkdir", "-p", remote)
    try:
        adb("push", str(binary), f"{remote}/dem")
        adb("push", str(vocab), f"{remote}/dem-idioma.dmv")
        shell("chmod", "700", f"{remote}/dem")
        cli(":new Costa")
        cli(":remember El cuaderno de prueba se llama Bruma", "costa")
        cli("Crea una página Diario del faro | Llegaron tres bolsas.", "costa")
        shell("sh", "-c", f"printf sintético > {projects}/principal/notas.txt")
        proposed = ticket(cli(":css motivo #brand {color:gold}"))
        cli(f":approve {proposed}", "dem-studio")
        with tempfile.TemporaryDirectory() as tmp:
            db = str(Path(tmp) / "memory.db")
            adb("pull", projects + "/dem-studio/.presence/memory.db", db)
            with sqlite3.connect(db) as cx:
                version = json.loads(cx.execute("SELECT data FROM runs ORDER BY seq DESC LIMIT 1").fetchone()[0])["version"]
        assert version, "No se identificó la revisión preparada."
        cli(":activate " + str(version), "dem-studio")
        live = projects + "/.live.json"
        previous = shell("sha256sum", live).split()[0]
        pending = ticket(cli(":css pendiente #brand {color:plum}"))
        with studio() as (base, key, host):
            assert info(base, key, host) == 200
            cli(":proteger")
            assert info(base, key, host) == 423
        assert "En contención" in cli(":defensa")
        cli(":recuperar", success=False)
        assert shell("sha256sum", live).split()[0] == previous
        cli(":recuperar CONFIRMAR")
        assert shell("sh", "-c", f"test ! -e {live} && echo conservado") == "conservado"
        backups = shell("sh", "-c", f"sha256sum {projects}/.resguardo-*-live.json")
        assert previous in backups
        assert shell("cat", f"{projects}/principal/notas.txt") == "sintético"
        assert "Bruma" in cli(":memory", "costa")
        assert "Llegaron tres bolsas" in cli("Lee la página Diario del faro", "costa")
        cli(f":approve {pending}", "dem-studio", success=False)
        with studio() as (new_base, new_key, host):
            assert new_key != key and info(new_base, key, host) == 401
            assert info(new_base, new_key, host) == 200
        result = {"revision": "4f95515fedfc029a2c27a7f6a4043aed587aeef3", "android_api": int(sdk),
                  "abi": shell("getprop", "ro.product.cpu.abi"), "bionic_binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
                  "checks": ["containment", "stale_session_revoked", "stale_approval_revoked",
                             "backed_up_customization", "preserved_file_memory_workspace", "studio_reopened"]}
        receipt.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(result))
    finally:
        shell("rm", "-rf", remote)


if __name__ == "__main__":
    verify(*(Path(x).resolve() for x in sys.argv[1:]))
