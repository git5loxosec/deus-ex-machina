"""Regresión de interpretación en procesos independientes. Solo loopback y datos sintéticos."""
import json
import subprocess
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from conversation import BIN, settings, last

MEMORIES = [
    ("presupuesto", "costos"), ("vehículo", "automóvil"), ("médico", "doctor"),
    ("trabajo", "empleo"), ("alquiler", "renta"), ("libro", "novela"),
    ("perro", "mascota"), ("avión", "aeronave"), ("idioma", "lengua"),
    ("música", "canciones"),
]


def session(tmp):
    env = settings(tmp)

    def query(q, expected="done", project="principal"):
        result = subprocess.run([BIN, "--project", project, "-q", q], env=env, cwd=tmp,
                                capture_output=True, text=True, timeout=20)
        if q.startswith(":new "):
            assert result.returncode == 0, result.stderr
            return
        r = last(Path(tmp)/"work/projects"/project)
        assert r["prompt"] == q and r["status"] == expected, (q, result.stderr, r["prompt"], r["reply"])
        assert (result.returncode != 0) == (expected == "failed"), result.stderr
        return r
    return query


def recall(compare=False):
    with tempfile.TemporaryDirectory() as tmp:
        query = session(tmp)
        if not compare:
            assert "Model2Vec" in query(":status")["reply"]
        for i, (word, _) in enumerate(MEMORIES):
            query(f"Recuerda que la referencia de {word} es pista{i:02}")
        cases = MEMORIES + [("presupuesto", "presupuetso")]
        hits = []
        for i, (word, alias) in enumerate(cases):
            r = query("¿Qué recuerdas sobre "+alias+"?")
            assert r["rounds"] == 0 and not r["ticket"] and not r["steps"]
            ok = f"pista{i % len(MEMORIES):02}" in r["reply"].split("\n\n")[0]
            print(alias, word, "OK" if ok else r["reply"][:90])
            hits.append(ok)
        print("Primer resultado correcto", sum(hits), "/", len(hits), flush=True)
        assert compare or all(hits)
        assert "pista00" in query(":recordar presupuesto")["reply"]
        assert "No encontré" in query(":recordar volcanes")["reply"]
        query(":new Isla")
        assert "No encontré" in query(":recordar doctor", project="isla")["reply"]


def provider():
    requests = []
    replies = []

    class Stub(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_POST(self):
            body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            requests.append((body["generationConfig"], json.loads(body["contents"][0]["parts"][0]["text"])))
            if not replies:
                self.send_error(500)
                return
            plan = replies.pop(0)
            if isinstance(plan, int):
                self.send_error(plan, "responseJsonSchema unsupported" if plan == 400 else "No disponible")
                return
            data = json.dumps({"candidates": [{"content": {"parts": [{"text": json.dumps(plan)}]}}]}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

    def plan(intent="consulta", answer="Resultado de ejemplo.", actions=None):
        return dict(intent=intent, goal="Lectura", answer=answer, actions=actions or [], more=False)

    with tempfile.TemporaryDirectory() as tmp, ThreadingHTTPServer(("127.0.0.1", 0), Stub) as mock:
        threading.Thread(target=mock.serve_forever, daemon=True).start()
        query = session(tmp)
        cfg = Path(tmp)/"cfg/dem/config.toml"
        cfg.parent.mkdir(parents=True)
        cfg.write_text('[providers.gemini]\nenabled=true\nmodel="prueba"\napi_key="simulada"\n'
                       f'endpoint="http://127.0.0.1:{mock.server_port}"\n')
        try:
            for i, (word, _) in enumerate(MEMORIES):
                query(f"Recuerda que la referencia de {word} es pista{i:02}")
            replies.append(plan())
            query("Localiza la partida de costos")
            config, body = requests[-1]
            assert "intent" in config["responseJsonSchema"]["required"]
            assert "pista00" in str(body["contexto"]["relevantes"]), body["contexto"]["relevantes"]
            assert len(requests) == 1
            print("OK · memoria semántica más antigua que los cinco turnos recientes en una llamada")

            detail = plan("aclaracion", "Indica el año que deseas comparar.")
            replies.extend([detail, detail, plan()])
            vehicle = query("Compara el vehículo azul", "waiting")
            separate = query("Compara el alquiler del taller", "waiting")
            assert not separate["resume_id"]
            query(":status")
            resumed = query("Volvamos al automóvil")
            assert resumed["resume_id"] == vehicle["id"] and resumed["origin"] == vehicle["prompt"]
            assert requests[-1][1]["reanudacion"]["pregunta"] == detail["answer"]
            assert not requests[-1][1]["tarea"]["puede_editar_studio"]
            print("OK · recuperar el tema anterior por significado con otra tarea pendiente")

            replies.extend([detail, detail, plan()])
            first = query("Compara el presupuesto escolar", "waiting")
            second = query("Compara el presupuesto deportivo", "waiting")
            options = query("Retoma lo de costos")
            assert options.get("choices") == [second["id"], first["id"]] and options["rounds"] == 0, options
            assert query("La segunda")["resume_id"] == first["id"]
            assert not replies
            print("OK · desambiguación por número sin conceder permisos")

            replies.extend([plan("propuesta", "Hay una alternativa con tres columnas."), plan()])
            offer = query("¿Qué alternativas existen para ordenar las fichas?")
            assert query("Haz eso mismo")["resume_id"] == offer["id"]
            assert requests[-1][1]["reanudacion"]["propuesta_previa"] == offer["reply"]
            replies.extend([503, plan()])
            failed = query("Compara los horarios del ferry", "failed")
            assert query("Adelatne")["resume_id"] == failed["id"]
            assert not replies
            print("OK · propuesta y reintento con error de teclado sin repetir tras un 503")

            replies.extend([400, plan()])
            query("Resume los apuntes de ayer")
            assert "responseJsonSchema" in requests[-2][0] and "responseJsonSchema" not in requests[-1][0]
            replies.extend([plan("cambio", "Listo.")]*2)
            false = query("Déjamelo organizado por meses", "failed")
            assert false["evidence"] == "Sin cambios" and not false["ticket"]
            edit = [{"tool": "write_file", "path": "intruso.txt", "content": "prueba"}]
            replies.extend([plan("consulta", actions=edit), plan()])
            safe = query("Examina la distribución")
            assert safe["rounds"] == 2 and not safe["ticket"] and not safe["steps"]
            assert not (Path(tmp)/"work/projects/principal/intruso.txt").exists()
            assert not replies
            print("OK · compatibilidad, cambio sin evidencia y consulta sin escritura")
        finally:
            mock.shutdown()


if __name__ == "__main__":
    recall()
    provider()
