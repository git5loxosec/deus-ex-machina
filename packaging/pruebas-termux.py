#!/usr/bin/env python3
"""Pruebas privadas de un único ZIP DEM. No instala ni pide cuentas."""
import argparse
from hashlib import file_digest
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
from time import monotonic
from urllib.parse import urlsplit


def command(argv, root, env=None, timeout=35):
    return subprocess.run(argv, cwd=root, env=env, text=True, capture_output=True,
                          check=True, timeout=timeout)


def manifest(root):
    files = {}
    for line in (root / "SHA256SUMS.txt").read_text(encoding="utf-8").splitlines():
        m = re.fullmatch(r"([a-f0-9]{64}) [ *](.+)", line)
        if not m:
            raise ValueError("Línea de integridad inválida.")
        digest, filename = m.groups()
        rel = Path(filename)
        name = rel.as_posix()
        if rel.is_absolute() or ".." in rel.parts or name in files:
            raise ValueError("Nombre de archivo inválido en la lista de integridad.")
        path = root / rel
        if not path.is_file() or path.resolve() != path or root not in path.parents:
            raise ValueError("Falta un archivo regular del ensayo.")
        with path.open("rb") as stream:
            actual = file_digest(stream, "sha256").hexdigest()
        if actual != digest:
            raise ValueError(f"Integridad incorrecta: {filename}")
        files[name] = digest
    required = ("README.md", "pruebas-termux.py", "bin/android-arm64/dem",
                "bin/android-arm64/dem-idioma.dmv")
    if any(name not in files for name in required):
        raise ValueError("No es un ensayo con pruebas del mismo binario.")
    match = re.search(r"^Revisión: ([a-f0-9]{40})\.", (root / "README.md").read_text(), re.M)
    if not match:
        raise ValueError("No puedo identificar la revisión del ensayo.")
    return match[1], files["bin/android-arm64/dem"], files["bin/android-arm64/dem-idioma.dmv"]


def state(report):
    print("Revisión:", report["revision"])
    for check, value in report["pruebas"].items():
        print(f"{value:18} {check}")


