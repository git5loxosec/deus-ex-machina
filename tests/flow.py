"""Regresión de procesos, conversaciones y proyectos en un espacio temporal."""
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

BIN = Path(os.getenv("DEM_TEST_BIN") or (shutil.which("dem") if "--cli" in sys.argv else None)
           or "target/debug/deus-ex-machina").resolve()


def prepare(tmp):
    env = {k: os.environ[k] for k in ("PATH", "PREFIX", "LANG", "TMPDIR", "LD_LIBRARY_PATH") if k in os.environ}
    env.update(HOME=tmp, XDG_CONFIG_HOME=tmp+"/cfg", DEM_WORKSPACE=tmp+"/work")

    def cli(text, project="principal", ok=True):
        row = subprocess.run([BIN, "--project", project, "-q", text], cwd=tmp, env=env,
                             capture_output=True, text=True, timeout=30)
        assert (row.returncode == 0) == ok, (text, row.stderr)
        return row.stdout+row.stderr

    cli(":new Faro")
    cli(":biblioteca oficial no")
    cli(":biblioteca oficial no", "faro")
    book = Path(tmp)/"Manual.txt"
    book.write_text("La marca de control para la bitácora del proyecto es EstrellaPolar.", encoding="utf8")
    cli(":estudiar "+str(book), "faro")
    return env, cli


def terminal():
    with tempfile.TemporaryDirectory() as tmp:
        env, cli = prepare(tmp)
        root = Path(tmp)/"work/projects"
        # El lanzador solo guarda una marca en la carpeta de prueba.
        launcher = Path(tmp)/"termux-open-url"
        marker = Path(tmp)/"abierto"
        launcher.write_text("#!"+shutil.which("sh")+"\n: > \"$HOME/abierto\"\nexit \"$DEM_RESULT\"\n")
        launcher.chmod(0o700)
        for code in ("0", "1"):
            trial = dict(env, PATH=tmp+os.pathsep+env["PATH"], DEM_RESULT=code)
            run = subprocess.run([BIN, "--open", "-w", "0"], env=trial, cwd=tmp, input="exit\n",
                                 capture_output=True, text=True, timeout=20)
            assert run.returncode == 0 and marker.exists() and "http://127.0.0.1:" in run.stdout
            assert ("Abre el enlace manualmente" in run.stderr) == (code == "1")
            marker.unlink()
        for msg, label in [
                ("¿Puedes buscar en mi Drive el manual de Rust?", "Google Drive"),
                ("DEM, busca en mi Gmail presupuestos", "Gmail"),
                ("¿Puedes mostrarme mis correos de Outlook?", "Outlook"),
                ("Consulta mi calendario de Google", "Google Calendar"),
                ("En el proyecto Faro, busca en Gmail recibos", "Gmail")]:
            assert "Conecta "+label in cli(msg, ok=False)
        assert "Rinc%C3%B3n" in cli("Por favor, busca en Google Maps Rincón")
        assert "San+Juan" in cli("En el proyecto Faro, busca en Google Maps San Juan")
        assert "EstrellaPolar" in cli("En el proyecto Faro, busca en mis libros bitácora")
        assert "EstrellaPolar" not in cli("Busca en mis libros bitácora")
        assert "No encuentro" in cli("En el proyecto Ausente, busca en Gmail recibos", ok=False)
        assert "Leer el manual" in cli("En el proyecto Faro, añade una tarea Leer el manual")
        with sqlite3.connect(root/"principal/.presence/memory.db") as db:
            assert db.execute("select count(*) from runs").fetchone() == (0,)
        assert "Leer el manual" in cli(":tareas", "faro")
        assert "Leer el manual" not in cli(":tareas")
        assert "reservado" in cli(":new DEM Core", ok=False)
        with ThreadPoolExecutor(max_workers=4) as pool:
            list(pool.map(cli, [":source",":new Amanecer"]*4))
        assert len(list(root.glob("amanecer*"))) == 4
        assert len(list(root.glob("dem-core*"))) == 1 and (root/"dem-core/Cargo.toml").is_file()
        cli(":plugins configurar microsoft 00000000-0000-0000-0000-000000000001")
        assert "por conectar" in cli(":plugins")
        assert "conexiones de plugins" in cli(":clear", ok=False)
        cli(":clear CONFIRMAR")
        assert "por conectar" not in cli(":plugins")
        assert "Leer el manual" in cli(":tareas", "faro")
    print("OK · Arranque, consultas locales, proyectos simultáneos, aislamiento y borrado en espacio temporal.")


