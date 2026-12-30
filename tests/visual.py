"""Reproduce el hilo de fondos y comprueba el lienzo real sin un proveedor externo."""
import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

BIN = Path(os.environ.get("DEM_TEST_BIN", "target/debug/deus-ex-machina")).resolve()
COMPLAINT = "Es hermoso, pero definitivamente ese wallpaper no tiene absolutamente nada que ver con lo que dije"
QUESTION = "Dije wallpaper de arcoiris 3 veces, como es posible que vuelvas a preguntar?"


def run(browser, engine):
    with tempfile.TemporaryDirectory() as tmp:
        env = {"PATH": os.environ["PATH"], "HOME": tmp, "DEM_WORKSPACE": tmp + "/work",
               "XDG_CONFIG_HOME": tmp + "/cfg"}
        hits = []

        class Provider(BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def do_POST(self):
                request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                data = json.loads(request["prompt"])
                hits.append(data)
                # La primera propuesta de diseño intenta desviarse a otro destino.
                ask = "tipografía" in data["peticion"] and data["tarea"]["ronda"] == 1
                op = {"op": "style", "target": "prompt", "css": {"font-weight": "600"}}
                if "arcoiris" in data["peticion"]:
                    op = {"op": "scene", "wallpaper": "aurora"}
                plan = dict(goal="Diseño", answer="¿En el chat o en mi proyecto?" if ask else "",
                            actions=[] if ask else [dict(tool="ui_apply", changes=[op])])
                # V3 exige evidencia nueva antes de editar tras una propuesta rechazada.
                if "tipografía" in data["peticion"] and data["tarea"]["ronda"] == 2:
                    plan = dict(goal="Diseño", actions=[dict(tool="ui_inspect")])
                packet = json.dumps(dict(response=json.dumps(plan))).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(packet)))
                self.end_headers()
                self.wfile.write(packet)

        srv = ThreadingHTTPServer(("127.0.0.1", 0), Provider)
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        cfg = Path(tmp) / "cfg/dem/config.toml"
        cfg.parent.mkdir(parents=True)
        cfg.write_text(f'[providers.local]\nenabled=true\nendpoint="http://127.0.0.1:{srv.server_port}"\nmodel="prueba"\n')
        projects = Path(tmp) / "work/projects"
        project = projects / "principal"
        p = browser.new_page(viewport=dict(width=384, height=686), has_touch=True)
        q = p.locator
        errors = []
        p.on("pageerror", lambda e: errors.append(str(e)))

        def start():
            app = subprocess.Popen([BIN, "--serve", "-w", "0"], env=env, text=True, stdout=subprocess.PIPE)
            for _ in range(3):
                url = app.stdout.readline().strip()
            p.goto(url)
            expect(q("#liveBadge")).to_contain_text("×")
            return app

        def look():
            return json.loads((projects / ".studio-state.json").read_text())["look"]

        def ask(text, status="done", local=True):
            expect(q("#send")).to_have_attribute("aria-label", "Enviar tarea")
            prev = q(".run").last.get_attribute("data-task") if q(".run").count() else None
            q("#prompt").fill(text)
            q("#send").tap()
            expect(q("#prompt")).to_have_value("")
            if prev:
                expect(q(".run").last).not_to_have_attribute("data-task", prev)
            expect(q(".run").last.locator(".answer." + status)).to_be_visible(timeout=12500)
            with sqlite3.connect("file:" + str(project / ".presence/memory.db") + "?mode=ro", uri=True) as db:
                r = json.loads(db.execute("SELECT data FROM runs ORDER BY seq DESC LIMIT 1").fetchone()[0])
            assert r["id"] == q(".run").last.get_attribute("data-task") and r["prompt"] == text
            assert r["status"] == status and r["need"] is None and r["version"] is None, r
            if local:
                assert not hits and r["rounds"] == 0, r
            return r

        def prove(clear):
            p.wait_for_function("() => DemVision.sample().rainbow", timeout=5000)
            v = p.evaluate("DemVision.sample()")
            assert v["spectrum"] and p.evaluate("getComputedStyle(document.querySelector('.composer')).backgroundImage.includes('linear-gradient')")
            assert v["visible"] and v["wallpaper"] == "rainbow" and v["clear"] == clear, v
            assert v["effect"] == "stars" and v["motion_visible"], v
            assert p.evaluate("document.documentElement.scrollWidth<=innerWidth+1")
            layout = p.evaluate("DemVision.layout(key=>document.getElementById(key))")
            assert layout["document_width"] <= p.evaluate("innerWidth") + 1, layout
            assert "send" in layout["controls"], layout
            assert p.evaluate("""()=>{
              const c=wallArt,g=c.getContext('2d'),h=c.height;
              const px=t=>g.getImageData(c.width/2,h*t,1,1).data;
              return px(.215)[0]>200 && px(.254)[1]>180 && px(.274)[1]>180 &&
                     px(.313)[2]>195 && px(.333)[0]>135;
            }""")

        app = start()
        web = project / "index.html"
        web.write_text("<main>Mi proyecto</main>")
        try:
            p.evaluate("DEM.ui.style('send',{'background-color':'#8B5CF6','color':'#F3E8FF'})")
            assert ask("Genera otra UI")["evidence"] == "Aplicado en pantalla"
            assert look()["colors"].get("secondary")
            ask("En este chat")
            assert ask("Con arcoiris y estrellas, tema rainbow")["evidence"] == "Aplicado en pantalla"
            prove(False)
            before = look()
            # Repetir la aclaración opcional tampoco debe repetir la acción.
            ask("En este chat")
            ask("Wallpaper de rainbow")
            assert look() == before
            ask("Quita el glass")
            prove(True)
            p.goto("about:blank")
            app.terminate()
            app.wait(6)
            app = start()
            assert ask("Wallpaper de arcoiris por favor")["evidence"] == "Aplicado en pantalla"
            assert look() == dict(before, clear_chat=True)
            prove(True)
            print("OK", engine, "rediseño, arcoíris, estrellas, vidrio y reinicio sin proveedor")
            for w, h in [(320, 580), (844, 390), (768, 1024), (1440, 900), (384, 686)]:
                p.set_viewport_size(dict(width=w, height=h))
                expect(q("#wallArt")).to_have_attribute("data-viewport", f"{w}x{h}", timeout=10000)
                prove(True)
                p.evaluate("() => {const stream=document.querySelector('#stream');stream.scrollTop=stream.scrollHeight}")
                if folder := os.getenv("DEM_TEST_SHOTS"):
                    p.screenshot(path=f"{folder}/{engine}-{w}.png")
            # Se debe detectar un lienzo vacío aunque su etiqueta siga indicando arcoíris.
            assert not p.evaluate("""() => {
                const c=wallArt,ctx=c.getContext('2d');
                ctx.save();ctx.resetTransform();ctx.clearRect(0,0,c.width,c.height);ctx.restore();
                return DemVision.sample().rainbow;
            }""")
            assert "No coincide" in ask("Wallpaper de arcoíris", "partial")["reply"]
            p.reload()
            expect(q("#liveBadge")).to_contain_text("×")
            prove(True)
            p.evaluate("DEM.ui.scene({wallpaper:'grid'})")
            expect(q("#universe")).to_have_attribute("data-wallpaper", "grid")
            assert ask(COMPLAINT)["evidence"] == "Aplicado en pantalla"
            prove(True)
            for text in (QUESTION, QUESTION, "No cambies el wallpaper"):
                result = ask(text)
                if text == QUESTION:
                    assert "Arcoíris" in result["reply"] and "consulta" not in result["reply"]
                assert look() == dict(before, clear_chat=True)
            print("OK", engine, "cinco tamaños, comprobación negativa y corrección del motivo")
            ask("Ahora con lluvia")
            assert look()["scene"]["effect"] == "rain" and look()["scene"]["wallpaper"] == "rainbow"
            ask("Fondo de océano")
            assert look()["scene"]["wallpaper"] == "ocean" and look()["scene"]["effect"] == "rain"
            ask("Quita el tema rainbow")
            assert not p.evaluate("DemVision.sample().spectrum") and look()["scene"]["wallpaper"] == "ocean"
            ask("Arco iris con estrellas, tema rainbow")
            prove(True)
            ask("Wallpaper de un bosque con zorros", "partial")
            prove(True)
            assert not hits
            result = ask("Ahora con una tipografía más sobria", local=False)
            assert len(hits) == 3 and result["visual_scope"] == "chat", result
            assert any(s["tool"] == "ui_inspect" and s["state"] == "done" for s in result["steps"]), result
            assert all(h["tarea"]["puede_editar_studio"] and h["destino_visual"] == "chat" for h in hits)
            assert hits[1]["ajuste"] and look()["rules"]["prompt"]["font-weight"] == "600"
            old = look()
            result = ask("Wallpaper de arcoiris con un acabado de acuarela", "failed", local=False)
            assert look() == old and hits[-1]["ajuste"] and result["recovery"]["paused"], result
            assert not errors and web.read_text() == "<main>Mi proyecto</main>", errors
            print("OK", engine, "seguimientos, modelo simulado y rechazo de sustituciones")
        except Exception:
            print("Último turno", q(".run").last.inner_text()[-400:] if q(".run").count() else "-",
                  "Errores", errors, "Llamadas", len(hits))
            raise
        finally:
            p.close()
            app.terminate()
            app.wait(6)
            srv.shutdown()
            srv.server_close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        for name in sys.argv[1:] or ["chromium", "firefox", "webkit"]:
            opts = {"executable_path": os.environ["DEM_CHROMIUM"]} if name == "chromium" and os.getenv("DEM_CHROMIUM") else {}
            b = getattr(pw, name).launch(**opts)
            run(b, name)
            b.close()
