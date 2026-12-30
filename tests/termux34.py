"""V34. Instrumentation only. Rust handles all inference and CPU affinity."""

import hashlib, json, os, subprocess, tempfile, time, statistics, math
from pathlib import Path

root = Path.cwd()
syscpu = Path("/sys/devices/system/cpu")


def read(path):
    try:
        return path.read_text().strip()
    except (OSError, UnicodeError):
        return ""


def number(p):
    s = read(p)
    return int(s) if s.isdigit() else None


def cpu(c, k):
    return number(syscpu / f"cpu{c}" / k)


def worker(d):
    if d:
        for t in (d / "task").glob("[0-9]*"):
            if read(t / "comm") == "dem-es":
                return t


def sample(t):
    row = read(t / "stat").split()
    if len(row) < 39:
        return {}
    c = int(row[38])
    times = read(t / "schedstat").split()
    return dict(
        core=c,
        khz=cpu(c, "cpufreq/scaling_cur_freq"),
        limit_khz=cpu(c, "cpufreq/scaling_max_freq"),
        ticks=int(row[13]) + int(row[14]),
        major_faults=int(row[11]),
        sched_ns=[int(v) for v in times[:2] if v.isdigit()],
    )


import http.client, re, select, threading, signal, shutil

clock = lambda: time.clock_gettime(getattr(time, "CLOCK_BOOTTIME", time.CLOCK_MONOTONIC))
epoch = clock()


def ms():
    return round((clock() - epoch) * 1000)


def require(ok, reason):
    if not ok:
        raise RuntimeError(reason)


def mask(t):
    if not t:
        return None
    try:
        raw = next(
            s.split(":", 1)[1].strip()
            for s in read(t / "status").splitlines()
            if s.startswith("Cpus_allowed_list:")
        )
        ids = []
        for entry in raw.split(","):
            a, _, b = entry.partition("-")
            ids.extend(range(int(a), int(b or a) + 1))
        return ids
    except (StopIteration, ValueError):
        return None


def monitor(pid, stop, data):
    d = Path("/proc") / str(pid)
    t = None
    while not stop.wait(0.8):
        try:
            if not t or not t.exists():
                t = worker(d)
            if t:
                row = sample(t)
                if row:
                    row["mask"] = mask(t)
                    data["cpu"].append(dict(ms=ms(), **row))
        except (OSError, ValueError, IndexError):
            data["monitor_limited"] = True


cases = [
    (
        "bilingüe",
        "Compara «El niño duerme.» y «El niño descansa.»",
        "Sí,",
        "en español e inglés · tres modelos",
    ),
    ("traducción", "Traduce al inglés: La casa es roja.", "red", "Traducción local"),
    (
        "semántica",
        ":comparar Los científicos presentaron un informe sobre las corrientes marinas. || Mi hermana compró frutas en el mercado local.",
        "No,",
        "E5",
    ),
    ("literal", ":comparar La casa es roja. || La casa es roja.", "Sí,", "en español"),
]


