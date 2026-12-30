#!/usr/bin/env python3
"""Local HCE model lifecycle. Online setup is explicit; run never downloads."""
import argparse
import fcntl
import hashlib
import importlib.util
import math
import statistics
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

import s1_calibration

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
QWEN_MIN_ACCURACY = .95
LLAMA_TAG = "b13597"
LLAMA = {
    "android-arm64": ("de763d9ccad0fbfda661e98d8975ec1ef771061861c487d8da25ae2cedca7aed", 88838325),
    "ubuntu-x64": ("293962eee48528f6db337469c03056ab02c59c910e8951a18ba9022d304470d5", 24794785),
    "ubuntu-arm64": ("a4e8c22931fdd87fcc7b726be1a3a68105f482279c33df319bf70dbc49a8aa4a", 20220658),
}
KEV_REV = "6b719c3c3f367295f6ef336f4f751cf5ff970abc"
KEV_RUN = "jaredpalmer/kev-0.8b@v1.0"
QPORT, KPORT, VPORT = 8081, 8091, 8092
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def android():
    return bool(os.environ.get("PREFIX", "").endswith("/usr") and
                Path("/system/bin/linker64").exists() and not os.environ.get("DEM_HCE_PROOT"))


def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


DOWNLOAD_RESERVE_BYTES = 128 * 1024**2


def model_file_storage_status():
    free = shutil.disk_usage(ROOT).free
    return {"available_bytes": free, "scope": "model_file_only; runtime extraction separate",
            "models": {key: {"file_present_unverified": (ROOT/(alias+".gguf")).is_file(),
                             "fresh_download_min_free_bytes": remote[2]+DOWNLOAD_RESERVE_BYTES,
                             "fresh_download_space_available": free >= remote[2]+DOWNLOAD_RESERVE_BYTES}
                       for key, (alias, remote) in CATALOG.items()}}


def fetch(url, digest, limit, path):
    if path.is_file() and sha(path) == digest:
        return
    if shutil.disk_usage(path.parent).free < limit + DOWNLOAD_RESERVE_BYTES:
        raise RuntimeError("Espacio insuficiente para descargar " + path.name)
    fd, name = tempfile.mkstemp(dir=path.parent, prefix=".download-")
    tmp = Path(name)
    try:
        os.close(fd)
        sp.run(["curl", "--fail", "--location", "--proto", "=https",
                "--proto-redir", "=https", "--retry", "2", "--connect-timeout", "20",
                "--max-time", "1800", "--max-filesize", str(limit), "--output", str(tmp), url],
               check=True)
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


def llama_tree_digest():
    """Hash installed release files and symlink targets, not just the launcher."""
    root = ROOT/"llama"
    if root.is_symlink() or not root.is_dir():
        raise RuntimeError("Runtime llama.cpp no es un directorio local")
    records = []
    for path in sorted(root.rglob("*")):
        rel = path.relative_to(root).as_posix()
        if path.is_symlink():
            if not path.resolve(strict=True).is_relative_to(root.resolve()):
                raise RuntimeError("Enlace externo en runtime llama.cpp")
            records.append([rel,"link",os.readlink(path)])
        elif path.is_file():
            records.append([rel,"file",sha(path)])
        elif not path.is_dir():
            raise RuntimeError("Archivo especial en runtime llama.cpp")
    if not records:
        raise RuntimeError("Runtime llama.cpp vacío")
    return hashlib.sha256(json.dumps(records,separators=(",",":")).encode()).hexdigest()


def setup_qwen(which="qwen"):
    key = asset()
    model, remote = CATALOG[which]
    if (ROOT/"llama.version").is_file() and (ROOT/"llama.version").read_text() == LLAMA_TAG+key:
        llama_bin()
        if (ROOT/"llama.sha256").is_file() and (ROOT/"llama.sha256").read_text() == llama_tree_digest():
            fetch(*remote, ROOT/(model+".gguf"))
            return
        # Legacy installs lack a trusted binary manifest; re-extract verified archive.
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
    (ROOT/"llama.sha256").write_text(llama_tree_digest())
    (ROOT/"llama.version").write_text(LLAMA_TAG+key)
    fetch(*remote, ROOT/(model+".gguf"))


PROVIDER_SECRETS = ("KEV_API_KEY","OPENROUTER_API_KEY","GEMINI_API_KEY",
                    "DEEPSEEK_API_KEY","MIMO_API_KEY","OPENAI_API_KEY","HF_TOKEN",
                    "DEM_ALLOW_PAID_HF","DEM_OPENROUTER_SHARE_PROJECT_CONTEXT")


