#!/usr/bin/env python3
"""Local HCE model lifecycle. Online setup is explicit; run never downloads."""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import socket
import signal
import subprocess as sp
import sys
import tarfile
import tempfile
import time
import urllib.request

ROOT = Path(os.environ.get("DEM_HCE_HOME", Path.home()/".local/share/dem-hce"))
MODEL = "qwen2.5-coder-1.5b"
QWEN = ("https://huggingface.co/Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF/resolve/main/qwen2.5-coder-1.5b-instruct-q4_k_m.gguf",
        "cc324af070c2ecbfd324a30884d2f951a7ff756aba85cb811a6ec436933bb046", 1220000000)
QWEN3 = ("https://huggingface.co/ggml-org/Qwen3-1.7B-GGUF/resolve/main/Qwen3-1.7B-Q4_K_M.gguf",
         "d2387ca2dbfee2ffabce7120d3770dadca0b293052bc2f0e138fdc940d9bc7b5", 1400000000)
QWEN4 = ("https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/bc640142c66e1fdd12af0bd68f40445458f3869b/Qwen3-4B-Q4_K_M.gguf",
         "7485fe6f11af29433bc51cab58009521f205840f5b4ae3a32fa7f92e8534fdf5", 2700000000)
CATALOG = {"qwen": (MODEL, QWEN), "qwen3": ("qwen3-1.7b", QWEN3),
           "qwen4": ("qwen3-4b", QWEN4)}
MIN_RAM = {"qwen": 2500, "qwen3": 3200, "qwen4": 5500}
LLAMA_TAG = "b13597"
LLAMA = {
    "android-arm64": ("de763d9ccad0fbfda661e98d8975ec1ef771061861c487d8da25ae2cedca7aed", 88838325),
    "ubuntu-x64": ("293962eee48528f6db337469c03056ab02c59c910e8951a18ba9022d304470d5", 24794785),
    "ubuntu-arm64": ("a4e8c22931fdd87fcc7b726be1a3a68105f482279c33df319bf70dbc49a8aa4a", 20220658),
}
KEV_REV = "6b719c3c3f367295f6ef336f4f751cf5ff970abc"
KEV_RUN = "jaredpalmer/kev-0.8b@v1.0"
QPORT, KPORT = 8081, 8091
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def android():
    return bool(os.environ.get("PREFIX", "").endswith("/usr") and
                Path("/system/bin/linker64").exists() and not os.environ.get("DEM_HCE_PROOT"))


def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def fetch(url, digest, limit, path):
    if path.is_file() and sha(path) == digest:
        return
    if shutil.disk_usage(path.parent).free < limit + 128*1024**2:
        raise RuntimeError("Espacio insuficiente para descargar " + path.name)
    fd, name = tempfile.mkstemp(dir=path.parent, prefix=".download-")
    tmp = Path(name)
    try:
        with os.fdopen(fd, "wb") as out:
            sp.run(["curl", "--fail", "--location", "--proto", "=https",
                    "--proto-redir", "=https", "--retry", "2", "--connect-timeout", "20",
                    "--max-time", "1800", "--max-filesize", str(limit), "--output", "-", url],
                   stdout=out, check=True)
        if tmp.stat().st_size > limit or sha(tmp) != digest:
            raise RuntimeError("SHA256 o tamaño incorrecto: " + path.name)
        tmp.replace(path)
    finally:
        tmp.unlink(missing_ok=True)


def asset():
    machine = platform.machine()
    if android() and machine == "aarch64":
        return "android-arm64"
    if platform.system() == "Linux" and machine in ("x86_64", "aarch64"):
        return "ubuntu-x64" if machine == "x86_64" else "ubuntu-arm64"
    raise RuntimeError("Plataforma no soportada")


def llama_bin():
    paths = list((ROOT/"llama").rglob("llama-server"))
    if len(paths) != 1 or not paths[0].is_file():
        raise RuntimeError("Falta llama-server: ejecuta setup qwen")
    return paths[0]