def web(engine, pw):
    from playwright.sync_api import expect
    with tempfile.TemporaryDirectory() as tmp:
        env, _ = prepare(tmp)
        opts = dict(executable_path=os.environ["DEM_CHROMIUM"]) if engine == "chromium" and os.getenv("DEM_CHROMIUM") else {}
        browser = getattr(pw, engine).launch(**opts)
        page = browser.new_page(viewport=dict(width=384, height=686), has_touch=True)
        q = page.locator
        failures = []
        page.on("pageerror", lambda err: failures.append(str(err)))
        app = subprocess.Popen([BIN, "--serve", "-w", "0"], cwd=tmp, env=env, stdout=subprocess.PIPE, text=True)

        def submit(text):
            expect(q("#send")).to_have_attribute("aria-label", "Enviar tarea")
            q("#prompt").fill(text)
            q("#send").tap()

        try:
            for _ in range(3):
                url = app.stdout.readline().strip()
            page.goto(url)
            expect(q("#projectName")).to_have_text("Principal")
            submit("En el proyecto Faro, busca en Google Maps San Juan")
            expect(q("#projectName")).to_have_text("Faro")
            link = q("#pluginPane a").first
            expect(link).to_have_text("Abrir en Google Maps")
            assert parse_qs(urlsplit(link.get_attribute("href")).query)["query"] == ["San Juan"]
            q("#close").tap()
            submit("En el proyecto Principal, busca en mis libros bitácora")
            expect(q("#projectName")).to_have_text("Principal")
            expect(q("#studyStatus")).to_contain_text("Sin evidencia")
            q("#nav [data-page=presence]").tap()
            submit("En el proyecto Faro, busca en mis libros bitácora")
            expect(q("#projectName")).to_have_text("Faro")
            expect(q("#studyAnswer")).to_contain_text("EstrellaPolar")
            q("#nav [data-page=presence]").tap()
            submit("En el proyecto Principal, crea una tarea cuando conecte el cargador: leer Rust")
            expect(q("#projectName")).to_have_text("Principal")
            expect(q(".run .answer.done").last).to_contain_text("leer Rust")
            submit(":tareas")
            expect(q(".agendaCard .powerLabel")).to_contain_text("cargador conectado")
            q("#close").tap()

            # Introducir otro borrador entre el envío y la confirmación de la nota.
            def edit_during_save(selector, value):
                # Interceptar la respuesta en el propio documento evita invocar
                # operaciones Playwright anidadas mientras una ruta está bloqueada.
                page.evaluate("""([selector, value]) => {
                    const fetchOriginal = window.fetch;
                    window.fetch = async function(input, init) {
                        const response = await fetchOriginal.apply(this, arguments);
                        if (String(input).endsWith('/principal/memory') && init?.method === 'POST') {
                            window.fetch = fetchOriginal;
                            const field = document.querySelector(selector);
                            field.value = value;
                            field.dispatchEvent(new Event('input', {bubbles: true}));
                        }
                        return response;
                    };
                }""", [selector, value])

            edit_during_save("#prompt", "Mi siguiente borrador")
            submit(":remember Conservar esta nota")
            expect(q("#memory")).to_be_visible()
            expect(q("#pins")).to_contain_text("Conservar esta nota")
            edit_during_save("#pin", "Mi próxima nota")
            q("#pin").fill("Nota desde el formulario")
            q("#pinForm button").tap()
            expect(q("#pins")).to_contain_text("Nota desde el formulario")
            expect(q("#pin")).to_have_value("Mi próxima nota")
            q("#nav [data-page=presence]").tap()
            expect(q("#prompt")).to_have_value("Mi siguiente borrador")
            submit(":source")
            expect(q("#projectName")).to_have_text("DEM Core")
            expect(q("#code")).to_be_visible()
            expect(q("#fileList")).to_contain_text("Cargo.toml")
            q("#nav [data-page=presence]").tap()
            submit("En el proyecto Principal, busca en Google Maps Ponce")
            expect(q("#projectName")).to_have_text("Principal")
            expect(link).to_have_text("Abrir en Google Maps")
            q("#close").tap()
            expect(q("#prompt")).to_have_value("")
            assert not failures, failures
            print("OK ·", engine, "· Maps, biblioteca, carga, borradores, memoria y apertura del núcleo.")
        finally:
            browser.close()
            app.terminate()
            app.wait(timeout=8)


if __name__ == "__main__":
    if "--cli" in sys.argv:
        terminal()
    else:
        from playwright.sync_api import sync_playwright
        with sync_playwright() as pw:
            for engine in sys.argv[1:] or ["chromium","firefox","webkit"]:
                web(engine, pw)