def physical(root, app, report):
    prefix = Path(os.environ.get("PREFIX", ""))
    if os.uname().machine not in ("aarch64", "arm64") or not (prefix / "bin/pkg").is_file():
        raise ValueError("Para pruebas físicas abre el ZIP desde Termux en Android ARM64.")
    home = Path.home().resolve()
    if home not in root.parents:
        raise ValueError("Extrae el ZIP bajo la carpeta personal de Termux, fuera de Descargas.")
    with tempfile.TemporaryDirectory(prefix="dem-pruebas-") as tmp:
        work = Path(tmp)
        cfg = work / "config/dem"
        cfg.mkdir(parents=True)
        (cfg / "config.toml").write_text("[providers]\n", encoding="utf-8")
        env = {k: os.environ[k] for k in ("PATH", "PREFIX", "LANG", "TERM", "TZ", "ANDROID_ROOT", "ANDROID_DATA")
               if k in os.environ}
        env.update(HOME=tmp, XDG_CONFIG_HOME=str(cfg.parent), DEM_WORKSPACE=str(work / "proyectos"),
                   TMPDIR=tmp, NO_PROXY="127.0.0.1")
        def query(text):
            return command([str(app), "-q", text], work, env).stdout

        report["pruebas"]["ejecución del binario ARM64"] = "falló"
        report["version"] = command([str(app), "--version"], work, env).stdout.strip()
        report["pruebas"]["ejecución del binario ARM64"] = "pasó"

        report["pruebas"]["memoria tras reinicio entre procesos"] = "falló"
        query("Recuerda que el marcador de la caja Mirador es FIGURA671.")
        data = query("¿Cuál es el marcador de la caja Mirador que guardaste?")
        if "FIGURA671" not in data or "guardado en este proyecto" not in data:
            raise ValueError("El dato sintético no se recuperó en otro proceso.")
        report["pruebas"]["memoria tras reinicio entre procesos"] = "pasó"

        if shutil.which("termux-battery-status", path=env.get("PATH")):
            try:
                battery = query(":batería")
                report["pruebas"]["Termux:API, lectura de batería"] = (
                    "pasó" if re.search(r"(?:100|[0-9]{1,2})\s*%", battery) else "sin evidencia"
                )
            except (subprocess.SubprocessError, OSError):
                report["pruebas"]["Termux:API, lectura de batería"] = "falló"

        if not sys.stdin.isatty() or input("¿Abrir Studio para observar el ensayo? [s/N] ").strip().lower() != "s":
            return
        process = subprocess.Popen([str(app), "--serve", "-w", "0"], cwd=work, env=env,
                                   stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        try:
            # Only accept the loopback address emitted by the current test
            # process; never write its access fragment into the report.
            assert process.stdout
            from selectors import DefaultSelector, EVENT_READ
            url = ""
            pending = b""
            end = monotonic() + 15
            with DefaultSelector() as sel:
                sel.register(process.stdout, EVENT_READ)
                while not url and end > monotonic() and len(pending) < 16384:
                    if not sel.select(max(0, end - monotonic())):
                        break
                    part = os.read(process.stdout.fileno(), 4096)
                    if not part:
                        break
                    pending += part
                    *lines, pending = pending.split(b"\n")
                    for line in lines:
                        direction = line.decode(errors="replace").strip()
                        if not direction.startswith("http://"):
                            continue
                        parsed = urlsplit(direction)
                        if parsed.scheme == "http" and parsed.hostname == "127.0.0.1" and parsed.port:
                            url = direction
                            break
            if not url:
                raise ValueError("Studio no produjo un enlace local.")
            print("Abre este enlace local en tu navegador:", url)
            print("Observa solo el proyecto de ensayo. No conectes cuentas ni introduzcas claves.")
            for name, prompt in (
                ("Studio abre", "¿Abrió Studio y se ve el chat?"),
                ("paleta de Studio", "¿Pudiste cambiar a cian y violeta y se ven ambos después de recargar?"),
                ("botón claro/oscuro", "¿Viste funcionar un botón generado para alternar claro/oscuro?"),
                ("aviso real", "¿Viste llegar al sistema una notificación del aviso de prueba?"),
                ("dictado y voz", "¿Pudiste comprobar el dictado y oír la respuesta de voz?"),
            ):
                answer = input(prompt + " [s=Sí / n=No / Enter=No comprobado] ").strip().lower()
                report["pruebas"][name] = {"s":"observado", "n":"no observado"}.get(answer, "pendiente")
        finally:
            process.terminate()
            try:
                process.wait(5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(5)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--verificar", action="store_true", help="solo comprueba integridad; no ejecuta DEM")
    args = p.parse_args()
    os.umask(0o077)
    root = Path(__file__).resolve().parent
    try:
        revision, binary, vocab = manifest(root)
    except (OSError, ValueError) as err:
        print(str(err), file=sys.stderr)
        return 1
    report = {"revision": revision, "binario_sha256": binary, "vocabulario_sha256": vocab,
              "solo_integridad": args.verificar, "pruebas": {"integridad del ZIP extraído":"pasó"}}
    if args.verificar:
        state(report)
        return 0
    report["pruebas"].update({name: "pendiente" for name in (
        "ejecución del binario ARM64", "memoria tras reinicio entre procesos",
        "Termux:API, lectura de batería", "Studio abre", "paleta de Studio", "botón claro/oscuro",
        "aviso real", "dictado y voz", "Gateway y Daemon", "Biblioteca y plugins",
        "instalación y actualización real")})
    failed = False
    try:
        physical(root, root / "bin/android-arm64/dem", report)
    except (OSError, ValueError, subprocess.SubprocessError) as err:
        # Do not write shell output, a Studio access link, or real project data to the report.
        print("No se completó una prueba:", str(err) if isinstance(err, ValueError) else type(err).__name__,
              file=sys.stderr)
        failed = True
    state(report)
    with tempfile.NamedTemporaryFile(prefix="pruebas-dem-", suffix=".json", dir=root,
                                     delete=False, mode="w", encoding="utf-8") as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        print("Informe local:", Path(output.name).name)
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