def setup_qwen(which="qwen"):
    key = asset()
    model, remote = CATALOG[which]
    if (ROOT/"llama.version").is_file() and (ROOT/"llama.version").read_text() == LLAMA_TAG+key:
        llama_bin()
        fetch(*remote, ROOT/(model+".gguf"))
        return
    blob = ROOT/"llama.tar.gz"
    digest, size = LLAMA[key]
    fetch(f"https://github.com/ggml-org/llama.cpp/releases/download/{LLAMA_TAG}/llama-{LLAMA_TAG}-bin-{key}.tar.gz",
          digest, size, blob)
    # Python's data filter rejects absolute paths, unsafe links and special files.
    with tempfile.TemporaryDirectory(dir=ROOT) as directory:
        dest = Path(directory)/"runtime"
        dest.mkdir()
        with tarfile.open(blob) as t:
            t.extractall(dest, filter="data")
        if len(list(dest.rglob("llama-server"))) != 1:
            raise RuntimeError("Archivo llama.cpp sin servidor")
        old = ROOT/"llama.old"
        shutil.rmtree(old, ignore_errors=True)
        if (ROOT/"llama").exists():
            (ROOT/"llama").rename(old)
        dest.rename(ROOT/"llama")
        shutil.rmtree(old, ignore_errors=True)
    blob.unlink()
    (ROOT/"llama.version").write_text(LLAMA_TAG+key)
    fetch(*remote, ROOT/(model+".gguf"))


def kev_env(offline):
    e = os.environ.copy()
    e.update(HF_HOME=str(ROOT/"hf"), CUDA_VISIBLE_DEVICES="", KEV_BACKEND="torch",
             KEV_PREFIX_CACHE="0", OMP_NUM_THREADS="2", MKL_NUM_THREADS="2",
             HF_HUB_DISABLE_TELEMETRY="1", UV_NO_PROGRESS="1", HF_HUB_DISABLE_XET="1")
    e.pop("KEV_API_KEY", None)
    for k in ("HF_HUB_OFFLINE", "TRANSFORMERS_OFFLINE", "HF_DATASETS_OFFLINE", "UV_OFFLINE"):
        e[k] = "1" if offline else "0"
    return e


def kev_cmd():
    py = ROOT/"kev/.venv/bin/python"
    if not py.is_file():
        raise RuntimeError("Kev no instalado; en Linux ejecuta setup kev")
    return [str(py), "-m", "kev.serve", "--run", KEV_RUN,
            "--host", "127.0.0.1", "--port", str(KPORT)]


def setup_kev():
    if android():
        raise RuntimeError("PyTorch/Kev no tiene runtime Termux nativo validado; usa Linux/proot por separado.")
    if not shutil.which("uv"):
        raise RuntimeError("Instala uv desde su distribución oficial antes de setup kev")
    src = ROOT/"kev"
    if not src.exists():
        sp.run(["git", "clone", "--filter=blob:none", "--no-checkout",
                "https://github.com/jaredpalmer/kev.git", str(src)], check=True)
    sp.run(["git", "-C", str(src), "checkout", "--detach", KEV_REV], check=True)
    # CPU wheels avoid downloading a CUDA runtime on edge devices.
    sp.run(["uv", "sync", "--extra", "serve", "--no-dev", "--python", "3.12",
            "--index", "https://download.pytorch.org/whl/cpu"],
           cwd=src, env=kev_env(False), check=True)
    p = launch(kev_cmd(), "kev", cwd=src, env=kev_env(False))
    try:
        wait_ready(p, KPORT, "/v1/models", 900)
    finally:
        stop(p)
    # Reopen from cache with all supported offline flags.
    p = launch(kev_cmd(), "kev", cwd=src, env=kev_env(True))
    try:
        wait_ready(p, KPORT, "/v1/models", 240)
    finally:
        stop(p)


def read_resources():
    result = {"ram_mib": None, "battery_pct": None, "battery_charging": None, "temperature_c": None}
    try:
        for line in Path("/proc/meminfo").read_text().splitlines():
            if line.startswith("MemAvailable:"):
                result["ram_mib"] = int(line.split()[1])//1024
    except (OSError, ValueError):
        pass
    if android() and shutil.which("termux-battery-status"):
        try:
            b = json.loads(sp.check_output(["termux-battery-status"], timeout=3))
            result.update(battery_pct=float(b["percentage"]), battery_charging=b.get("status") in ("CHARGING", "FULL"),
                          temperature_c=float(b["temperature"]))
        except (OSError, ValueError, KeyError, TypeError, sp.SubprocessError):
            pass
    return result


