"""Comprueba turnos en procesos separados, con proveedor HTTP simulado y sin claves."""
import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

BIN = Path(os.getenv("DEM_TEST_BIN", "target/debug/deus-ex-machina")).resolve()


def settings(tmp):
    env = {k: os.environ[k] for k in ("PATH", "LANG", "LD_LIBRARY_PATH", "TZ", "TERM") if k in os.environ}
    env.update(HOME=tmp, DEM_WORKSPACE=tmp+"/work", XDG_CONFIG_HOME=tmp+"/cfg", NO_PROXY="127.0.0.1")
    return env


def last(path):
    with sqlite3.connect(f"file:{path}/.presence/memory.db?mode=ro", uri=True) as db:
        return json.loads(db.execute("SELECT data FROM runs ORDER BY seq DESC LIMIT 1").fetchone()[0])


def terminal():
    requests = []

    class Model(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_POST(self):
            message = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            request = json.loads(message['prompt'])
            requests.append(request)
            n = len(requests)
            if n == 1:
                # El servidor pide esperar más que el presupuesto de reintento.
                self.send_response(503)
                self.send_header("Retry-After", "60")
                self.send_header("Content-Length", "0")
                self.end_headers()
                return
            plan = {"goal": "Prueba del índice", "actions": [], "answer": "Listo."}
            if n == 2:
                plan["answer"] = "La fuente indica el capítulo cuatro."
            if n == 3:
                plan["answer"] = "Necesito puede_editar_studio: true. ¿Quieres que proceda?"
            if n == 4:
                plan["answer"] = "¿Deseas que lo cree?"
            if n == 5:
                plan["actions"] = [{"tool": "read_file", "path": "extension.js"}]
            if n == 6:
                plan["actions"] = [{"tool": "patch_file", "path": "extension.js",
                                    "find": "export function mount", "replace": "// Índice\nexport function mount"}]
            data = json.dumps({"response": json.dumps(plan)}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

    with tempfile.TemporaryDirectory() as tmp, ThreadingHTTPServer(("127.0.0.1", 0), Model) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        env = settings(tmp)
        base = Path(tmp)/"work/projects"
        cfg = Path(tmp)/"cfg/dem/config.toml"
        cfg.parent.mkdir(parents=True)
        cfg.write_text(f'[providers.local]\nenabled=true\nmodel="prueba"\nendpoint="http://127.0.0.1:{server.server_port}"\n')

        def query(q, project="principal", target=None, status="done"):
            p = subprocess.run([BIN, "--project", project, "-q", q], env=env, cwd=tmp,
                               capture_output=True, text=True, timeout=22)
            r = last(base/(target or project))
            assert r["status"] == status and r["prompt"] == q, (p.stderr, r)
            assert (p.returncode != 0) == (status == "failed"), (p.stderr, r)
            return r

        try:
            books = query("¿Sabes estudiar libros?")
            assert "Biblioteca de estudio" in books["reply"]
            voice = query("¿Puedes hablarme por voz?")
            assert voice["goal"] == "Live Mode"
            print("Tiempo interno en el entorno de prueba (ms)", books["elapsed_ms"], voice["elapsed_ms"])
            root = query("¿Puedes crear un feature llamado Live Mode para hablar contigo?")
            assert root["goal"] == "Live Mode"
            prev = root
            for q in ["Dale", "La implementación de voz", "Hazlo tú", "Sí, confirmo", "Live Mode..."]:
                r = query(q)
                assert r["rounds"] == 0 and not r["steps"] and not r["ticket"] and r["goal"] == "Live Mode", r
                if q != "Live Mode...":
                    assert r["resume_id"] == prev["id"] and r["origin"] == root["prompt"], r
                prev = r
            assert not requests
            print("OK · lectura y voz entre reinicios, sin llamadas al proveedor", flush=True)

            failed = query("Identifica el capítulo donde aparece la brújula", status="failed")
            assert len(requests) == 1 and "503" in failed["reply"]
            query(":status")
            ok = query("Reintenta")
            assert ok["resume_id"] == failed["id"] and requests[-1]["reanudacion"]["objetivo"] == failed["prompt"]
            assert ok["evidence"] == "Respondida" and len(requests) == 2
            print("OK · objetivo conservado después de un 503", flush=True)

            studio = "dem-studio"
            change = "¿Puedes crear un nuevo feature de índice en tu interfaz?"
            blocked = query(change, target=studio, status="failed")
            assert len(requests) == 4 and blocked["evidence"] == "Sin cambios" and not blocked["ticket"]
            assert all(req["tarea"]["puede_editar_studio"] and req["tarea"]["cambio_solicitado"]
                       and req["proyecto"]["id"] == studio for req in requests[2:])
            assert "puede_editar_studio" not in blocked["reply"]
            pending = query("Adelante", project=studio, status="pending")
            assert pending["resume_id"] == blocked["id"] and pending["origin"] == change and pending["ticket"]
            assert len(requests) == 6 and requests[-1]["reanudacion"]["objetivo"] == change
            file = base/studio/"extension.js"
            assert "// Índice" not in file.read_text()
            denied = subprocess.run([BIN, "--project", studio, "-q", "Sí"], env=env, cwd=tmp,
                                    capture_output=True, text=True, timeout=12)
            assert denied.returncode != 0 and last(base/studio)["id"] == pending["id"]
            assert len(requests) == 6 and "// Índice" not in file.read_text()
            print("OK · una propuesta revisable sin bucles ni aprobación por voz", flush=True)
        finally:
            server.shutdown()


def browser(engine):
    from playwright.sync_api import sync_playwright, expect
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as play:
        env = settings(tmp)
        app = subprocess.Popen([BIN, "--serve", "-w", "0"], env=env, cwd=tmp,
                               text=True, stdout=subprocess.PIPE)
        try:
            for _ in range(3):
                url = app.stdout.readline().strip()
            opts = {"executable_path": os.environ["DEM_CHROMIUM"]} if engine == "chromium" and os.getenv("DEM_CHROMIUM") else {}
            b = getattr(play, engine).launch(**opts)
            p = b.new_page(viewport={"width": 360, "height": 760}, has_touch=True)
            errors = []
            p.on("pageerror", lambda err: errors.append(str(err)))
            p.add_init_script("""
            window.turns = []; window.spoken = [];
            Object.defineProperty(window,'SpeechRecognition',{configurable:true,value:class {
                start(){turns.push(this)}
                stop(){setTimeout(()=>this.onend(),0)}
                abort(){this.cancelled=true}
            }});
            Object.defineProperty(window,'SpeechSynthesisUtterance',{configurable:true,value:class {
                constructor(text){this.text=text}
            }});
            Object.defineProperty(window,'speechSynthesis',{configurable:true,value:{
                speak(u){spoken.push(u)}, cancel(){}
            }});
            window.say = text => {
              const part = [{transcript:text}]; part.isFinal=true;
              turns.at(-1).onresult({results:[part]});
            };
            """)
            p.goto(url)
            q = p.locator
            expect(q("#liveBadge")).to_contain_text("×")
            assert p.evaluate("turns.length===0 && document.documentElement.scrollWidth<=innerWidth+1")
            q("#liveVoice").tap()
            for i, msg in enumerate(["¿Puedes estudiar libros?", "¿Puedes hablarme por voz?"], start=1):
                p.wait_for_function("n=>turns.length===n", arg=i, timeout=9000)
                p.evaluate("s=>say(s)", msg)
                p.wait_for_function("n=>spoken.length===n", arg=i, timeout=12000)
                expect(q(".run").last.locator(".question")).to_have_text(msg)
                assert p.evaluate("turns.length") == i
                assert ("Biblioteca" if i == 1 else "Live Mode") in p.evaluate("spoken.at(-1).text")
                p.evaluate("spoken.at(-1).onend()")
            p.wait_for_function("() => turns.length===3", timeout=5000)
            q("#liveVoice").tap()
            expect(q("#liveVoice")).to_have_attribute("aria-pressed", "false")
            assert p.evaluate("turns.at(-1).cancelled")
            expect(q(".run")).to_have_count(2)
            assert not errors, errors
            print("OK", engine, "· conversación de dos turnos y cierre del micrófono simulado")
            b.close()
        finally:
            app.terminate()
            app.wait(timeout=10)


if __name__ == "__main__":
    if "--cli" in sys.argv:
        terminal()
    else:
        browser(sys.argv[1] if len(sys.argv) > 1 else "chromium")
