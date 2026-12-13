"""Recorridos de Plugins sin cuentas externas ni claves personales."""
import json
import os
import sqlite3
import subprocess
import sys
import tempfile
from pathlib import Path
from urllib.parse import parse_qs, urlsplit
from playwright.sync_api import expect, sync_playwright

BIN = Path(os.getenv("DEM_TEST_BIN", "target/debug/deus-ex-machina")).resolve()
CALLBACK = "http://127.0.0.1:8976/oauth/google"


def suite(engine, pw):
    with tempfile.TemporaryDirectory() as tmp:
        env = dict(HOME=tmp, DEM_WORKSPACE=tmp+"/work", XDG_CONFIG_HOME=tmp+"/cfg", PATH=os.environ["PATH"])
        priv = Path(tmp)/"work/projects/principal/.presence"

        def cli(text, ok=True):
            proc = subprocess.run([BIN, "-q", text], cwd=tmp, env=env, capture_output=True, text=True, timeout=15)
            assert (proc.returncode == 0) == ok, (text, proc.stderr)
            return proc.stdout + proc.stderr

        assert ":gmail" in cli(":plugins")
        assert "Ponce&destination=Rinc%C3%B3n" in cli(":ruta Ponce | Rincón")
        assert "Conecta Gmail" in cli("Busca en Gmail lectura", False)
        assert "Conecta" in cli(":repos", False)
        assert "sin configurar" in cli(":plugins")
        assert "ID" in cli(":plugins configurar microsoft desconocido", False)
        cli(":plugins configurar microsoft 00000000-0000-0000-0000-000000000001")
        cli(":plugins configurar github DEMclient12345")
        assert "por conectar" in cli(":plugins")
        cli(":plugins retirar github")
        cli(":plugins retirar microsoft")
        opts = dict(executable_path=os.environ["DEM_CHROMIUM"]) if engine == "chromium" and os.getenv("DEM_CHROMIUM") else {}
        browser = getattr(pw, engine).launch(**opts)
        ctx = browser.new_context(viewport=dict(width=384, height=686), has_touch=True)
        p = ctx.new_page()
        p.set_default_timeout(10000)
        q = p.locator
        errors, network = [], []
        p.on("pageerror", lambda e: errors.append(str(e)))
        p.on("request", lambda r: network.append(r.url) if urlsplit(r.url).hostname not in ("127.0.0.1","localhost",None) else None)
        app = subprocess.Popen([BIN, "--serve", "-w", "0"], env=env, cwd=tmp, stdout=subprocess.PIPE, text=True)
        try:
            for _ in range(3):
                url = app.stdout.readline().strip()
            p.goto(url)
            pane = q("#pluginPane")
            close = q("#close")
            def button(title):
                return pane.get_by_role("button", name=title, exact=True)

            def send(text):
                expect(q("#send")).to_have_attribute("aria-label", "Enviar tarea")
                q("#prompt").fill(text)
                q("#send").tap()
                expect(pane).to_be_visible()
                expect(q("#prompt")).to_have_value("")

            def fits():
                assert p.evaluate("""() => ['sheet','sheetBody','pluginPane'].every(id=>{
                    const n=document.getElementById(id);return n.scrollWidth<=n.clientWidth+1
                })"""), (engine, p.viewport_size)

            q("#plus").tap()
            q("#sheetBody .item").filter(has_text="Plugins").tap()
            expect(q("[data-plugin]")).to_have_count(13)
            for w,h in [(320,580),(768,1024),(1440,900),(844,390),(384,686)]:
                p.set_viewport_size(dict(width=w, height=h))
                fits()
            if os.getenv("DEM_PLUGIN_PREVIEW"):
                p.screenshot(path=os.environ["DEM_PLUGIN_PREVIEW"])
            q('[data-plugin="maps"]').tap()
            q("#pluginQuery").fill("Café & Mar, San Juan")
            button("Preparar enlace").tap()
            link = pane.locator("a").first
            assert parse_qs(urlsplit(link.get_attribute("href")).query)["query"] == ["Café & Mar, San Juan"]
            expect(link).to_have_attribute("referrerpolicy","no-referrer")
            fits()
            close.tap()
            send(":ruta San Juan | Ponce")
            assert parse_qs(urlsplit(link.get_attribute("href")).query)["origin"] == ["San Juan"]
            close.tap()
            send("Busca en Google Maps Rincón")
            expect(link).to_have_text("Abrir en Google Maps")
            close.tap()
            send("Busca en Gmail recibos")
            expect(pane).to_contain_text("recibos")
            button("Configurar Google").tap()
            expect(pane).to_contain_text(CALLBACK)
            x = q("#pluginClient")
            x.set_input_files(dict(name="vacio.json", mimeType="application/json", buffer=b"{}"))
            button("Guardar en este proyecto").tap()
            expect(q(".pluginNote")).to_contain_text("Google Cloud")
            config = {"web":dict(client_id="demo.apps.googleusercontent.com",redirect_uris=[CALLBACK])}
            config["web"]["client_secret"]="ficticio-local"
            x.set_input_files(dict(name="prueba.json",mimeType="application/json",buffer=json.dumps(config).encode()))
            button("Guardar en este proyecto").tap()
            expect(button("Conectar Gmail")).to_be_visible()
            assert (priv/"plugin-client-google.json").stat().st_mode & 0o077 == 0
            # El puerto fijo corresponde a la redirección registrada. No se abre la URL del proveedor.
            button("Conectar Gmail").tap()
            expect(q("#sheetTitle")).to_have_text("Conectar Gmail")
            oauth = urlsplit(link.get_attribute("href"))
            args = parse_qs(oauth.query)
            assert oauth.hostname == "accounts.google.com" and "ficticio-local" not in oauth.query
            assert args["scope"] == ["https://www.googleapis.com/auth/gmail.readonly"]
            assert args["code_challenge_method"] == ["S256"] and args["redirect_uri"] == [CALLBACK]
            assert p.request.get(CALLBACK+"?state=otro").status == 400
            # Si Android descarta la pestaña, otra ventana puede cancelar la espera.
            other = p.context.new_page()
            other.goto(url)
            other.locator("#plus").tap()
            other.locator("#sheetBody .item").filter(has_text="Plugins").tap()
            expect(other.locator("#sheetTitle")).to_have_text("Conexión pendiente")
            other.close()
            button("Cancelar").tap()
            expect(button("Conectar Gmail")).to_be_visible()
            button("Retirar registro de aplicación").tap()
            button("Retirar").tap()
            expect(button("Configurar Google")).to_be_visible()
            assert not list(priv.glob("plugin-*.json"))
            close.tap()
            send(":plugins")
            expect(q("[data-plugin]")).to_have_count(13)
            close.tap()

            # Simula una lista privada de Drive y comprueba la confirmación de estudio.
            calls = []
            def simulate(route):
                req = route.request.post_data_json
                calls.append(req["op"])
                if req["op"] == "list":
                    data = dict(services=[dict(key="drive", title="Drive", provider="google", hint="Libros", connected=True, requires=True)])
                elif req["op"] == "query":
                    assert req["query"] == "Rust"
                    data = dict(items=[dict(title="<i>Rust</i>.pdf",detail="Libro de prueba",book="ejemplo")])
                else:
                    assert req == dict(op="study",service="drive",query="ejemplo")
                    data = dict(message="Libro indexado")
                route.fulfill(json=data)
            p.route("**/principal/plugins", simulate)
            send("Busca en Drive Rust")
            expect(pane.locator("article strong")).to_have_text("<i>Rust</i>.pdf")
            expect(pane.locator("article strong i")).to_have_count(0)
            button("Estudiar").tap()
            button("Cancelar").tap()
            assert calls == ["list","query"]
            button("Estudiar").tap()
            button("Descargar y estudiar").tap()
            expect(pane).to_contain_text("Libro indexado")
            assert calls == ["list","query","study"]
            button("Abrir biblioteca").tap()
            expect(q("#sheet")).not_to_be_visible()
            expect(q("#study")).to_have_attribute("open","")
            expect(q("#memory")).to_be_visible()
            with sqlite3.connect(priv/"memory.db") as db:
                assert db.execute("SELECT count(*) FROM runs").fetchone()[0] == 0
            assert not errors and not network, (errors, network)
            print("OK", engine, "· 13 opciones, 5 vistas, Maps, OAuth local, cancelación, permisos, Drive y cero turnos de IA")
        finally:
            browser.close()
            app.terminate()
            app.wait(timeout=6)


if __name__ == "__main__":
    with sync_playwright() as playwright:
        for engine in sys.argv[1:] or ["chromium","firefox","webkit"]:
            suite(engine, playwright)