def profile(r):
    ram, battery, charging, temp = (r[k] for k in ("ram_mib", "battery_pct", "battery_charging", "temperature_c"))
    if ((ram is not None and ram < 512) or (temp is not None and temp >= 45)
            or (battery is not None and battery <= 8 and charging is False)):
        return "paused", 0, 0
    if (ram is None or ram < 2200 or (temp is not None and temp >= 40)
            or (battery is not None and battery <= 20 and charging is False)):
        return "eco", 2, 1024
    return "normal", min(4, os.cpu_count() or 2), 2048


def launch(cmd, label, **kwargs):
    port = KPORT if label == "kev" else QPORT
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", port))
    with (ROOT/(label+".log")).open("wb") as log:
        return sp.Popen(cmd, stdout=log, stderr=sp.STDOUT, start_new_session=True, **kwargs)


def stop(p):
    if p is None or p.poll() is not None:
        return
    os.killpg(p.pid, signal.SIGTERM)
    try:
        p.wait(8)
    except sp.TimeoutExpired:
        os.killpg(p.pid, signal.SIGKILL)
        p.wait()


def wait_ready(p, port, path, timeout):
    until = time.monotonic()+timeout
    while time.monotonic() < until:
        if p.poll() is not None:
            raise RuntimeError(f"Servidor {port} terminó: {p.returncode}; revisa {ROOT}/*.log")
        try:
            with OPENER.open(f"http://127.0.0.1:{port}{path}", timeout=2) as r:
                if r.status == 200:
                    return
        except OSError:
            time.sleep(1)
    raise RuntimeError(f"Servidor {port} no listo")


def start_qwen(r, which="qwen"):
    model, _ = CATALOG[which]
    mode, threads, context = profile(r)
    if which == "qwen4" and (r["ram_mib"] is None or mode != "normal"):
        raise RuntimeError("Qwen 4B requiere perfil normal y RAM medida")
    if mode == "paused" or r["ram_mib"] is not None and r["ram_mib"] < MIN_RAM[which]:
        raise RuntimeError("RAM, temperatura o batería insuficiente para cargar Qwen")
    binary = llama_bin()
    weights = ROOT/(model+".gguf")
    if not weights.is_file():
        raise RuntimeError("Ejecuta setup qwen")
    env = os.environ.copy()
    libs = [str(binary.parent)] + [str(p) for p in (ROOT/"llama").rglob("lib") if p.is_dir()]
    env["LD_LIBRARY_PATH"] = ":".join(libs + [env.get("LD_LIBRARY_PATH", "")]).rstrip(":")
    p = launch([str(binary), "-m", str(weights), "--alias", model, "--host", "127.0.0.1",
                "--port", str(QPORT), "-t", str(threads), "-c", str(context),
                "-np", "1", "-ngl", "0"], "qwen", env=env)
    try:
        wait_ready(p, QPORT, "/health", 180)
    except BaseException:
        stop(p)
        raise
    return p