def local_runtime_env():
    e = os.environ.copy()
    for key in PROVIDER_SECRETS:
        e.pop(key,None)
    return e


def kev_env(offline):
    e = local_runtime_env()
    e.update(HF_HOME=str(ROOT/"hf"), CUDA_VISIBLE_DEVICES="", KEV_BACKEND="torch",
             KEV_PREFIX_CACHE="0", OMP_NUM_THREADS="2", MKL_NUM_THREADS="2",
             HF_HUB_DISABLE_TELEMETRY="1", UV_NO_PROGRESS="1", HF_HUB_DISABLE_XET="1")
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


VERDICT_REV = "4a0b862ec9586498bcc320d10de6728d9417a33a"
# A prior ORT build was rejected by telemetry-risk review despite explicit
# opt-out. Never load it. The replacement patch removes ORT and the remote
# resolver, preserving Verdict's marker-head protocol and tokenizer.
VERDICT_ORT_RUNTIME_BLOCKED = True
VERDICT_TRACT_PATCH_SHA = "b3e9f2204a9b9bde190778e63a11394762f3daa54f0bf9dc983964c6654bdbe2"
VERDICT_TRACT_POLICY = "tract-cpu-0.23.12"
VERDICT_TRACT_FILES = {
    "Cargo.toml":"7c0c1ee0f62c166ce69cb212cffbfcc5539266e22924bed7a7ac5e40c4a5f22a",
    "Cargo.lock":"85427be6786e1848ae7c2cf631d75cbb3ff6436847426fe27c4017279d1e65e2",
    "src/cli.rs":"3ee23181d1d0b75cb6c5f05c86c5d40a5dd2e1a21bcb331c915db3438d789523",
    "src/engine.rs":"aaeaf345f6f2eadde579078abe395a4cd8779dfad9a3ef79caf9b806a2075b65",
    "src/main.rs":"d5bdd8015d6237d1aa7f7d51c45e74add44e1fbd2a143ca68d5b9a917ce2a631",
}


def verify_tract_source(source):
    import tomllib
    for name,expected in VERDICT_TRACT_FILES.items():
        path=source/name
        if not path.is_file() or path.is_symlink() or sha(path)!=expected:
            raise RuntimeError("Código Tract distinto del parche fijado: "+name)
    fields=tomllib.loads((source/"Cargo.lock").read_text())
    packages={p["name"] for p in fields["package"]}
    if packages.intersection({"ort","ort-sys","onnxruntime"}) or "tract-onnx" not in packages:
        raise RuntimeError("Dependencias de inferencia incompatibles")


def verdict_private_binary():
    binary = ROOT/"verdict-tract/bin/verdict"
    marker = binary.with_suffix(".tract-policy")
    try:
        if not binary.is_file() or binary.is_symlink() or not marker.is_file() or marker.stat().st_size > 256:
            return False
        return marker.read_text().strip() == VERDICT_TRACT_POLICY+" "+VERDICT_TRACT_PATCH_SHA+" "+sha(binary)
    except OSError:
        return False

LAYA_REPO = "https://huggingface.co/pehuen-models/laya-multilingual/resolve/71ec1377c81baef73d4473d43f2257abe13345c8"
LAYA_FILES = {
    "model.json": ("8f31964418583f8221f873a25b75fcdaa4dc9d674b0373cc50a1ef4503ae2c69", 309),
    "laya-multilingual.onnx": ("1389b16298032bdb361fae99ff58b37fca89f687fe2aadf1cb815ee67829488d", 1287818874),
    "tokenizer/tokenizer.json": ("609d8f4c067cd3950f88594c5a802616cea245823836ef5848ee4fc40aab5b6f", 34363188),
    "tokenizer/tokenizer_config.json": ("6c6b2d8e3c84ce0e671c129cd6b374b235d6f9863042a5836358d00a89bbb5a1", 524),
}
DECISION_RAM = {"kev": 6500, "verdict": 3200}


def verdict_cmd():
    binary = ROOT/"verdict-tract"/"bin"/"verdict"
    model = ROOT/"laya-multilingual"
    if not verdict_private_binary() or any(not (model/name).is_file() for name in LAYA_FILES):
        raise RuntimeError("Verdict/Tract no verificado: ejecuta setup verdict; ORT permanece bloqueado")
    return [str(binary), "serve", str(model), "--engine", "tract", "--device", "cpu",
            "--host", "127.0.0.1", "--port", str(VPORT), "--max-batch-size", "1",
            "--served-model-name", "laya-multilingual"]