class Studio:
    def __init__(self, p, version):
        end = clock() + 45
        m = None
        buf = b""
        while clock() < end and len(buf) < 65536:
            if not select.select([p.stdout], [], [], 1)[0]:
                continue
            b = os.read(p.stdout.fileno(), 4096)
            if not b:
                break
            buf += b
            m = re.search(rb"http://127\.0\.0\.1:(\d+)/#key=(\w{1,256})&project=principal(?:\s|$)", buf)
            if m:
                break
        else:
            raise RuntimeError("Tiempo de inicio agotado")
        require(buf and m, "Studio no anunció la sesión")
        self.port = int(m[1])
        self.key = m[2].decode()
        self.est = {}
        self.call("info", auth=False)
        info = self.call("info")
        require(info.get("nx_mobile", {}).get("revision") == version, "Revisión de motor incorrecta")
        require(
            info.get("nx_bilingual") and info["hce"]["local_only"] and info["providers"] == [],
            "Modo local no verificado",
        )

    def call(self, path, q=None, auth=True):
        h = http.client.HTTPConnection("127.0.0.1", self.port, timeout=25)
        try:
            headers = {"Content-Type": "application/json"}
            if auth:
                headers["Authorization"] = "Bearer " + self.key
            h.request(
                "POST" if q else "GET",
                "/api/" + path,
                json.dumps({"query": q}, ensure_ascii=False).encode() if q else None,
                headers,
            )
            r = h.getresponse()
            if not auth:
                require(r.status == 401, "Falta autenticación")
                return
            require(r.status == 200, "Error HTTP " + str(r.status))
            return json.loads(r.read())
        finally:
            h.close()

    def query(self, case):
        name, q, answer, evidence = case
        start = ms()
        path = "projects/principal/"
        intent = self.call(path + "intent", q)
        require(intent["kind"] == "local" and intent["target"] == "principal", "Ruta incorrecta")
        job = self.call(path + "chat", q)
        require(job["target"] == "principal" and job.get("run") is not None, "Proyecto incorrecto")
        time.sleep(min(0.65, 0.00075 * self.est.get(name, 40)))
        delay = 0.035
        while ms() - start < 90000:
            state = self.call(path + "state")
            r = next((x for x in state["runs"] if x["id"] == job["run"]), None)
            if r and r["status"] in ("failed", "done", "stopped", "waiting", "partial", "pending"):
                require(
                    r["provider"] == "Local" and r["prompt"] == q and r["steps"] == [], "Acción inesperada"
                )
                ok = (
                    r["status"] == "done"
                    and answer in (r.get("reply") or "")
                    and evidence in (r.get("evidence") or "")
                )
                self.est[name] = r.get("elapsed_ms") or 0
                digest = hashlib.sha256(
                    json.dumps([r.get("reply"), r.get("evidence")], ensure_ascii=False).encode()
                ).hexdigest()
                return dict(
                    case=name,
                    output_sha256=digest,
                    start_ms=start,
                    wall_ms=ms() - start,
                    engine_ms=r.get("elapsed_ms"),
                    ok=ok,
                    rss_kb=state.get("info", {}).get("rss_kb"),
                )
            time.sleep(delay)
            delay = min(0.16, delay * 1.45)
        raise RuntimeError("Tiempo de respuesta agotado")

    def counters(self):
        return self.call("info")["nx_mobile"]["counters"]


# Only the Android runtime variables needed by system helpers. The actual
# workspace, provider configuration and Studio credentials stay isolated.
def runtime_env():
    allowed = (
        "PATH",
        "TMPDIR",
        "PREFIX",
        "LANG",
        "TERMUX_VERSION",
        "TERMUX_APK_RELEASE",
        "BOOTCLASSPATH",
        "DEX2OATBOOTCLASSPATH",
        "SYSTEMSERVERCLASSPATH",
        "STANDALONE_SYSTEMSERVER_JARS",
        "EXTERNAL_STORAGE",
        "LD_LIBRARY_PATH",
    )
    return {
        k: v
        for k, v in os.environ.items()
        if k in allowed
        or (k.startswith("ANDROID_") and k.endswith(("_ROOT", "_DATA", "_STORAGE", "_ART", "_DIR")))
    }


def bridge(env):
    # Restore the terminal home and prefix for the three fixed Termux clients
    # only. No arbitrary arguments, remote commands, synthetic or cached data.
    from shlex import quote

    prefix = Path(os.environ["PREFIX"])
    helper = root / "api"
    (helper / "bin").mkdir(parents=True, exist_ok=True)
    for name in ["termux-battery-status", "termux-wake-lock", "termux-wake-unlock"]:
        real = prefix / "bin" / name
        if not real.is_file():
            continue
        path = helper / "bin" / name
        lines = ["#!" + str(prefix / "bin/sh"), "set -eu", "unset XDG_CONFIG_HOME LD_LIBRARY_PATH LD_PRELOAD"]
        for key in ("HOME", "PREFIX", "LD_LIBRARY_PATH", "LD_PRELOAD"):
            if key in os.environ:
                lines.append("export " + key + "=" + quote(os.environ[key]))
        lines.extend(['cd "$HOME"', "exec " + quote(str(real))])
        path.write_text("\n".join(lines) + "\n")
        path.chmod(0o700)
    return dict(env, PREFIX=str(helper))


