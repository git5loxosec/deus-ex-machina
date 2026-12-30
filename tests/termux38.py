"""V38. Instrumentation only. Rust handles all inference and CPU affinity."""

import hashlib, json, os, sys, subprocess, tempfile, time, statistics, math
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


BOUND = "Comparación local en español · tres modelos · decisión por límites"
FULL = "Comparación local en español e inglés · tres modelos"
EXPECTED_ROUTES = (
    BOUND,
    FULL,
    "Comparación local en español e inglés · E5 y tres clasificadores en ambos órdenes",
)


def sha(text):
    return hashlib.sha256(text.encode("utf8")).hexdigest()


def same(a, b):
    if not (a["ok"] and b["ok"] and a["case"] == b["case"] and a["query_sha256"] == b["query_sha256"]):
        return False
    return all(a[k] == b[k] for k in ("answer_sha256", "output_sha256"))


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
        self.version = version
        self.call("info", auth=False)
        info = self.call("info")
        require(info.get("nx_mobile", {}).get("revision") == version, "Revisión de motor incorrecta")
        require(
            info.get("nx_bilingual") and info["hce"]["local_only"] and info["providers"] == [],
            "Modo local no verificado",
        )

        self.inline = (
            version in (37, 38) and not info["nx_mobile"]["counters"]["inference"]["reference36"]
        )

    def call(self, path, q=None, auth=True, wait_ms=0):
        body = {"query": q}
        if wait_ms:
            body["wait_local_ms"] = wait_ms
        h = http.client.HTTPConnection("127.0.0.1", self.port, timeout=25)
        try:
            headers = {"Content-Type": "application/json"}
            if auth:
                headers["Authorization"] = "Bearer " + self.key
            h.request(
                "POST" if q else "GET",
                "/api/" + path,
                json.dumps(body, ensure_ascii=False).encode() if q else None,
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
        active = time.monotonic()
        t0 = clock()
        path = "projects/principal/"
        intent = self.call(path + "intent", q)
        require(intent["kind"] == "local" and intent["target"] == "principal", "Ruta incorrecta")
        t1 = clock()
        job = self.call(path + "chat", q, wait_ms=1200 if self.inline else 0)
        t2 = clock()
        require(job["target"] == "principal" and job.get("run") is not None, "Proyecto incorrecto")
        direct = job.get("local_result")
        if direct is not None:
            require(self.inline and direct.get("id") == job["run"], "Respuesta de otra tarea")
        while clock() - t0 < 90:
            if direct is None:
                # Both engines use event notification for an unfinished task.
                # Do not insert a fixed polling delay into the reference.
                self.call(path + "wait")
                state = self.call(path + "state")
                r = next((x for x in state["runs"] if x["id"] == job["run"]), None)
                rss = state.get("info", {}).get("rss_kb")
            else:
                r = direct
                rss = job.get("rss_kb")
            received = clock()
            active_ms = (time.monotonic() - active) * 1000
            if r and r["status"] in ("failed", "done", "stopped", "waiting", "partial", "pending"):
                require(
                    r["provider"] == "Local" and r["prompt"] == q and r["steps"] == [],
                    "Acción inesperada",
                )
                wall = round((received - t0) * 1000, 3)
                engine = r.get("elapsed_ms")
                require(type(engine) in (int, float) and engine >= 0, "Tiempo de motor inválido")
                reply = r.get("reply") or ""
                route = r.get("evidence") or ""
                bounded = route == BOUND
                ok = (
                    r["status"] == "done"
                    and answer in (r.get("reply") or "")
                    and (evidence in route or (bounded and name == "bilingüe"))
                )
                digest = hashlib.sha256(
                    json.dumps([r.get("reply"), r.get("evidence")], ensure_ascii=False).encode()
                ).hexdigest()
                return dict(
                    case=name,
                    output_sha256=digest,
                    start_ms=start,
                    query_sha256=sha(q),
                    evidence=route if route in EXPECTED_ROUTES else None,
                    bounded=bounded,
                    answer_sha256=sha(
                        reply if name.startswith("traducción") else reply.removesuffix("\n\n" + route)
                    ),
                    wall_ms=wall,
                    monotonic_ms=round(active_ms, 3),
                    suspend_estimate_ms=clock_gap(wall, active_ms),
                    engine_ms=engine,
                    outside_engine_ms=round(wall - engine, 3),
                    intent_ms=round((t1 - t0) * 1000, 3),
                    chat_ms=round((t2 - t1) * 1000, 3),
                    read_ms=round((received - t2) * 1000, 3),
                    inline=direct is not None,
                    accepted_us=job.get("accepted_us"),
                    completed_us=job.get("completed_us"),
                    ok=ok,
                    rss_kb=rss,
                )
            require(direct is None, "Resultado inmediato incompleto")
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
        lines = [
            "#!" + str(prefix / "bin/sh"),
            "set -eu",
            "unset XDG_CONFIG_HOME LD_LIBRARY_PATH LD_PRELOAD",
        ]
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
        DEM_NX_PREFLIGHT="1",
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
        print(
            "No se confirmó la descarga de batería. Si estás cargando, desconecta el cable para medirla."
        )
    if probe(env, "sesión aislada", data):
        data["api_mode"] = "direct"
        return env
    compat = bridge(env)
    if probe(compat, "cliente de Termux", data):
        data["api_mode"] = "compat"
        return compat
    raise RuntimeError(
        "Termux respondió, pero falló el cliente aislado. Conserva el informe de diagnóstico."
    )


def summarize(rows):
    summary = {}
    for name in sorted({r["case"] for r in rows}):
        a = sorted(
            x["engine_ms"] for x in rows if x["case"] == name and type(x["engine_ms"]) in (int, float)
        )
        if a:
            summary[name] = dict(
                count=len(a),
                median_ms=statistics.median(a),
                p95_ms=a[math.ceil(0.95 * len(a)) - 1],
                max_ms=a[-1],
                at_least_500=sum(x >= 500 for x in a),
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
        raw = subprocess.check_output(
            [str(root / "eco38"), "--probe"], timeout=8, stderr=subprocess.DEVNULL
        )
        return json.loads(raw)
    except (OSError, ValueError, subprocess.SubprocessError):
        return dict(selected=[], source=None)


def launch(env, version, restricted, reuse, index):
    name = "dem" if version == 38 else "ref37"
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
    cmd = [str(root / "eco38"), name] if restricted else [str(root / name), "--serve", "-w", "0"]
    return subprocess.Popen(
        cmd,
        cwd=home,
        env=env,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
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
        scope="teléfono completo",
        observed_ms=samples[-1]["ms"] - samples[0]["ms"],
        samples=len(samples),
    )
    for k in ("charge_counter", "percent"):
        x = a.get(k)
        y = b.get(k)
        if type(x) in (int, float) and type(y) in (int, float) and x >= y:
            result["delta_" + k] = x - y
    return result if len(result) > 3 else None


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


def varied_cases():
    # Diverse, fresh probes are reported separately as well as in the total.
    return [
        (
            "roles",
            "Compara «La médica llamó al profesor.» y «El profesor llamó a la médica.»",
            "No,",
            "cambio puntual",
        ),
        (
            "traducción libre",
            "Traduce al inglés: Tengo tres libros y dos mapas.",
            "books",
            "Traducción local",
        ),
        (
            "cantidad",
            "Compara «El taller usa 3 tornillos y 5 tuercas.» y «El taller usa 5 tornillos y 3 tuercas.»",
            "No,",
            "cambio puntual",
        ),
        (
            "equivalencia",
            "Compara «La asamblea fue presidida por Marta.» y «Marta presidió la asamblea.»",
            "Sí,",
            "relación equivalente",
        ),
        (
            "traducción libre",
            "Traduce al inglés: ¿Dónde está la estación de tren?",
            "station",
            "Traducción local",
        ),
        (
            "dirección",
            "Compara «El tren viaja de Madrid a Bilbao.» y «El tren viaja de Bilbao a Madrid.»",
            "No,",
            "cambio puntual",
        ),
        (
            "semántica",
            "Compara «Una niña recoge fruta de la huerta.» y «El autobús cambió de horario esta tarde.»",
            "No,",
            "E5",
        ),
        (
            "traducción libre",
            "Traduce al inglés: El bosque está lleno de aves.",
            "birds",
            "Traducción local",
        ),
        (
            "estado",
            "Compara «El permiso sigue vigente.» y «El permiso sigue vencido.»",
            "No,",
            "cambio puntual",
        ),
        (
            "paráfrasis",
            "Compara «Los pájaros cantan.» y «Las aves están cantando.»",
            "Sí,",
            "Comparación local",
        ),
    ]


def fresh():
    return [case for block in novel_blocks() for case in block] + varied_cases()


def times(rows):
    def stats(field):
        a = sorted(
            r[field]
            for r in rows
            if type(r.get(field)) in (float, int) and math.isfinite(r[field]) and r[field] >= 0
        )
        return (
            dict(
                count=len(a),
                median_ms=statistics.median(a),
                p95_ms=a[math.ceil(0.95 * len(a)) - 1],
                max_ms=max(a),
                under_500=sum(x < 500 for x in a),
                under_750=sum(x < 750 for x in a),
            )
            if a
            else dict(count=0, under_500=0, under_750=0)
        )

    return {f: stats(f) for f in ("wall_ms", "engine_ms")}


def clock_gap(wall, active):
    return round(max(0.0, wall - active), 3) if hasattr(time, "CLOCK_BOOTTIME") else None


def clock_summary(rows):
    values = [r["suspend_estimate_ms"] for r in rows if r.get("suspend_estimate_ms") is not None]
    return dict(
        samples=len(values),
        estimated_ms=round(sum(values), 3) if values else None,
        over_20_ms=sum(x >= 20 for x in values),
        max_ms=max(values, default=None),
    )


def breakdown(rows):
    late = [r for r in rows if type(r.get("wall_ms")) in (int, float) and r["wall_ms"] >= 500]
    return dict(
        late_wall=len(late),
        late_engine=sum(r["engine_ms"] >= 500 for r in late),
        late_delivery=sum(0 <= r["engine_ms"] < 500 for r in late),
        under_500=sum(r["wall_ms"] < 500 for r in rows),
        panel_ms=round(sum(r.get("panel_us", 0) for r in late) / 1000, 3),
        early_reverse=sum(r.get("early_reverse", 0) for r in rows),
        unused_reverse=sum(r.get("unused_reverse", 0) for r in rows),
        by_case={
            name: times([r for r in rows if r["case"] == name])
            for name in sorted({x["case"] for x in rows})
        },
    )


def power_state(text):
    if re.search(r"permission denial|securityexception|permission denied", text, re.I):
        return "unknown"
    states = re.findall(r"^\s*Display Power:\s*state=([A-Z_]+)\s*$", text, re.M)
    if len(states) != 1:
        return "unknown"
    if states[0] == "OFF":
        return "off"
    return "other" if states[0] in ("ON", "DOZE", "DOZE_SUSPEND", "ON_SUSPEND", "VR") else "unknown"


def screen_sample(data, label):
    if not data.get("screen_requested") or data.get("screen_unavailable"):
        return
    try:
        p = subprocess.run(
            ["/system/bin/dumpsys", "power"],
            capture_output=True,
            timeout=1.5,
            stdin=subprocess.DEVNULL,
            check=False,
        )
        state = power_state(p.stdout.decode("utf-8", "replace")) if p.returncode == 0 else "unknown"
    except (OSError, subprocess.SubprocessError):
        state = "unknown"
    # Do not keep any output of the Android system service.
    data.setdefault("screen_samples", []).append(dict(ms=ms(), point=label, state=state))
    if state == "unknown":
        data["screen_unavailable"] = True


def screen_status(data):
    probes = data.get("screen_samples", [])
    if any(p["state"] == "other" for p in probes):
        return "contradictoria"
    if data.get("screen_off_manual") is True:
        return "manual"
    expected = [
        f"{n}-{phase}"
        for n in range(1, 5)
        for phase in (
            ("inicio", "nuevas", "fin") if n in (1, 4) else ("inicio", "nuevas", "repetidas", "fin")
        )
    ]
    if (
        data.get("screen_requested")
        and [p["point"] for p in probes] == expected
        and all(p["state"] == "off" for p in probes)
    ):
        return "muestreada"
    return "sin confirmar"


def session_test(data, env, save, reference, restricted):
    version = 37 if reference else 38
    reuse = not reference
    target = data["topology"]["selected"] if restricted else []
    s = dict(
        version=version,
        role="referencia" if reference else "V38",
        target=target,
        mask_valid=True if restricted else None,
        reuse=reuse,
        native=[],
        cpu=[],
        phases=[],
        transitions=[],
        complete=False,
    )
    data["sessions"].append(s)
    print("\n", s["role"], "·", "CPU " + str(target) if target else "sin restricción confirmada")
    save()
    launched = clock()
    p = launch(env, version, restricted, reuse, len(data["sessions"]))
    stop = threading.Event()
    th = threading.Thread(target=monitor, args=(p.pid, stop, s), daemon=True)
    th.start()
    try:
        try:
            api = Studio(p, version)
            s["studio_ready_ms"] = round((clock() - launched) * 1000, 3)
        except RuntimeError:
            if restricted and p.poll() is None:
                try:
                    p.wait(1)
                except subprocess.TimeoutExpired:
                    pass
            if restricted and p.returncode == 78:
                s.update(mask_valid=False, reason="Android no autorizó los núcleos")
                return False
            raise
        phases = [("inicio", [cases[i] for i in (1, 0, 2, 3)]), ("nuevas", fresh())]
        if not reference:
            phases.append(("repetidas", cases * 4))
        for label, probes in phases:
            screen_sample(data, f"{len(data['sessions'])}-{label}")
            phase = dict(label=label, initial_sample=api.counters()["samples"], start_ms=ms(), cases=[])
            print("Fase", label, "·", len(probes), "controles")
            s["phases"].append(phase)
            prev = api.counters()["inference"]
            saved = ms()
            for idx, case in enumerate(probes):
                row = api.query(case)
                if label == "inicio" and idx == 0:
                    s["launch_to_first_ms"] = round((clock() - launched) * 1000, 3)
                phase["cases"].append(row)
                c = record(api, s, phase)
                row["effective"] = c["effective"]
                if restricted:
                    row["observed_mask"] = mask(worker(Path("/proc") / str(p.pid)))
                    if row["observed_mask"] != target:
                        s["mask_valid"] = False
                if label == "inicio" and idx == 0:
                    require(c["loaded"] == ["marian"], "Carga inesperada al traducir")
                inf = c["inference"]
                require(inf["reuse"] == reuse, "Política de cálculo incorrecta")
                row["hits"] = sum(inf[k] - prev[k] for k in ("pair_hits", "mt_hits", "e5_hits"))
                for k in (
                    "verified_tokens",
                    "full_retries",
                    "bounded_pairs",
                    "balanced_panels",
                    "parallel_loads",
                    "cold_three",
                    "early_reverse",
                    "unused_reverse",
                    "tiled_projections",
                    "split_projections",
                    "serial_projections",
                    "projection_us",
                    "parallel_comparators",
                    "contiguous_blocks",
                    "in_place_decoder",
                    "load_us",
                    "direct_us",
                    "panel_us",
                    "translations_us",
                    "english_us",
                ):
                    row[k] = inf.get(k, 0) - prev.get(k, 0)
                if reference:
                    require(row["hits"] == 0, "La referencia reutilizó un cálculo")
                if row["bounded"]:
                    require(row["bounded_pairs"] == 1, "Ruta de límites sin evidencia")
                prev = inf
                if ms() - saved >= 5000 or not row["ok"]:
                    save()
                    saved = ms()
            rows = phase["cases"]
            phase.update(end_ms=ms(), summary=summarize(rows), times=times(rows))
            phase["discharge"] = discharge(phase, s)
            if label == "nuevas":
                phase["inline_count"] = sum(r["inline"] for r in rows)
                phase["slowest"] = max(range(1, len(rows) + 1), key=lambda n: rows[n - 1]["wall_ms"])
                phase["previous_hotspots"] = {str(i): rows[i - 1]["wall_ms"] for i in (9, 15, 30)}
                phase["stages_us"] = {
                    k: sum(r[k] for r in rows)
                    for k in ("load_us", "direct_us", "panel_us", "translations_us", "english_us")
                }
                phase["by_case"] = {
                    name: times([r for r in rows if r["case"] == name])
                    for name in sorted({r["case"] for r in rows})
                }
                phase["without_hits"] = times([r for r in rows if r["hits"] == 0])
                phase["original_20"] = times(rows[:20])
                phase["additional_10"] = times(rows[20:])
                phase["with_bound"] = times([r for r in rows if r["bounded"]])
                phase["full_bilingual"] = times(
                    [r for r in rows if not r["bounded"] and r["case"] == "bilingüe"]
                )
            if label == "repetidas":
                ref = {x["case"]: x for x in s["phases"][0]["cases"]}
                phase["same"] = all(same(ref[r["case"]], r) for r in rows)
                phase["reuse_observed"] = inf["pair_hits"] > 0 and inf["mt_hits"] > 0
            if restricted:
                live = [x for x in s["cpu"] if phase["start_ms"] <= x["ms"] <= phase["end_ms"]]
                phase["cpu_samples"] = len(live)
                if any(x.get("mask") != target or x.get("core") not in target for x in live):
                    s["mask_valid"] = False
            print("Correctos", sum(r["ok"] for r in rows), "/", len(rows))
            save()
        screen_sample(data, f"{len(data['sessions'])}-fin")
        s["complete"] = True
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
        s["exit_code"] = p.returncode
        if p.returncode not in (0, 78) and data["wake_requested"]:
            print("Comprueba el bloqueo de suspensión en la notificación de Termux.")
        save()


def evaluate(data):
    completed = [s for s in data["sessions"] if s["complete"]]
    require([s["role"] for s in completed] == ["referencia", "V38"], "Falta una sesión")
    ref, new = completed
    a, b = [s["phases"][1]["cases"] for s in completed]
    plan = [sha(c[1]) for c in fresh()]
    require(
        all([r["query_sha256"] for r in rows] == plan for rows in (a, b))
        and len(set(plan)) == len(plan),
        "Cambió el banco de consultas",
    )
    diff = [i + 1 for i, (old, now) in enumerate(zip(a, b)) if not same(old, now)]
    repeated = new["phases"][2]
    warm_equal = all(
        same(x, y) for x, y in zip(ref["phases"][0]["cases"], new["phases"][0]["cases"], strict=True)
    )
    passed = (
        new.get("version") == 38
        and not diff
        and len(repeated["cases"]) == 16
        and len(new["phases"][0]["cases"]) == 4
        and warm_equal
        and repeated["same"]
        and repeated["reuse_observed"]
        and all(
            s["exit_code"] == 0 and all(r["ok"] for p in s["phases"] for r in p["cases"])
            for s in completed
        )
    )
    cpus = data["topology"]["selected"]
    masks = len(set(cpus)) == 3 and all(
        s["mask_valid"] and s["target"] == cpus and s["phases"][1]["cpu_samples"] > 0 for s in completed
    )
    no_hits = all(r["hits"] == 0 for r in a + b)
    total = times(b)
    fast = all(m["count"] == m["under_500"] == len(plan) for m in total.values())
    return dict(
        controls_ok=passed,
        mismatches=diff,
        initial_same=warm_equal,
        equal_outputs=sum(x["output_sha256"] == y["output_sha256"] for x, y in zip(a, b)),
        equivalent_answers=sum(same(x, y) for x, y in zip(a, b)),
        count=len(plan),
        three_cpus=bool(masks),
        no_reuse_on_fresh=no_hits,
        all_under_500=fast,
        missed=[
            i
            for i, x in enumerate(b, 1)
            if any(
                type(x.get(k)) not in (float, int) or not (0 <= x[k] < 500)
                for k in ("wall_ms", "engine_ms")
            )
        ],
        original_reference=ref.get("version") == 37,
        cold=times(new["phases"][0]["cases"]),
        reference=times(a),
        v38=total,
        goal_met=bool(
            passed
            and ref.get("version") == 37
            and masks
            and no_hits
            and fast
            and screen_status(data) in ("manual", "muestreada")
        ),
    )


def aggregate(data):
    # Two independent pairs. Reverse the second to compare the same roles.
    sessions = [s for s in data["sessions"] if s["complete"]]
    require([s["version"] for s in sessions] == [37, 38, 38, 37], "Orden o sesiones incompletas")
    rounds = [evaluate(dict(data, sessions=[sessions[i], sessions[j]])) for i, j in ((0, 1), (3, 2))]

    def rows(version, phase):
        return [r for s in sessions if s["version"] == version for r in s["phases"][phase]["cases"]]

    a, b = rows(37, 1), rows(38, 1)

    def stable(items):
        n = len(items) // 2
        return all(same(x, y) for x, y in zip(items[:n], items[n:], strict=True))

    starts = [s.get("launch_to_first_ms") for s in sessions if s["version"] == 38]
    consistent = all(stable(rows(v, p)) for v in (37, 38) for p in (0, 1)) and stable(rows(38, 2))
    return dict(
        rounds=rounds,
        screen_status=screen_status(data),
        launch_to_first_ms=starts,
        reference_launch_to_first_ms=[
            s.get("launch_to_first_ms") for s in sessions if s["version"] == 37
        ],
        including_startup_met=consistent
        and all(t["goal_met"] for t in rounds)
        and all(type(t) in (float, int) and 0 <= t < 500 for t in starts)
        and all(
            m["under_500"] == len(items)
            for items in (rows(38, 0), rows(38, 2))
            for m in times(items).values()
        ),
        breakdown=breakdown(b),
        clocks_new=clock_summary(b),
        clocks_startup=clock_summary(rows(38, 0)),
        clocks_startup_v37=clock_summary(rows(37, 0)),
        controls_ok=consistent and all(t["controls_ok"] for t in rounds),
        consistent=consistent,
        goal_met=consistent and all(t["goal_met"] for t in rounds),
        all_under_500=all(t["all_under_500"] for t in rounds),
        all_under_750=all(m["under_750"] == len(b) for m in times(b).values()),
        three_cpus=all(t["three_cpus"] for t in rounds),
        no_reuse_on_fresh=all(t["no_reuse_on_fresh"] for t in rounds),
        equivalent_answers=sum(t["equivalent_answers"] for t in rounds),
        equal_outputs=sum(t["equal_outputs"] for t in rounds),
        count=len(b),
        unique=len(fresh()),
        missed=[dict(round=n, case=i) for n, t in enumerate(rounds, 1) for i in t["missed"]],
        mismatches=[dict(round=n, case=i) for n, t in enumerate(rounds, 1) for i in t["mismatches"]],
        cold=times(rows(38, 0)),
        reference_cold=times(rows(37, 0)),
        repeated=times(rows(38, 2)),
        translations=times([r for r in b if r["case"].startswith("traducción")]),
        reference_translations=times([r for r in a if r["case"].startswith("traducción")]),
        reference=times(a),
        v38=times(b),
    )


def run(data, env, save):
    pin = len(data["topology"]["selected"]) == 3
    if data.get("screen_requested"):
        data["screen_signal_ms"] = ms()
        print(
            "AHORA · Apaga la pantalla en los próximos 15 segundos. Espera la vibración final.",
            flush=True,
        )
        save()
        time.sleep(15)
    for idx, reference in enumerate([True, False, False, True], 1):
        print(f"Sesión {idx}/4 · V{37 if reference else 38}", flush=True)
        if not session_test(data, env, save, reference, pin):
            print("Android limitó las CPU. Continúo sin certificar la afinidad.")
            pin = False
            require(session_test(data, env, save, reference, False), "No se pudo iniciar el motor")
    data["labels"] = screen_status(data)
    data["comparison"] = aggregate(data)
    data["passed"] = data["comparison"]["controls_ok"]
    data["complete"] = True
    save()


def main():
    import argparse

    parser = argparse.ArgumentParser(description="Dos rondas automáticas sin conexión")
    parser.add_argument(
        "--pantalla",
        action="store_true",
        help="Avisar antes de apagar la pantalla y confirmar al final",
    )
    parser.add_argument(
        "--wake", action="store_true", help="Solicitar bloqueo de suspensión solo si no hay uno previo"
    )
    parser.add_argument(
        "--auto",
        action="store_true",
        help="Sin preguntas, incluso si no hay información del estado de la pantalla",
    )
    parser.add_argument("--sin-pantalla", action="store_true", help="Omitir el aviso de pantalla")
    options = parser.parse_args()
    if options.sin_pantalla and options.pantalla:
        parser.error("Elige un solo modo de pantalla")
    options.pantalla = not options.sin_pantalla
    wake = options.wake
    if wake:
        print("Bloqueo temporal solicitado. Puede aumentar el consumo.")
        if not (shutil.which("termux-wake-lock") and shutil.which("termux-wake-unlock")):
            parser.error("No están disponibles los controles de suspensión.")
    print("Dos rondas locales, cuatro sesiones aisladas. No necesitas pulsar Enter entre fases.")
    if options.pantalla:
        print("Espera el aviso AHORA antes de apagar la pantalla.")
    path = Path("/sdcard/Download")
    if not os.access(path, os.W_OK):
        path = Path.home()
    with tempfile.NamedTemporaryFile(
        dir=path, prefix="DEM-Android-V38-", suffix=".json", delete=False
    ) as f:
        dest = Path(f.name)
    data = dict(
        schema="DEM-Android-V38",
        engine=38,
        dem_sha256=hashlib.sha256((root / "dem").read_bytes()).hexdigest(),
        sessions=[],
        complete=False,
        labels="pending" if options.pantalla else "unconfirmed",
        screen_samples=[],
        screen_requested=options.pantalla,
        wake_requested=wake,
        topology=topology(),
        reference=(root / "ref37").is_file(),
        ref37_sha256=(
            hashlib.sha256((root / "ref37").read_bytes()).hexdigest()
            if (root / "ref37").is_file()
            else None
        ),
    )

    def save():
        with tempfile.NamedTemporaryFile(dir=path, mode="w", encoding="utf8", delete=False) as f:
            json.dump(data, f, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
        Path(f.name).replace(dest)

    print("Informe", dest)
    data["screen_off_manual"] = None
    save()
    try:
        require(data["reference"], "Falta el motor V37 original")
        env = prepare(wake, data)
        run(data, env, save)
        print("Las cuatro sesiones terminaron. El informe ya está guardado.")
        if options.pantalla:
            notify()
            if screen_status(data) == "sin confirmar" and not options.auto and sys.stdin.isatty():
                try:
                    data["screen_off_manual"] = (
                        input(
                            "¿La pantalla se mantuvo apagada desde el aviso hasta el final? Solo s lo confirma. "
                        )
                        .strip()
                        .lower()
                        == "s"
                    )
                except EOFError:
                    pass
        data["labels"] = screen_status(data)
        result = aggregate(data)
        data["comparison"] = result
        print("Respuestas nuevas coincidentes", result["equivalent_answers"], "/", result["count"])
        print("Controles correctos" if result["controls_ok"] else "Revisa las diferencias del informe.")
        for k in ["reference", "v38"]:
            r = result[k]["wall_ms"]
            print(
                "Referencia" if k == "reference" else "V38",
                "· menos de 500 ms",
                r["under_500"],
                "/",
                r["count"],
                "· mediana",
                r["median_ms"],
                "ms · p95",
                r["p95_ms"],
                "ms · máximo",
                r["max_ms"],
                "ms",
            )
        print("Coincidencias exactas con explicación", result["equal_outputs"], "/", result["count"])
        print("Consultas nuevas sin reutilización", "sí" if result["no_reuse_on_fresh"] else "no")
        print("Pantalla apagada ·", result["screen_status"])
        print("V38 · desde el arranque hasta la primera respuesta (ms)", result["launch_to_first_ms"])
        print(
            "Suspensión estimada durante las consultas nuevas (ms)",
            result["clocks_new"]["estimated_ms"],
        )
        print(
            "Objetivo incluido el arranque",
            "cumplido" if result["including_startup_met"] else "pendiente",
        )
        if result["missed"]:
            print("Consultas fuera del objetivo", result["missed"])
        if not result["three_cpus"]:
            print("Sin tres CPU pequeñas verificadas.")
        if not result["no_reuse_on_fresh"]:
            print("Hubo resultados intermedios reutilizados. Se detallan aparte.")
        print(
            "Meta con modelos cargados cumplida según la evidencia de pantalla registrada."
            if result["goal_met"]
            else "No se ha confirmado la meta en todas las consultas."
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
    return 0 if data.get("passed") and not data.get("stop") else 1


if __name__ == "__main__":
    import sys

    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    raise SystemExit(main())