def verdict_env():
    e=kev_env(True)
    # The new runtime has no ORT dependency. Do not inherit ORT configuration.
    for key in tuple(e):
        if key.startswith("ORT_"):
            e.pop(key,None)
    return e


def setup_verdict():
    if android() or platform.system() != "Linux" or platform.machine() not in ("x86_64","aarch64"):
        raise RuntimeError("Verdict/Tract solo tiene ruta Linux experimental por ahora; Termux nativo aún no validado")
    if not shutil.which("cargo"):
        raise RuntimeError("Instala Rust/cargo para compilar Verdict")
    patch=Path(__file__).with_name("verdict-tract.patch").resolve()
    if not patch.is_file() or sha(patch)!=VERDICT_TRACT_PATCH_SHA:
        raise RuntimeError("Parche Tract ausente o distinto")
    base = ROOT/"verdict-tract"
    base.mkdir(exist_ok=True)
    src = base/"source"
    if not src.exists():
        sp.run(["git","clone","--filter=blob:none","--no-checkout",
                "https://github.com/sgyaqing/verdict.git",str(src)],check=True)
    sp.run(["git","-C",str(src),"checkout","--detach",VERDICT_REV],check=True)
    if sp.check_output(["git","-C",str(src),"rev-parse","HEAD"],text=True).strip()!=VERDICT_REV:
        raise RuntimeError("Revisión Verdict incorrecta")
    reverse=sp.run(["git","-C",str(src),"apply","--reverse","--check",str(patch)],
                   stdout=sp.DEVNULL,stderr=sp.DEVNULL)
    if reverse.returncode:
        sp.run(["git","-C",str(src),"apply","--check",str(patch)],check=True)
        sp.run(["git","-C",str(src),"apply",str(patch)],check=True)
    verify_tract_source(src)
    changed=sp.check_output(["git","-C",str(src),"status","--porcelain","--untracked-files=all"],text=True).splitlines()
    if {line[3:] for line in changed}!=set(VERDICT_TRACT_FILES):
        raise RuntimeError("Cambios no previstos en el código local Verdict/Tract")
    sp.run(["cargo","build","--locked","--release","--bin","verdict"],cwd=src,check=True)
    (base/"bin").mkdir(exist_ok=True)
    binary=base/"bin/verdict"
    shutil.copy2(src/"target/release/verdict",binary)
    binary.with_suffix(".tract-policy").write_text(VERDICT_TRACT_POLICY+" "+VERDICT_TRACT_PATCH_SHA+" "+sha(binary)+"\n")
    model=ROOT/"laya-multilingual"
    model.mkdir(exist_ok=True)
    for name,(digest,size) in LAYA_FILES.items():
        dest=model/name
        dest.parent.mkdir(parents=True,exist_ok=True)
        fetch(LAYA_REPO+"/"+name,digest,size,dest)
    print("Verdict/Tract preparado; ejecuta la calibración explícita. ORT no se inicia.",file=sys.stderr)