def probe(env, mode, data, timeout=6.6):
    entry = dict(mode=mode, ms=ms())
    data["preflight"].append(entry)
    start = clock()

    def done(reason):
        entry.update(result=reason, read_ms=round((clock() - start) * 1000))
        print("Batería ·", mode, reason, "·", entry["read_ms"], "ms")
        return reason == "ok"

    path = Path(env["PREFIX"] if env else os.environ["PREFIX"]) / "bin/termux-battery-status"
    try:
        proc = subprocess.Popen(
            [str(path)],
            cwd=(root / "isolated") if env else None,
            env=env,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            process_group=0,
        )
    except OSError:
        return done("no se pudo abrir el cliente")
    try:
        try:
            raw, err = proc.communicate(timeout=timeout)
        except subprocess.TimeoutExpired:
            return done("tiempo agotado")
    finally:
        if proc.poll() is None:
            try:
                os.killpg(proc.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            proc.wait()
        proc.stdout.close()
        proc.stderr.close()
    if proc.returncode != 0:
        return done("error del cliente")
    try:
        value = json.loads(raw)
        t = value.get("temperature") if type(value) == dict else None
        if type(t) not in (int, float) or not -50 <= t <= 120:
            return done("temperatura ausente")
    except (ValueError, UnicodeError):
        return done("respuesta no válida")
    entry["temp"] = t
    entry["plugged"] = (
        value.get("plugged")
        if value.get("plugged")
        in ("UNPLUGGED", "PLUGGED_AC", "PLUGGED_USB", "PLUGGED_WIRELESS", "PLUGGED_DOCK")
        else None
    )
    if value.get("status") == "CHARGING" and entry["plugged"] == "UNPLUGGED":
        entry["plugged"] = None
    for k, limit in [("percentage", 101), ("charge_counter", 2147483647)]:
        x = value.get(k)
        if type(x) in (int, float) and 0 <= x < limit:
            entry[k] = x
    if t >= 43:
        done("pausa térmica")
        raise RuntimeError("Batería a 43 °C o más. Deja enfriar el teléfono.")
    if env and (err.strip() or "error" in value):
        return done("aviso del cliente")
    return done("ok")


def prepare(wake, data):
    home = root / "isolated"
    (home / "cfg/dem").mkdir(parents=True)
    (home / "cfg/dem/config.toml").write_text("[providers]\n")
    (home / "work").mkdir()
    env = runtime_env()
    env.update(
        HOME=str(home),
        XDG_CONFIG_HOME=str(home / "cfg"),
        DEM_WORKSPACE=str(home / "work"),
        DEM_NX_ASSETS=str(root / "models"),
        DEM_LOCAL_ONLY="1",
        DEM_COST_POLICY="local-only",
        DEM_HCE="1",
        DEM_HCE_NX="1",
        TOKENIZERS_PARALLELISM="false",
        DEM_NX_THERMAL="1",
        DEM_NX_WAKE="1" if wake else "0",
        DEM_NX_AFFINITY="1",
    )
    # The ELF has RUNPATH=$ORIGIN. Keep Android's original runtime paths
    # instead of replacing them for all subprocesses with the scratch dir.
    data["preflight"] = []
    print("Comprobando la temperatura antes de cargar modelos…")
    if not probe(None, "Termux", data, 12):
        time.sleep(1)
        require(
            probe(None, "Termux, reintento", data, 12),
            "Termux:API no entregó temperatura en la sesión normal. Abre Termux:API y prueba termux-battery-status.",
        )
    if data["preflight"][-1].get("plugged") != "UNPLUGGED":
        print("No se confirmó la descarga de batería. Si estás cargando, desconecta el cable para medirla.")
    if probe(env, "sesión aislada", data):
        data["api_mode"] = "direct"
        return env
    compat = bridge(env)
    if probe(compat, "cliente de Termux", data):
        data["api_mode"] = "compat"
        return compat
    raise RuntimeError("Termux respondió, pero falló el cliente aislado. Conserva el informe de diagnóstico.")


def summarize(rows):
    summary = {}
    for name in sorted({r["case"] for r in rows}):
        a = sorted(x["engine_ms"] for x in rows if x["case"] == name and type(x["engine_ms"]) in (int, float))
        if a:
            summary[name] = dict(
                count=len(a),
                median_ms=statistics.median(a),
                p95_ms=a[math.ceil(0.95 * len(a)) - 1],
                max_ms=a[-1],
                over_1000=sum(x > 1000 for x in a),
            )
    return summary


def notify():
    if shutil.which("termux-vibrate"):
        try:
            subprocess.run(["termux-vibrate", "-d", "500"], timeout=4, stderr=subprocess.DEVNULL)
        except (OSError, subprocess.TimeoutExpired):
            pass


def topology():
    try:
        raw = subprocess.check_output([str(root / "eco34"), "--probe"], timeout=8, stderr=subprocess.DEVNULL)
        return json.loads(raw)
    except (OSError, ValueError, subprocess.SubprocessError):
        return dict(selected=[], source=None)


def launch(env, version, restricted, reuse, index):
    name = "dem" if version == 34 else "ref33"
    home = root / f"session-{index}"
    (home / "cfg/dem").mkdir(parents=True)
    (home / "cfg/dem/config.toml").write_text("[providers]\n")
    (home / "work").mkdir()
    env = dict(
        env,
        HOME=str(home),
        XDG_CONFIG_HOME=str(home / "cfg"),
        DEM_WORKSPACE=str(home / "work"),
        DEM_NX_REUSE="1" if reuse else "0",
    )
    cmd = [str(root / "eco34"), name] if restricted else [str(root / name), "--serve", "-w", "0"]
    return subprocess.Popen(
        cmd, cwd=home, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL
    )


def record(api, session, phase):
    c = api.counters()
    phase["last"] = c
    if not session["native"] or session["native"][-1]["state"] != c:
        session["native"].append(dict(ms=ms(), state=c))
    if c.get("temperature") is not None:
        require(c["temperature"] < 43, "Pausa térmica. Deja enfriar el teléfono.")
    elif c["sensor_failures"]:
        raise RuntimeError("No llegó la temperatura de Termux:API. Prueba termux-battery-status.")
    if session["target"] and (
        c["pool"] != session["target"]
        or c["effective"] != session["target"]
        or c["denied"]
        or c["restricted"]
    ):
        session["mask_valid"] = False
    return c


def by_cpu(rows):
    """Group bilingual latencies by the worker mask observed at each response."""
    groups = {}
    for row in rows:
        if row["case"] != "bilingüe":
            continue
        cpus = ",".join(map(str, row.get("effective") or [])) or "sin datos"
        groups.setdefault(cpus, []).append(row)
    results = {}
    for key, values in groups.items():
        stats = summarize(values).get("bilingüe")
        if stats:
            results[key] = stats
    return results


def discharge(phase, session):
    # Whole-device observations using distinct native readings within this phase only.
    # No estimate if plugged, an intervening sample is missing, or units are unclear.
    relevant = [i for i in session["native"] if phase["start_ms"] <= i["ms"] <= phase["end_ms"]]
    samples = []
    prev = phase.get("initial_sample", 0)
    for row in relevant:
        c = row["state"]
        if c["samples"] > prev:
            if c["samples"] != prev + 1:
                return None
            samples.append(row)
            prev = c["samples"]
    if len(samples) < 2:
        return None
    a = samples[0]["state"]
    b = samples[-1]["state"]
    if any(x["state"].get("plugged") is not False for x in samples):
        return None
    if b["sensor_failures"] != a["sensor_failures"] or b.get("non_discharge_samples", 0) != a.get(
        "non_discharge_samples", 0
    ):
        return None
    result = dict(
        scope="teléfono completo", observed_ms=samples[-1]["ms"] - samples[0]["ms"], samples=len(samples)
    )
    for k in ("charge_counter", "percent"):
        x = a.get(k)
        y = b.get(k)
        if type(x) in (int, float) and type(y) in (int, float) and x >= y:
            result["delta_" + k] = x - y
    return result if len(result) > 3 else None


def notify_phase(label):
    msg = {
        "fondo": "pulsa Inicio y deja la pantalla encendida. Regresa en 70 segundos",
        "apagada": "apaga la pantalla con el botón lateral. Regresa en 3 minutos y 30 segundos",
        "recuperación": "mantén Termux visible hasta el final",
    }[label]
    print("\nSiguiente fase ·", label)
    print("Cuando veas AHORA, " + msg + ".")
    input("Pulsa Enter y espera el aviso AHORA. Puedes responder sin límite de tiempo. ")
    return msg


def session_test(data, env, save, version, restricted, reuse, stages):
    target = data["topology"]["selected"] if restricted else []
    session = dict(
        version=version,
        target=target,
        mask_valid=True if restricted else None,
        reuse=reuse,
        native=[],
        cpu=[],
        phases=[],
        transitions=[],
        complete=False,
    )
    data["sessions"].append(session)
    header = "V33b" if version == 33 else "V34"
    print(
        "\n" + header,
        "·",
        ("CPU " + str(target)) if target else "núcleos disponibles en Android",
        "·",
        ("reutilización activa" if reuse else "sin la nueva caché"),
    )
    save()
    p = launch(env, version, restricted, reuse, len(data["sessions"]))
    stop = threading.Event()
    th = threading.Thread(target=monitor, args=(p.pid, stop, session), daemon=True)
    th.start()
    try:
        try:
            api = Studio(p, version)
        except RuntimeError:
            if restricted and p.poll() is None:
                try:
                    p.wait(1)
                except subprocess.TimeoutExpired:
                    pass
            if restricted and p.returncode == 78:
                session.update(mask_valid=False, reason="Android no autorizó o cambió los núcleos")
                print(session["reason"])
                return False
            raise
        for label, duration, blocks in stages:
            if label in ("fondo", "apagada", "recuperación"):
                msg = notify_phase(label)
                if label != "recuperación":
                    transition = dict(label=label, control=api.query(cases[3]))
                    session["transitions"].append(transition)
                    c = record(api, session, transition)
                    require(transition["control"]["ok"], "Control de transición fallido")
                    if data["wake_requested"] and not c["wake_ok"]:
                        print("Android no confirmó el Wake Lock.")
                    save()
                print("AHORA " + msg + ".")
                if label != "recuperación":
                    time.sleep(8)
            print(
                "Fase",
                label,
                "·",
                str(duration) + " s" if duration else str(sum(map(len, blocks))) + " controles",
            )
            phase = dict(
                label=label,
                initial_sample=api.counters()["samples"],
                start_ms=ms(),
                seconds=duration,
                cases=[],
            )
            session["phases"].append(phase)
            next_save = ms() + 8000
            n = 0
            while True:
                block = blocks[n % len(blocks)]
                for case in block:
                    r = api.query(case)
                    phase["cases"].append(r)
                    if (
                        restricted
                        or (label == "inicio" and len(phase["cases"]) == 1)
                        or case[0] == "bilingüe"
                        or not r["ok"]
                    ):
                        c = record(api, session, phase)
                        r["effective"] = c["effective"]
                        if restricted:
                            r["observed_mask"] = mask(worker(Path("/proc") / str(p.pid)))
                            if r["observed_mask"] != target:
                                session["mask_valid"] = False
                        if label == "inicio" and len(phase["cases"]) == 1:
                            require(c["loaded"] == ["marian"], "Se cargaron modelos innecesarios al traducir")
                    require(r["ok"], "Control fallido en " + case[0])
                    if ms() >= next_save:
                        save()
                        next_save = ms() + 8000
                n += 1
                c = record(api, session, phase)
                if version == 34:
                    m = c["inference"]
                    require(m["reuse"] == reuse, "Política de cálculo incorrecta")
                    if not reuse:
                        require(
                            m["mt_hits"] == m["pair_hits"] == 0,
                            "Se reutilizó un cálculo durante la referencia",
                        )
                if not duration and n >= len(blocks):
                    break
                if duration and ms() - phase["start_ms"] >= duration * 1000:
                    break
            phase.update(end_ms=ms(), summary=summarize(phase["cases"]))
            phase["bilingual_by_cpu"] = by_cpu(phase["cases"])
            phase["discharge"] = discharge(phase, session)
            if label == "repetidas":
                ref = {x["case"]: x["output_sha256"] for x in session["phases"][0]["cases"]}
                require(
                    all(x["output_sha256"] == ref[x["case"]] for x in phase["cases"]),
                    "La respuesta cambió durante la reutilización",
                )
                require(m["pair_hits"] > 0 and m["mt_hits"] > 0, "No se observó la reutilización de cálculos")
            if restricted:
                live = [s for s in session["cpu"] if phase["start_ms"] <= s["ms"] <= phase["end_ms"]]
                if any(s.get("mask") != target or s.get("core") not in target for s in live):
                    session["mask_valid"] = False
                if not session["mask_valid"]:
                    print("No se pudo confirmar la restricción de CPU. Se omite esta comparación.")
                    return False
            print(
                "Controles correctos",
                len(phase["cases"]),
                "· bilingüe (mediana)",
                phase["summary"]["bilingüe"]["median_ms"],
                "ms",
            )
            save()
            if label in ("fondo", "apagada"):
                for cpus, stats in phase["bilingual_by_cpu"].items():
                    print(
                        "  CPU",
                        cpus,
                        "·",
                        stats["count"],
                        "comparaciones · mediana",
                        stats["median_ms"],
                        "ms",
                    )
                notify()
        session["complete"] = True
        return True
    finally:
        stop.set()
        th.join(2)
        if p.poll() is None:
            p.terminate()
        try:
            p.wait(10)
        except subprocess.TimeoutExpired:
            p.kill()
            p.wait()
        p.stdout.close()
        session["exit_code"] = p.returncode
        if p.returncode not in (0, 78) and data["wake_requested"]:
            print("Cierre inesperado. Comprueba el Wake Lock en la notificación de Termux.")
        save()


def comparison(data):
    ab = {}
    for session in data["sessions"]:
        if (
            not session["complete"]
            or not session["mask_valid"]
            or session["reuse"]
            or session["exit_code"] != 0
        ):
            continue
        for p in session["phases"]:
            if p["label"] == "consultas nuevas":
                ab[session["version"]] = p
    if set(ab) != {33, 34}:
        return dict(valid=False, reason="Falta un par V33b/V34 validado en las tres CPU")
    a, b = ab[33], ab[34]
    ids = lambda p: [(r["case"], r["output_sha256"]) for r in p["cases"]]
    if ids(a) != ids(b):
        return dict(valid=False, reason="Respuestas distintas", outputs_equal=False)
    results = {}
    for label in a["summary"]:
        old = a["summary"][label]["median_ms"]
        new = b["summary"][label]["median_ms"]
        results[label] = dict(
            v33b_ms=old, v34_ms=new, reduction_percent=round(100 * (1 - new / old), 1) if old else None
        )
    return dict(valid=True, outputs_equal=True, results=results)


def main():
    print("Deja el teléfono sin cargador y mantén Termux visible hasta el aviso.")
    wake = False
    if shutil.which("termux-wake-lock") and shutil.which("termux-wake-unlock"):
        print("Wake Lock ayuda a evitar la suspensión y puede aumentar el consumo.")
        wake = (
            input(
                "Si ya tienes uno, pulsa Enter. Para solicitarlo durante la prueba, escribe s y pulsa Enter. "
            )
            .strip()
            .lower()
            == "s"
        )
    path = Path("/sdcard/Download")
    if not os.access(path, os.W_OK):
        path = Path.home()
    with tempfile.NamedTemporaryFile(dir=path, prefix="DEM-Android-V34-", suffix=".json", delete=False) as f:
        dest = Path(f.name)
    data = dict(
        schema="DEM-Android-V34",
        engine=34,
        dem_sha256=hashlib.sha256((root / "dem").read_bytes()).hexdigest(),
        sessions=[],
        complete=False,
        labels="manual",
        wake_requested=wake,
        topology=topology(),
        reference=(root / "ref33").is_file(),
    )

    def save():
        with tempfile.NamedTemporaryFile(dir=path, mode="w", encoding="utf8", delete=False) as f:
            json.dump(data, f, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
        Path(f.name).replace(dest)

    print("Informe", dest)
    save()
    try:
        env = prepare(wake, data)
        start = ("inicio", 0, [[cases[i] for i in (1, 0, 2, 3)]])
        novel = ("consultas nuevas", 0, novel_blocks())
        compare = [start, novel]
        pin = len(data["topology"]["selected"]) == 3
        if pin:
            print(
                "El lanzador intentará limitar solo las sesiones de prueba a las CPU",
                data["topology"]["selected"],
            )
            if data["reference"]:
                pin = session_test(data, env, save, 33, True, False, compare)
            if pin:
                pin = session_test(data, env, save, 34, True, False, compare)
        if not pin:
            print("Sin tres CPU pequeñas confirmadas. Continúo con las disponibles.")
        data["comparison"] = comparison(data)
        if data["comparison"]["valid"]:
            stat = data["comparison"]["results"]["bilingüe"]
            print("Mediana bilingüe con tres CPU · V33b", stat["v33b_ms"], "ms · V34", stat["v34_ms"], "ms")
        else:
            print("Comparación pendiente ·", data["comparison"]["reason"])
        # A separate process keeps cache hits out of both A/B and sustained tests.
        warm = [start, ("repetidas", 0, [cases] * 6)]
        if not session_test(data, env, save, 34, pin, True, warm):
            session_test(data, env, save, 34, False, True, warm)
        print("\nPrueba sostenida con la caché nueva desactivada para medir el trabajo completo.")
        natural = [
            start,
            ("frente", 45, [cases]),
            ("fondo", 45, [cases]),
            ("apagada", 180, [cases]),
            ("recuperación", 45, [cases]),
        ]
        session_test(data, env, save, 34, False, False, natural)
        data["complete"] = True
        data["passed"] = data["comparison"].get("outputs_equal") is not False and all(
            s["exit_code"] in (0, 78) for s in data["sessions"]
        )
        print(
            "Fin de la prueba."
            if data["passed"]
            else "Revisa el informe. Se detectó una diferencia o cierre inesperado."
        )
    except (KeyboardInterrupt, EOFError):
        data["stop"] = "interrupción"
        print("Prueba interrumpida.")
    except Exception as error:
        data["stop"] = str(error)[:200] if isinstance(error, RuntimeError) else type(error).__name__
        print("Se detuvo la prueba.", data["stop"])
    finally:
        save()
        print("Informe guardado en", dest)
    return 0 if data.get("passed") else 1


def novel_blocks():
    # Fixed short variants to exercise exactly the same route and models.
    # These are throughput probes, not a semantic accuracy dataset.
    subjects = [
        "La niña",
        "La mujer",
        "El hombre",
        "El gato",
        "El perro",
        "Mi hermano",
        "La abuela",
        "El bebé",
        "Mi padre",
        "Mi amiga",
    ]
    attrs = [
        ("blanca", "white"),
        ("verde", "green"),
        ("azul", "blue"),
        ("negra", "black"),
        ("amarilla", "yellow"),
        ("pequeña", "small"),
        ("grande", "big"),
        ("hermosa", "beautiful"),
        ("nueva", "new"),
        ("vieja", "old"),
    ]
    return [
        [
            (
                "bilingüe",
                f"Compara «{who} duerme.» y «{who} descansa.»",
                "Sí,",
                "en español e inglés · tres modelos",
            ),
            ("traducción", f"Traduce al inglés: La casa es {attr}.", answer, "Traducción local"),
        ]
        for who, (attr, answer) in zip(subjects, attrs)
    ]


if __name__ == "__main__":
    import sys

    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    raise SystemExit(main())
