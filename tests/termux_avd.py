"""Preflight a clean Termux app in a disposable Android emulator."""
import hashlib
import json
from pathlib import Path
import re
import selectors
import shlex
import subprocess
import sys
import time
from urllib.request import Request, urlopen
import uuid

PACKAGE = "com.termux"
APP = "/data/data/com.termux/files"
PREFIX = APP + "/usr"
ROOT = APP + "/home/dem-avd-" + uuid.uuid4().hex


def invoke(*args, data=None, timeout=45):
    p = subprocess.run(args, input=data, capture_output=True, timeout=timeout)
    if p.returncode:
        raise RuntimeError(p.stderr.decode(errors="replace")[-500:] or f"Salida {p.returncode}")
    return p.stdout


def app(*args, data=None):
    return invoke("adb", "shell", "-T", shlex.join(["run-as", PACKAGE, *args]), data=data).decode().strip()


def put(path, data):
    app("sh", "-c", "cat > " + shlex.quote(path), data=data)


def env():
    return ["env", f"HOME={ROOT}", f"PREFIX={PREFIX}", f"PATH={PREFIX}/bin:/system/bin",
            f"XDG_CONFIG_HOME={ROOT}/cfg", f"DEM_WORKSPACE={ROOT}/work", f"TMPDIR={ROOT}"]


def cli(bin_path, text):
    return app(*env(), bin_path, "-q", text)


def contains(text, *expected):
    assert "[failed]" not in text and all(x in text for x in expected), text


def library(bin_path):
    file = ROOT + "/Plan del vivero.txt"
    put(file, b"El guante de riego queda en el estante Jacinto.\n")
    cli(bin_path, ":biblioteca oficial no")
    contains(cli(bin_path, ":estudiar " + file), "Indexado")
    contains(cli(bin_path, "Busca en mi biblioteca guante, sin consultar internet."),
             "Plan del vivero.txt", "estante Jacinto")
    return "TXT citado desde otro proceso de la app Termux."


def gateway(bin_path):
    from contextlib import contextmanager

    @contextmanager
    def daemon():
        args = shlex.join([*env(), bin_path, "--daemon", "-w", "0"])
        command = shlex.join(["run-as", PACKAGE, "sh", "-c", 'printf "PID=%s\\n" "$$"; exec ' + args])
        proc = subprocess.Popen(["adb", "shell", "-T", command], stdout=subprocess.PIPE)
        data, forwarded = b"", None
        try:
            with selectors.DefaultSelector() as selector:
                selector.register(proc.stdout, selectors.EVENT_READ)
                end = time.monotonic() + 30
                while end > time.monotonic():
                    if not selector.select(end - time.monotonic()):
                        break
                    chunk = proc.stdout.read1(4096)
                    if not chunk:
                        break
                    data += chunk
                    match = re.search(rb"http://127\.0\.0\.1:(\d+)/#key=([a-zA-Z0-9]+)&", data)
                    if match:
                        port, token = [x.decode() for x in match.groups()]
                        forwarded = invoke("adb", "forward", "tcp:0", "tcp:" + port).decode().strip()
                        yield f"http://127.0.0.1:{forwarded}", token, f"127.0.0.1:{port}"
                        return
            raise RuntimeError("El Daemon no publicó el enlace.")
        finally:
            pid = re.search(rb"PID=(\d+)", data)
            if pid and proc.poll() is None:
                app("kill", "-KILL", pid[1].decode())
            proc.terminate()
            proc.wait(timeout=8)
            if forwarded:
                invoke("adb", "forward", "--remove", "tcp:" + forwarded)

    operation = dict(operation="avd-restart-receipt-1", title="Verificar el estante Olmo")
    def send(address, key, host):
        req = Request(address + "/api/gateway/v1/projects/principal/agenda/items",
                      json.dumps(operation).encode(),
                      {"Content-Type":"application/json", "Authorization":"Bearer " + key, "Host":host})
        with urlopen(req, timeout=15) as response:
            return json.load(response)["item"]

    with daemon() as (base, key, host):
        first = send(base, key, host)
    with daemon() as (base, key, host):
        assert send(base, key, host) == first
    agenda = cli(bin_path, ":tareas")
    assert agenda.count(operation["title"]) == 1, agenda
    return "Daemon interrumpido y reabierto; el reintento devolvió el mismo recibo y una sola tarea."


