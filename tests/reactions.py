"""Reacciones persistentes y aisladas de los turnos de trabajo. Proveedor local de control."""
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

BIN = Path(os.getenv("DEM_TEST_BIN", "target/debug/deus-ex-machina")).resolve()


def test(engine, pw):
    with tempfile.TemporaryDirectory() as tmp:
        env = dict(HOME=tmp, DEM_WORKSPACE=tmp+"/work", XDG_CONFIG_HOME=tmp+"/cfg", PATH=os.environ["PATH"])
        db_file = Path(tmp)/"work/projects/principal/.presence/memory.db"
        hits = []

        class Control(BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def do_POST(self):
                req = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                hits.append(json.loads(req["prompt"]))
                reply = dict(goal="Información", answer="Una explicación de control.", actions=[])
                data = json.dumps(dict(response=json.dumps(reply))).encode()
                self.send_response(200)
                self.send_header("Content-Type","application/json")
                self.send_header("Content-Length",str(len(data)))
                self.end_headers()
                self.wfile.write(data)

        def cli(q):
            return subprocess.check_output([BIN,"-q",q],cwd=tmp,env=env,text=True,timeout=15).strip()

        assert cli("Gracias DEM") == "🙌"
        assert cli("Jajaja") == "😂"
        assert "Entendido" in cli("No, gracias")
        srv = ThreadingHTTPServer(("127.0.0.1",0), Control)
        threading.Thread(target=srv.serve_forever,daemon=True).start()
        config=Path(tmp)/"cfg/dem/config.toml"
        config.parent.mkdir(parents=True,exist_ok=True)
        config.write_text(f'[providers.local]\nenabled=true\nendpoint="http://127.0.0.1:{srv.server_port}"\nmodel="prueba"\n')
        opts = dict(executable_path=os.environ["DEM_CHROMIUM"]) if engine=="chromium" and os.getenv("DEM_CHROMIUM") else {}
        browser=getattr(pw,engine).launch(**opts)
        p=browser.new_page(viewport=dict(width=384,height=686),has_touch=True)
        errors=[]
        p.on("pageerror", lambda e:errors.append(str(e)))
        app=subprocess.Popen([BIN,"--serve","-w","0"],env=env,cwd=tmp,stdout=subprocess.PIPE,text=True)
        try:
            for _ in range(3):
                url=app.stdout.readline().strip()
            p.goto(url)
            q=p.locator
            last=q(".run").last

            def send(text, status="done", reaction=None):
                expect(q("#send")).to_have_attribute("aria-label","Enviar tarea")
                q("#prompt").fill(text)
                q("#send").tap()
                expect(last.locator(".question")).to_have_text(text)
                expect(last.locator(".answer."+status)).to_be_visible(timeout=12000)
                with sqlite3.connect(db_file) as db:
                    r=json.loads(db.execute("SELECT data FROM runs ORDER BY seq DESC LIMIT 1").fetchone()[0])
                assert r["prompt"]==text and r["status"]==status
                if reaction:
                    assert r["reply"]==reaction and r["reaction"] and r["rounds"]==0
                    assert not r["steps"] and not r["resume_id"] and not r["context_chars"]
                    mark=last.locator(".demReaction")
                    expect(mark).to_have_text(reaction)
                    assert mark.get_attribute("aria-label").startswith("DEM reaccionó")
                    assert last.locator(".receipt,.identity,button,.goal").count()==0
                    b=last.locator(".question").bounding_box()
                    badge=mark.bounding_box()
                    assert b["y"]+b["height"]-12 <= badge["y"] <= b["y"]+b["height"]
                else:
                    assert not r.get("reaction")
                return r

            expect(q(".demReaction")).to_have_count(2)
            head=send("¿Puedes cambiar los colores de la UI?", "waiting")
            send("¡Muchas gracias, DEM! 🙏",reaction="🙌")
            assert p.evaluate("async()=> (await api(P('/intent'),{query:'ok'})).kind")!="reaction"
            p.reload()
            expect(q(".demReaction")).to_have_count(3)
            follow=send("Cian y violeta")
            assert follow["ui_focus"]=="palette" and follow["resume_id"]==head["id"]
            send("Perfecto",reaction="👍")
            send("Quedó hermoso",reaction="❤️")
            send("Jajajajaja",reaction="😂")
            send("Lo logramos",reaction="🎉")
            for w,h in [(320,580),(384,686),(768,1024),(1440,900)]:
                p.set_viewport_size(dict(width=w,height=h))
                assert p.evaluate("document.querySelector('#stream').scrollWidth <= document.querySelector('#stream').clientWidth+1")
                assert last.locator(".demReaction").bounding_box()["width"]>=30
            send("Pon un wallpaper de arcoíris en este chat")
            send("Me encanta",reaction="❤️")
            send("Y estrellas")
            assert p.evaluate("DemVision.sample().effect")=="stars"
            assert send("Perfecto, quita el glass")["ui_focus"]=="chat_glass"
            assert not hits
            with sqlite3.connect(db_file) as db:
                assert not db.execute("SELECT count(*) FROM runs JOIN recall ON seq=recall.rowid WHERE json_extract(data,'$.reaction') IS NOT NULL").fetchone()[0]
                assert db.execute("SELECT count(*) FROM runs WHERE json_extract(data,'$.reaction') IS NOT NULL").fetchone()[0]==8
            send("Gracias, ¿cómo se forma un arco iris en la naturaleza?")
            assert hits and "Jajajajaja" not in json.dumps(hits[-1]["contexto"])
            assert not errors,errors
            print("OK",engine,"· 8 reacciones locales sin modelo, reinicio, contexto, mensaje mixto y pregunta")
        finally:
            browser.close()
            app.terminate()
            app.wait(timeout=6)
            srv.shutdown()
            srv.server_close()


if __name__=="__main__":
    with sync_playwright() as pw:
        for engine in sys.argv[1:] or ["chromium","firefox","webkit"]:
            test(engine,pw)