def run(which, command):
    r = read_resources()
    q = k = child = None
    peak = {"qwen": 0, "kev": 0}
    env = os.environ.copy()
    env.update(DEM_HCE="1", DEM_LOCAL_ONLY="1")
    env.pop("DEM_KEV_ENDPOINT", None)
    env.pop("DEM_KEV_API_KEY", None)
    env.pop("KEV_API_KEY", None)
    if which == "auto":
        # Only select a locally benchmarked model reaching the accuracy floor.
        ranked = []
        for key, (alias, _) in CATALOG.items():
            try:
                report = json.loads((ROOT/(alias+".json")).read_text())
                row = next(x for x in report["models"] if x["model"] == "llama.cpp · "+alias)
                if (row["samples"] >= 12 and .90 <= row["accuracy"] <= 1
                        and (ROOT/(alias+".gguf")).is_file()
                        and r["ram_mib"] is not None and r["ram_mib"] >= MIN_RAM[key]
                        and (key != "qwen4" or profile(r)[0] == "normal")):
                    ranked.append((-row["accuracy"], row["p95_ms"], key))
            except (OSError, ValueError, KeyError, TypeError, StopIteration):
                pass
        if not ranked:
            raise RuntimeError("No hay candidato calibrado >=90%; ejecuta benchmark explícitamente")
        which = min(ranked)[2]
    try:
        if which in ("qwen", "qwen3", "qwen4", "both"):
            selected = "qwen" if which == "both" else which
            q = start_qwen(r, selected)
            alias = CATALOG[selected][0]
            env.update(DEM_HCE_MANAGED_LOCAL="1", DEM_HCE_MANAGED_MODEL=alias, DEM_HCE_LOCAL_RESERVE_MIB="512")
            report = ROOT/(alias+".json")
            if report.exists():
                env["DEM_HCE_BENCHMARK"] = str(report)
        if which in ("kev", "both"):
            # Kev (Torch) costs substantially more than the small GGUF.
            available = read_resources()["ram_mib"]
            if which == "both" and (available is None or available < 5500):
                print("Kev omitido: no hay 5.5 GiB libres después de cargar Qwen", file=sys.stderr)
            else:
                k = launch(kev_cmd(), "kev", cwd=ROOT/"kev", env=kev_env(True))
                wait_ready(k, KPORT, "/v1/models", 240)
                env.update(DEM_KEV_ENDPOINT=f"http://127.0.0.1:{KPORT}/v1/systemone",
                           DEM_KEV_MODEL="kev-latest", DEM_HCE_KEV_TIMEOUT_MS="2000")
        if command:
            child = sp.Popen(command, env=env, start_new_session=True)
        while child is None or child.poll() is None:
            current = read_resources()
            for label, process in (("qwen", q), ("kev", k)):
                if process is not None:
                    try:
                        status = Path(f"/proc/{process.pid}/status").read_text()
                        rss = next(int(x.split()[1]) for x in status.splitlines() if x.startswith("VmRSS:"))
                        peak[label] = max(peak[label], rss//1024)
                    except (OSError, ValueError, StopIteration):
                        pass
            mode = profile(current)[0]
            if mode == "paused":
                print("HCE: presión crítica; descargando modelos", file=sys.stderr)
                stop(k); stop(q)
                # No restart loop under pressure; deterministic functions remain active.
                k = q = None
            elif mode == "eco" and k is not None and q is not None:
                stop(k); k = None
            if (q is not None and q.poll() is not None) or (k is not None and k.poll() is not None):
                raise RuntimeError("El proceso de inferencia terminó; revisa los logs")
            time.sleep(2 if child else 5)
        return child.returncode
    finally:
        stop(child); stop(k); stop(q)
        print(json.dumps({"sampled_peak_rss_mib": peak, "scope":"child process only"}), file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    setup = sub.add_parser("setup")
    setup.add_argument("model", choices=["qwen", "qwen3", "qwen4", "kev", "both"])
    runp = sub.add_parser("run")
    runp.add_argument("model", choices=["qwen", "qwen3", "qwen4", "kev", "both", "auto"])
    runp.add_argument("command", nargs=argparse.REMAINDER)
    calibration = sub.add_parser("calibrate")
    calibration.add_argument("model", choices=list(CATALOG))
    sub.add_parser("status")
    args = parser.parse_args()
    os.umask(0o077)
    ROOT.mkdir(parents=True, exist_ok=True)
    if args.action == "status":
        r = read_resources()
        print(json.dumps({**r, "profile": profile(r), "qwen": (ROOT/(MODEL+".gguf")).is_file(), "qwen3": (ROOT/"qwen3-1.7b.gguf").is_file(), "qwen4": (ROOT/"qwen3-4b.gguf").is_file(),
                          "kev": (ROOT/"kev/.venv/bin/python").is_file()}, indent=2))
        return 0
    with (ROOT/".lock").open("w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        if args.action == "setup":
            if args.model in ("qwen", "qwen3", "qwen4", "both"):
                setup_qwen("qwen" if args.model == "both" else args.model)
            if args.model in ("kev", "both"):
                setup_kev()
            return 0
        if args.action == "calibrate":
            alias = CATALOG[args.model][0]
            report = ROOT/(alias+".json")
            result = run(args.model, [sys.executable, str(Path(__file__).with_name("bench-hce.py").resolve()),
                                      "--candidate", f"http://127.0.0.1:{QPORT}/v1", alias,
                                      "--output", str(report)])
            if result:
                return result
            score = json.loads(report.read_text())["models"][0]["accuracy"]
            if score < .90:
                print("Modelo rechazado para selección automática: precisión inferior al 90%", file=sys.stderr)
                return 1
            return 0
        command = args.command[1:] if args.command[:1] == ["--"] else args.command
        return run(args.model, command)


if __name__ == "__main__":
    def interrupted(*_):
        raise KeyboardInterrupt
    signal.signal(signal.SIGTERM, interrupted)
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        sys.exit(130)
    except (RuntimeError, OSError, sp.SubprocessError) as exc:
        print("HCE:", exc, file=sys.stderr)
        sys.exit(1)