def update(current, previous, vocab):
    dest = ROOT + "/instalado"
    def install(binary, tag):
        folder = f"{ROOT}/{tag}"
        payload = folder + "/bin/android-arm64"
        payload = folder + "/bin/android-x86_64"
        app("mkdir", "-p", payload)
        installer = Path("install.sh").read_text()
        line = 'if [[ "$arch" = aarch64 || "$arch" = arm64 ]]; then package=android-arm64; fi'
        assert installer.count(line) == 1
        installer = installer.replace(line, 'if [[ "$arch" = x86_64 ]]; then package=android-x86_64; fi')
        put(folder + "/install.sh", installer.encode())
        put(folder + "/Cargo.toml", Path("Cargo.toml").read_bytes())
        put(payload + "/dem", binary.read_bytes())
        put(payload + "/dem-idioma.dmv", vocab.read_bytes())
        put(payload + "/SHA256SUMS", (hashlib.sha256(binary.read_bytes()).hexdigest() + "  dem\n").encode())
        app(*env(), "DEM_BIN_DIR=" + dest, PREFIX + "/bin/bash", folder + "/install.sh")
        assert app("sha256sum", dest + "/dem").split()[0] == hashlib.sha256(binary.read_bytes()).hexdigest()
    install(previous, "previo")
    contains(cli(dest + "/dem", "Crea una página Plano del puente | Tramo Norte conservado."), "guardada")
    install(current, "actual")
    contains(cli(dest + "/dem", "Lee la página Plano del puente"), "Tramo Norte conservado")
    listing = app("sh", "-c", "sha256sum " + shlex.quote(dest) + "/dem.bak-*")
    assert hashlib.sha256(previous.read_bytes()).hexdigest() in listing
    return "Instalación limpia y actualización con adaptador x86_64, contenido preservado y respaldo exacto."


def verify(current, previous, vocab, receipt):
    assert invoke("adb", "shell", "getprop", "ro.kernel.qemu").strip() == b"1"
    invoke("adb", "shell", "am", "start", "-n", f"{PACKAGE}/.app.TermuxActivity")
    deadline = time.monotonic() + 90
    while True:
        try:
            app("test", "-x", PREFIX + "/bin/bash")
            break
        except RuntimeError:
            if time.monotonic() >= deadline:
                raise
            time.sleep(2)
    app("mkdir", "-p", ROOT)
    report = {"entorno":"Termux en AVD Android completo", "pruebas":{}}
    try:
        path = ROOT + "/dem"
        put(path, current.read_bytes())
        app("chmod", "700", path)
        put(ROOT + "/dem-idioma.dmv", vocab.read_bytes())
        for key, fn in {
            "48":lambda:library(path),
            "51":lambda:gateway(path),
            "54":lambda:update(current,previous,vocab),
        }.items():
            try:
                report["pruebas"][key] = {"estado":"ok", "evidencia":fn()}
            except (OSError, RuntimeError, AssertionError, subprocess.TimeoutExpired) as err:
                report["pruebas"][key] = {"estado":"fallo", "evidencia":str(err)[-1200:]}
            print(key, report["pruebas"][key], flush=True)
    finally:
        app("rm", "-rf", ROOT)
    receipt.write_text(json.dumps(report,ensure_ascii=False,indent=2)+"\n")
    assert all(row["estado"] == "ok" for row in report["pruebas"].values())


if __name__ == "__main__":
    verify(*(Path(arg).resolve() for arg in sys.argv[1:]))