def decision_runtime_signature(engine):
    # Version bind, not attestation of installed files or benchmark authenticity.
    data = ([KEV_REV, KEV_RUN, "torch-cpu"] if engine == "kev" else
            [VERDICT_REV, LAYA_REPO, LAYA_FILES, VERDICT_TRACT_POLICY, VERDICT_TRACT_PATCH_SHA, VERDICT_TRACT_FILES])
    return hashlib.sha256(json.dumps([engine, platform.machine(), data],
                                    sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def validate_decision_report(report, engine):
    summaries = s1_calibration.validate_report(report, engine)
    if report.get("runtime_sha256") != decision_runtime_signature(engine):
        raise ValueError("runtime changed; recalibration required")
    return summaries


def decision_report_ok(report, engine):
    try:
        return s1_calibration.passes(validate_decision_report(report, engine))
    except (KeyError, TypeError, ValueError, AttributeError, OverflowError):
        return False


def read_decision_report(engine):
    try:
        path = ROOT/f"decision-{engine}.json"
        if path.stat().st_size > 65536:
            return None
        return json.loads(path.read_text())
    except (OSError, ValueError):
        return None


def decision_available(engine):
    if engine == "verdict":
        return not android() and verdict_private_binary()
    return not android() and (ROOT/"kev/.venv/bin/python").is_file()


# User-selected S1 architecture: Verdict + Laya Multilingual.
# Kev remains a calibration/comparison candidate, never an automatic substitute.
PREFERRED_DECISION = "verdict"


def choose_decision(available, require_installed=True):
    if available is None:
        return None
    engine = PREFERRED_DECISION
    report = read_decision_report(engine)
    if (report and decision_report_ok(report,engine)
            and (not require_installed or decision_available(engine))
            and available >= max(DECISION_RAM[engine],report["peak_rss_mib"]+512)):
        return engine
    return None


def start_decision(engine):
    if engine=="verdict" and not verdict_private_binary():
        raise RuntimeError("Verdict/Tract no verificado; ORT bloqueado por riesgo de telemetría")
    if android():
        raise RuntimeError("Runtime S1 nativo no validado en Android; usa S0/S2")
    r = read_resources()
    if r["ram_mib"] is None or r["ram_mib"] < DECISION_RAM[engine] or profile(r)[0] == "paused":
        raise RuntimeError("Recursos insuficientes para ejecutar "+engine)
    cmd = kev_cmd() if engine == "kev" else verdict_cmd()
    env = kev_env(True) if engine == "kev" else verdict_env()
    # Both classifiers inherit the same bounded CPU affinity when supported.
    if hasattr(os,"sched_getaffinity") and shutil.which("taskset"):
        cpus = sorted(os.sched_getaffinity(0))[:2]
        if cpus:
            cmd = ["taskset","-c",",".join(map(str,cpus))]+cmd
    p = launch(cmd, engine, cwd=ROOT/"kev" if engine=="kev" else ROOT, env=env)
    try:
        wait_ready(p,KPORT if engine=="kev" else VPORT,"/v1/models",240)
    except BaseException:
        stop(p)
        raise
    return p


def read_calibration_file(path):
    if not path.is_file() or path.stat().st_size > 65536:
        raise RuntimeError("Informe ausente o grande")
    try:
        return json.loads(path.read_text())
    except (OSError, ValueError) as exc:
        raise RuntimeError("Informe inválido") from exc


def report_decision(engine):
    path = ROOT/f"decision-{engine}.json"
    with tempfile.TemporaryDirectory(dir=ROOT, prefix=".calibration-") as directory:
        candidate = Path(directory)/"report.json"
        result = run(engine,[sys.executable,str(Path(__file__).with_name("bench-kev.py").resolve()),
                             "--engine",engine,"--extended","--report-only","--output",str(candidate)],
                     decision_report=candidate, policy="required")
        if result:
            return result
        report = read_calibration_file(candidate)
        try:
            validate_decision_report(report, engine)
        except (KeyError, TypeError, ValueError, AttributeError, OverflowError) as exc:
            raise RuntimeError("Informe de decisión incoherente") from exc
        candidate.replace(path)
    print(json.dumps({"engine":engine,"eligible":bool(decision_report_ok(report,engine)),
                      "selected":choose_decision(read_resources()["ram_mib"])},ensure_ascii=False))
    return 0


def validate_qwen_report(report, alias):
    """Shared gate: auto mode must verify the same report as calibration."""
    try:
        spec = importlib.util.spec_from_file_location("dem_qwen_benchmark", Path(__file__).with_name("bench-hce.py"))
        benchmark = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(benchmark)
        suite = benchmark.CASES
        rows = report["models"]
        row = rows[0]
        score, samples, cases = row["accuracy"], row["samples"], row["cases"]
        valid = (
            type(report["version"]) is int and report["version"] == 1
            and isinstance(rows, list) and len(rows) == 1
            and row["model"] == "llama.cpp · " + alias
            and type(samples) is int and samples == len(suite)
            and type(score) in (int, float) and 0 <= score <= 1
            and type(row["p95_ms"]) is int and 0 <= row["p95_ms"] <= 120000
            and isinstance(cases, list) and len(cases) == samples
            and all(type(c["correct"]) is bool and type(c["elapsed_ms"]) is int
                    and 1 <= c["elapsed_ms"] <= 120000
                    and c["expected"] == expected and c["case_sha256"] == benchmark.case_digest(prompt, expected)
                    and (("error" in c and not c["correct"]) or
                        ("error" not in c and isinstance(c.get("answer"),str)
                         and type(c.get("actions_empty")) is bool
                         and c["correct"] == (c["answer"].strip().casefold() == expected.casefold() and c["actions_empty"])))
                    for c,(prompt,expected) in zip(cases,suite))
            and type(row["p50_ms"]) is int
            and row["p50_ms"] == round(statistics.median(c["elapsed_ms"] for c in cases))
            and row["p95_ms"] == sorted(c["elapsed_ms"] for c in cases)[math.ceil(samples * .95)-1]
            and abs(sum(c["correct"] for c in cases)/samples-score) < 1e-9
        )
        if valid:
            return row
    except (KeyError, IndexError, TypeError, ValueError, OverflowError, OSError, AttributeError):
        pass
    raise RuntimeError("Informe de modelo incoherente")


# Independent CPU build from the vendored llama.cpp in llama-cpp-python 0.3.38.
# Exact Linux x64 artifact only. Never identify it as the upstream b13597 release.
LOCAL_CPU_TAG = "llama-cpp-python-0.3.38-cpu-x64"
LOCAL_CPU_SHA = "99f503f0823cc9b59a6d7d97704f209e740d93e5de2a4d82d645fb4fdff09e1e"


def qwen_provenance(which):
    """Bind qualification to actual weights and the installed runtime identity."""
    alias, remote = CATALOG[which]
    weights = ROOT/(alias+".gguf")
    if weights.is_symlink() or not weights.is_file() or sha(weights) != remote[1]:
        raise RuntimeError("Pesos Qwen no coinciden con catálogo fijado")
    key = asset()
    llama_bin()
    digest = llama_tree_digest()
    if key == "ubuntu-x64" and digest == LOCAL_CPU_SHA:
        tag = LOCAL_CPU_TAG
    else:
        if (ROOT/"llama.version").read_text() != LLAMA_TAG+key:
            raise RuntimeError("Runtime llama.cpp no coincide con versión fijada")
        if (ROOT/"llama.sha256").read_text() != digest:
            raise RuntimeError("Runtime llama.cpp sin instalación verificada o modificado")
        tag = LLAMA_TAG
    return {"weights_sha256": remote[1], "runtime_sha256": digest,
            "runtime_tag": tag, "platform": key,
            "benchmark_sha256": sha(Path(__file__).with_name("bench-hce.py"))}


def choose_qwen(resources):
    ram = resource_number(resources.get("ram_mib"),0,1_000_000_000)
    if ram is None:
        return None
    ranked = []
    mode = profile(resources)[0]
    if mode == "paused":
        return None
    # Reports are bounded and their exact-answer totals must match their cases.
    for key, (alias, _) in CATALOG.items():
        try:
            report = read_calibration_file(ROOT/(alias+".json"))
            row = validate_qwen_report(report, alias)
            if (row["accuracy"] >= QWEN_MIN_ACCURACY and (ROOT/(alias+".gguf")).is_file()
                    and ram >= MIN_RAM[key]
                    and (key != "qwen4" or mode == "normal")
                    and isinstance(report.get("provenance"),dict)):
                ranked.append((-row["accuracy"], row["p95_ms"], key, report["provenance"]))
        except (OSError, RuntimeError, ValueError, KeyError, TypeError):
            continue
    # Verify in ranked order, avoiding gigabytes of unnecessary I/O for losers.
    for _, _, key, provenance in sorted(ranked,key=lambda row:row[:3]):
        try:
            if provenance == qwen_provenance(key):
                return key
        except (OSError,RuntimeError,ValueError):
            continue
    return None


def calibrate_qwen(which):
    alias = CATALOG[which][0]
    path = ROOT/(alias+".json")
    with tempfile.TemporaryDirectory(dir=ROOT, prefix=".calibration-") as directory:
        candidate = Path(directory)/"report.json"
        provenance = qwen_provenance(which)
        result = run(which,[sys.executable,str(Path(__file__).with_name("bench-hce.py").resolve()),"--candidate",f"http://127.0.0.1:{QPORT}/v1",alias,"--output",str(candidate)],decision="off",policy="required")
        if result:
            return result
        report=read_calibration_file(candidate)
        score = validate_qwen_report(report, alias)["accuracy"]
        if qwen_provenance(which) != provenance:
            raise RuntimeError("Activo cambiado durante calibración")
        report["provenance"] = provenance
        candidate.write_text(json.dumps(report), encoding="utf-8")
        candidate.replace(path)
    if score < QWEN_MIN_ACCURACY:
        print("Modelo rechazado para selección automática: precisión inferior al 95%", file=sys.stderr)
        return 1
    return 0


def resource_number(value, low, high):
    # Missing and malformed measurements are unknown, never zero.
    if type(value) not in (int, float) or not low <= value <= high or not math.isfinite(value):
        return None
    return value


def cgroup_memory_available(root=Path("/sys/fs/cgroup")):
    """Constrain host availability by a readable cgroup-v2 memory limit."""
    try:
        limit = (root/"memory.max").read_text().strip()
        if limit == "max":
            return None
        limit, used = int(limit), int((root/"memory.current").read_text())
        if limit <= 0 or used < 0:
            return None
        return max(0, limit-used)//1048576
    except (OSError, ValueError):
        return None


def read_resources():
    result = {"ram_mib": None, "battery_pct": None, "battery_charging": None, "temperature_c": None}
    try:
        for line in Path("/proc/meminfo").read_text().splitlines():
            if line.startswith("MemAvailable:"):
                result["ram_mib"] = resource_number(int(line.split()[1])//1024, 0, 1_000_000_000)
    except (OSError, ValueError, IndexError):
        pass
    constrained = cgroup_memory_available()
    if constrained is not None:
        host = result["ram_mib"]
        result["ram_mib"] = min(host, constrained) if host is not None else constrained
    if android() and shutil.which("termux-battery-status"):
        try:
            b = json.loads(sp.check_output(["termux-battery-status"], timeout=3))
            status = b.get("status")
            result.update(battery_pct=resource_number(b.get("percentage"),0,100),
                          battery_charging=True if status in ("CHARGING","FULL") else False if status in ("DISCHARGING","NOT_CHARGING") else None,
                          temperature_c=resource_number(b.get("temperature"),-50,150))
        except (OSError, ValueError, KeyError, TypeError, AttributeError, sp.SubprocessError):
            pass
    return result


def cpu_budget(root=Path("/sys/fs/cgroup")):
    count = os.cpu_count() or 2
    if hasattr(os,"sched_getaffinity"):
        try:
            count = min(count,len(os.sched_getaffinity(0)))
        except OSError:
            pass
    try:
        quota, period = (root/"cpu.max").read_text().split()
        if quota != "max" and int(quota) > 0 and int(period) > 0:
            count = min(count,max(1,int(quota)//int(period)))
    except (OSError,ValueError):
        pass
    return max(1,count)


def profile(r):
    ram = resource_number(r.get("ram_mib"),0,1_000_000_000)
    battery = resource_number(r.get("battery_pct"),0,100)
    temp = resource_number(r.get("temperature_c"),-50,150)
    charging = r.get("battery_charging") is True
    if ((ram is not None and ram < 512) or (temp is not None and temp >= 45)
            or (battery is not None and battery <= 8 and not charging)):
        return "paused", 0, 0
    if (ram is None or ram < 2200 or (temp is not None and temp >= 40)
            or (battery is not None and battery <= 20 and not charging)):
        return "eco", min(2,cpu_budget()), 1024
    return "normal", min(4,cpu_budget()), 2048


def launch(cmd, label, **kwargs):
    port = {"kev": KPORT, "verdict": VPORT}.get(label,QPORT)
    with socket.socket() as probe:
        probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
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
    ram = resource_number(r.get("ram_mib"), 0, 1_000_000_000)
    if mode == "paused" or ram is None or ram < MIN_RAM[which]:
        raise RuntimeError("RAM, temperatura o batería insuficiente para cargar Qwen")
    binary = llama_bin()
    weights = ROOT/(model+".gguf")
    qwen_provenance(which)
    env = local_runtime_env()
    libs = [str(binary.parent)] + [str(p) for p in (ROOT/"llama").rglob("lib") if p.is_dir()]
    env.pop("LD_PRELOAD", None)
    env.pop("LD_AUDIT", None)
    env["LD_LIBRARY_PATH"] = ":".join(libs)
    p = launch([str(binary), "-m", str(weights), "--alias", model, "--host", "127.0.0.1",
                "--port", str(QPORT), "-t", str(threads), "-c", str(context),
                "-np", "1", "-ngl", "0"], "qwen", env=env)
    try:
        wait_ready(p, QPORT, "/health", 180)
    except BaseException:
        stop(p)
        raise
    return p


def run(which, command, decision="auto", decision_report=None, policy="required"):
    if policy not in ("required", "interactive") or (policy == "interactive" and not command):
        raise RuntimeError("La política interactiva requiere un comando DEM explícito")
    interactive = policy == "interactive"
    r = read_resources()
    q = k = child = None
    peak = {"qwen": 0, "kev": 0, "verdict": 0}
    decision_engine = None
    requested_auto = which == "auto"
    decision_qualified = False
    successful = False
    env = local_runtime_env()
    env.update(DEM_HCE="1", DEM_LOCAL_ONLY="1")
    for name in ("DEM_HCE_MANAGED_LOCAL", "DEM_HCE_MANAGED_MODEL", "DEM_HCE_BENCHMARK", "DEM_S1_API_KEY", "DEM_OPENROUTER_DIAGNOSTIC"):
        env.pop(name, None)
    env.pop("DEM_HCE_STUDIO_S1_PROVENANCE", None)
    env.pop("DEM_HCE_STUDIO_S2_PROVENANCE", None)
    env.pop("DEM_S1_ENDPOINT", None)
    env.pop("DEM_S1_MODEL", None)
    env.pop("DEM_KEV_ENDPOINT", None)
    env.pop("DEM_KEV_API_KEY", None)
    env.pop("KEV_API_KEY", None)
    if which == "auto":
        which = choose_qwen(r)
        if which is None:
            raise RuntimeError("No hay candidato calibrado >=95% con recursos suficientes; ejecuta benchmark explícitamente")
    try:
        if which in ("qwen", "qwen3", "qwen4", "both"):
            selected = "qwen" if which == "both" else which
            q = start_qwen(r, selected)
            alias = CATALOG[selected][0]
            env.update(DEM_HCE_MANAGED_LOCAL="1", DEM_HCE_MANAGED_MODEL=alias, DEM_HCE_LOCAL_RESERVE_MIB="512")
            if requested_auto:
                env["DEM_HCE_STUDIO_S2_PROVENANCE"] = "qualified_at_launch"
        if which in DECISION_RAM:
            decision_engine = which  # explicit diagnostic, not an eligibility claim
        elif q is not None and decision == "auto" and which != "both":
            print("S1 omitido: un único proveedor local gestionado", file=sys.stderr)
        elif q is not None and decision != "off":
            available = read_resources()["ram_mib"]
            selected = choose_decision(available)
            requested = decision if decision != "auto" else selected
            if requested and requested == selected:
                decision_engine = requested
                decision_qualified = True
            elif requested:
                print("S1 omitido: motor no seleccionado o RAM insuficiente",file=sys.stderr)
        if decision_engine:
            try:
                k = start_decision(decision_engine)
                env.update(DEM_S1_ENDPOINT=f"http://127.0.0.1:{KPORT if decision_engine=='kev' else VPORT}/v1/systemone",
                           DEM_S1_MODEL="kev-latest" if decision_engine=="kev" else "laya-multilingual",
                           DEM_HCE_S1_TIMEOUT_MS="2000")
                if decision_qualified:
                    env["DEM_HCE_STUDIO_S1_PROVENANCE"] = "qualified_at_launch"
            except (RuntimeError,OSError):
                if which in DECISION_RAM:
                    raise
                print("S1 no disponible; continuando con S0/S2",file=sys.stderr)
                decision_engine = None
        if command:
            child = sp.Popen(command, env=env, start_new_session=True)
        while child is None or child.poll() is None:
            current = read_resources()
            for label, process in (("qwen", q), (decision_engine, k)):
                if process is not None:
                    try:
                        status = Path(f"/proc/{process.pid}/status").read_text()
                        rss = next(int(x.split()[1]) for x in status.splitlines() if x.startswith("VmRSS:"))
                        peak[label] = max(peak[label], rss//1024)
                    except (OSError, ValueError, StopIteration):
                        pass
            mode = profile(current)[0]
            if mode == "paused" and (q is not None or k is not None):
                print("HCE: presión crítica; descargando modelos", file=sys.stderr)
                stop(k); stop(q)
                if not interactive:
                    raise RuntimeError("Inferencia requerida suspendida por presión crítica")
                k = q = None
            elif mode == "eco" and q is not None and selected == "qwen4":
                print("HCE: Qwen 4B requiere perfil normal; descargando modelos", file=sys.stderr)
                stop(k); stop(q)
                if not interactive:
                    raise RuntimeError("Inferencia requerida suspendida por perfil eco")
                k = q = None
            elif mode == "eco" and k is not None and q is not None:
                stop(k); k = None
            if k is not None and k.poll() is not None and q is not None and q.poll() is None:
                print("S1 terminó; S0/S2 continúan", file=sys.stderr)
                k = None
            if (q is not None and q.poll() is not None) or (k is not None and k.poll() is not None):
                if not interactive:
                    raise RuntimeError("El proceso de inferencia terminó; revisa los logs")
                stop(k); stop(q)
                k = q = None
                print("HCE: inferencia local no disponible; DEM sigue en modo local sin reiniciar modelos", file=sys.stderr)
            time.sleep(2 if child else 5)
        if not interactive and ((q is not None and q.poll() is not None) or (q is None and k is not None and k.poll() is not None)):
            raise RuntimeError("El proceso de inferencia terminó; no se valida el resultado")
        successful = child.returncode == 0
        return child.returncode
    finally:
        stop(child); stop(k); stop(q)
        print(json.dumps({"sampled_peak_rss_mib": peak, "scope":"child process only"}), file=sys.stderr)
        if successful and decision_report and decision_report.is_file() and decision_engine:
            report = read_calibration_file(decision_report)
            report["peak_rss_mib"] = peak[decision_engine]
            report["runtime_sha256"] = decision_runtime_signature(decision_engine)
            tmp = decision_report.with_suffix(".tmp")
            tmp.write_text(json.dumps(report,indent=2)+"\n")
            tmp.replace(decision_report)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    setup = sub.add_parser("setup")
    setup.add_argument("model", choices=["qwen", "qwen3", "qwen4", "kev", "verdict", "both"])
    runp = sub.add_parser("run")
    runp.add_argument("--decision", choices=("auto","off","kev","verdict"), default="auto")
    runp.add_argument("--interactive", action="store_true", help="Mantener DEM ante fallo del modelo")
    runp.add_argument("model", choices=["qwen", "qwen3", "qwen4", "kev", "verdict", "both", "auto"])
    runp.add_argument("command", nargs=argparse.REMAINDER)
    calibration = sub.add_parser("calibrate")
    calibration.add_argument("model", choices=list(CATALOG))
    d = sub.add_parser("calibrate-decision")
    d.add_argument("engine",choices=list(DECISION_RAM))
    sub.add_parser("select-decision")
    sub.add_parser("status")
    bi = sub.add_parser("bilingual", help="Comparación ES/EN local o traducción a inglés. JSONL por stdin.")
    bi.add_argument("--review-facts",action="store_true",help="Abstenerse si cambian cantidades, nombres detectados o literales")
    bi.add_argument("--assets", required=True, type=Path)
    bi.add_argument("--mode", choices=["direct","translated","hybrid","translate","selective"],default="hybrid")
    args = parser.parse_args()
    if args.action == "bilingual":
        from nx_bilingual import serve
        serve(args.assets,args.mode,args.review_facts)
        return 0
    os.umask(0o077)
    ROOT.mkdir(parents=True, exist_ok=True)
    if args.action == "select-decision":
        print(json.dumps({"selected":choose_decision(read_resources()["ram_mib"]),
                          "reports":{e:read_decision_report(e) for e in DECISION_RAM}},ensure_ascii=False))
        return 0
    if args.action == "status":
        r = read_resources()
        print(json.dumps({**r, "profile": profile(r), "qwen": (ROOT/(MODEL+".gguf")).is_file(), "qwen3": (ROOT/"qwen3-1.7b.gguf").is_file(), "qwen4": (ROOT/"qwen3-4b.gguf").is_file(),
                          "kev": decision_available("kev"),"verdict":decision_available("verdict"),"verdict_ort_runtime_blocked":VERDICT_ORT_RUNTIME_BLOCKED,"selected_s1":choose_decision(r["ram_mib"]),
                          "model_file_storage": model_file_storage_status()}, indent=2))
        return 0
    with (ROOT/".lock").open("w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        if args.action == "setup":
            if args.model in ("qwen", "qwen3", "qwen4", "both"):
                setup_qwen("qwen" if args.model == "both" else args.model)
            if args.model in ("kev", "both"):
                setup_kev()
            if args.model == "verdict":
                setup_verdict()
            return 0
        if args.action == "calibrate-decision":
            return report_decision(args.engine)
        if args.action == "calibrate":
            return calibrate_qwen(args.model)
        command = args.command[1:] if args.command[:1] == ["--"] else args.command
        return run(args.model, command, decision=args.decision, policy="interactive" if args.interactive else "required")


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
