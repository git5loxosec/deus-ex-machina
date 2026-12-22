"""Pruebas integrales con libros sintéticos. No usa servicios de IA ni internet."""
import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import threading
from pathlib import Path
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from lecturas import pdf, epub
from playwright.sync_api import expect, sync_playwright

BIN = Path(os.getenv("DEM_TEST_BIN", "target/debug/deus-ex-machina")).resolve()


def suite(engine, pw):
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        env = dict(PATH=os.environ["PATH"], HOME=folder, DEM_WORKSPACE=folder + "/work", XDG_CONFIG_HOME=folder + "/cfg")
        hits = []

        class Model(BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def do_POST(self):
                req = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                payload = json.loads(req["prompt"])
                hits.append(payload)
                if "pasajes" in payload:
                    quote = "Borrowing lets" if "préstamos" in payload["pregunta"] else "Cita inventada sin soporte"
                    if "botánica" in payload["pregunta"]:
                        quote = "Fototropismo en botánica"
                    answer = dict(ideas=[dict(fuente=1, cita=quote, lectura="Las plantas responden a la luz." if "botánica" in payload["pregunta"] else "Es un préstamo de lectura.")])
                else:
                    answer = dict(goal="Explicación", answer="Información local.", actions=[])
                packet = json.dumps(dict(response=json.dumps(answer))).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(packet)))
                self.end_headers()
                self.wfile.write(packet)

        server = ThreadingHTTPServer(("127.0.0.1", 0), Model)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        config = root / "cfg/dem/config.toml"
        config.parent.mkdir(parents=True)
        config.write_text(f'[providers.local]\nenabled=true\nendpoint="http://127.0.0.1:{server.server_port}"\nmodel="prueba"\n')

        def cli(q, project="principal", ok=True):
            r = subprocess.run([BIN, "--project", project, "-q", q], text=True, capture_output=True, env=env, cwd=root, timeout=20)
            assert (r.returncode == 0) == ok, (q, r.stdout[:200], r.stderr[:300])
            return r.stdout + r.stderr

        books = root / "Mis libros"
        sub = books / "Otros"
        sub.mkdir(parents=True)
        file = books / "informe.txt"
        file.write_text("Campo magnético magenta.")
        (sub / "botanica.epub").write_bytes(epub())
        (sub / "link.md").symlink_to(file)
        (sub / ".invisible.md").write_text("ignoradotres")
        cli(":biblioteca oficial no")
        assert "2 nuevos" in cli(":biblioteca vincular ~/Mis libros")
        assert "2 sin duplicar" in cli(":biblioteca sincronizar")
        assert "sección 2" in cli(":investigar fototropismo")
        for word in ("oculto123", "ignoradotres", "fotometría"):
            assert "Sin evidencia" in cli(":investigar " + word)
        file.write_text("Fotometría y espectroscopía.")
        assert "1 revisados" in cli(":biblioteca sincronizar")
        assert "Sin evidencia" in cli(":investigar magenta")
        with sqlite3.connect(root / "work/projects/principal/.presence/memory.db") as cx:
            assert cx.execute("SELECT pending FROM study_questions WHERE q='fotometría'").fetchone()==(0,)
        assert "Fotometría" in cli(":investigar fotometría")
        cli(":biblioteca desvincular 1")
        assert "fotometría" in cli(":biblioteca").lower()
        file.write_text("Cambio no vinculado.")
        assert "espectroscopía" in cli(":investigar fotometría")
        cli(":new Atlas")
        assert "Sin evidencia" in cli(":investigar fotometría", "atlas")
        pdfbook = root / "Rust del teléfono.pdf"
        pdfbook.write_bytes(pdf(["Title and edition", "Borrowing lets the caller read a value."]))
        blank = root / "vacio.pdf"
        blank.write_bytes(pdf([" "]))
        diagnostic = cli(":estudiar " + str(blank), ok=False)
        assert "OCR" in diagnostic, diagnostic
        text = root / "local.md"
        text.write_text("MarcadorXYZ <script>invalido()</script> " + ("datos " * 550000))
        assert not hits
        db = root / "work/projects/principal/.presence/memory.db"
        opts = dict(executable_path=os.environ["DEM_CHROMIUM"]) if engine == "chromium" and os.getenv("DEM_CHROMIUM") else {}
        browser = getattr(pw, engine).launch(**opts)
        p = browser.new_page(viewport=dict(width=360, height=740), has_touch=True)
        errors = []
        p.on("pageerror", lambda e: errors.append(str(e)))
        app = subprocess.Popen([BIN, "--serve", "-w", "0"], env=env, stdout=subprocess.PIPE, text=True, cwd=root)
        try:
            for _ in range(3):
                url = app.stdout.readline().strip()
            p.goto(url)
            def loc(x):
                return p.locator("#" + x)
            p.locator('#nav [data-page="memory"]').tap()
            loc("study").locator("summary").first.tap()
            expect(loc("studyCount")).to_have_text("2 fuentes")
            expect(loc("studyOnline")).not_to_be_checked()
            loc("studyFiles").set_input_files([str(pdfbook), str(text), str(pdfbook), str(blank)])
            expect(loc("studyStatus")).to_contain_text("2 nuevos · 1 repetido", timeout=30000)
            expect(loc("studyStatus")).to_contain_text("OCR")
            expect(loc("studyCount")).to_have_text("4 fuentes")
            loc("studyQuery").fill("préstamos en Rust")
            loc("studyForm").locator("button").tap()
            expect(loc("studyAnswer")).to_contain_text("pág. 2")
            expect(loc("studyAnswer")).to_contain_text("Borrowing")
            assert not hits
            loc("studyQuery").fill("préstamos en Rust, sin conexión")
            loc("studyForm").locator("button").tap()
            expect(loc("studyStatus")).to_contain_text("Sin conexión:")
            expect(loc("studyAnswer")).to_contain_text("pág. 2")
            expect(loc("studyAnswer").get_by_role("button", name="Explicar con IA")).to_have_count(0)
            assert not hits, hits
            loc("studyQuery").fill("préstamos en Rust")
            loc("studyForm").locator("button").tap()
            expect(loc("studyAnswer")).to_contain_text("pág. 2")
            expect(loc("studyStatus")).not_to_contain_text("Sin conexión:")
            p.get_by_text("Explicar con IA", exact=True).tap()
            p.get_by_text("Enviar pasajes", exact=True).tap()
            expect(loc("studyAnswer")).to_contain_text("Es un préstamo de lectura.")
            assert len(hits)==1 and "Title and edition" not in str(hits) and "MarcadorXYZ" not in str(hits)
            loc("studyQuery").fill("préstamos en Rust, sin conexión")
            loc("studyForm").locator("button").tap()
            expect(loc("studyStatus")).to_contain_text("Sin conexión:")
            expect(loc("studyAnswer")).to_contain_text("pág. 2")
            expect(loc("studyAnswer")).not_to_contain_text("Es un préstamo de lectura.")
            assert len(hits)==1, hits
            p.locator('#nav [data-page="presence"]').tap()
            loc("prompt").fill("¿Qué dice mi PDF sobre préstamos en Rust?")
            loc("send").tap()
            expect(loc("studyAnswer")).to_contain_text("pág. 2")
            expect(loc("studyQuery")).to_have_value("¿Qué dice mi PDF sobre préstamos en Rust?")
            expect(loc("studyForm").locator("button")).to_be_enabled()
            p.locator('#nav [data-page="presence"]').tap()
            question = "préstamos en Rust, sin recurrir a internet."
            loc("prompt").fill("Busca en mis documentos de estudio " + question)
            with p.expect_response(
                lambda r: r.url.endswith("/study")
                and r.request.method == "POST"
                and (r.request.post_data_json or {}).get("q") == question
            ) as answer:
                p.locator('#send[aria-label="Enviar tarea"]:enabled').click()
            assert answer.value.json()["offline"] is True
            expect(loc("studyQuery")).to_have_value(question)
            expect(loc("studyStatus")).to_contain_text("Sin conexión:")
            expect(loc("studyAnswer")).to_contain_text("pág. 2")
            expect(loc("studyAnswer")).not_to_contain_text("Es un préstamo de lectura.")
            expect(loc("studyAnswer").get_by_role("button", name="Explicar con IA")).to_have_count(0)
            assert len(hits) == 1, hits
            loc("studyQuery").fill("MarcadorXYZ")
            loc("studyForm").locator("button").tap()
            expect(loc("studyAnswer")).to_contain_text("MarcadorXYZ")
            assert loc("studyAnswer").locator("script").count() == 0
            for width in [320,384,768,1366]:
                p.set_viewport_size(dict(width=width,height=740))
                assert p.evaluate("const n=document.querySelector('#study'); n.scrollWidth<=n.clientWidth+1"), width
            loc("studySources").click()
            loc("studyFilter").fill("local")
            loc("studyBooks").locator("button").click()
            loc("sheetBody").locator(".danger").click()
            expect(loc("studyCount")).to_have_text("3 fuentes")
            assert not errors, errors
            with sqlite3.connect(db) as cx:
                assert cx.execute("SELECT count(*) FROM runs").fetchone()[0]==0
        finally:
            browser.close()
            app.terminate()
            app.wait(timeout=5)
        try:
            assert "pág. 2" in cli(":investigar préstamos en Rust")
            assert "Sin evidencia" in cli(":investigar MarcadorXYZ")
            assert "Sin síntesis válida" in cli(":explicar fototropismo")
            assert "Es un préstamo" in cli(":explicar préstamos en Rust")
            assert "Es un préstamo" in cli(":investigar préstamos en Rust")
            assert len(hits)==2
            later = cli(":explicar préstamos en Rust sin consultar internet")
            assert "Sin conexión:" in later and "pág. 2" in later
            assert "Es un préstamo" not in later, later
            natural = cli("En mis libros, busca el fragmento sobre préstamos en Rust sin recurrir a internet.")
            assert "Sin conexión:" in natural and "pág. 2" in natural
            assert "Es un préstamo" not in natural, natural
            assert "Es un préstamo" in cli(":investigar préstamos en Rust")
            assert len(hits)==2, hits
            assert "Las plantas" in cli(":explicar fototropismo en botánica")
            cli("¿Qué es el fototropismo en botánica?")
            assert "lecturas_de_estudio" not in hits[-1]["contexto"]
            cli(":biblioteca contexto si")
            cli("¿Cómo funciona el fototropismo en botánica?")
            assert "Las plantas" in str(hits[-1]["contexto"]["lecturas_de_estudio"])
            cli(":biblioteca contexto no")
            assert "Ya indexado" in cli(":estudiar " + str(pdfbook))
            cli(":clear CONFIRMAR")
            assert "Sin evidencia" in cli(":investigar fototropismo")
            assert pdfbook.exists() and text.exists() and file.exists()
        finally:
            server.shutdown()
            server.server_close()
        print("OK",engine,"· PDF, EPUB, lote, carpetas, memoria, aislamiento, citas y eliminación")


if __name__ == "__main__":
    with sync_playwright() as pw:
        for engine in sys.argv[1:] or ["chromium","firefox","webkit"]:
            suite(engine,pw)
