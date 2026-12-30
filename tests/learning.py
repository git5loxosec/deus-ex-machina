"""Exercise project-scoped learning through separate CLI processes."""
import json
import os
import secrets
import sqlite3
import subprocess
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

binary = Path(os.getenv("DEM_TEST_BIN", "target/debug/deus-ex-machina")).resolve()
local = "--local" in sys.argv
live = local or "--gemini" in sys.argv
seen = []
topic = "Kestrelia"
mark = "LUNA-" + secrets.token_hex(4)
question = "Indica el identificador de calibración de Kestrelia según el manual técnico. Incluye el valor literal y el nombre del manual."

class Fixture(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        data = json.loads(body["prompt"])
        seen.append(data)
        evidence = data["contexto"].get("aprendizaje")
        plan = dict(intent="consulta", goal="Consultar manual", actions=[], answer="Sin datos")
        recovery = data.get("diagnostico_recuperacion", {})
        observed = any(step.get("tool") == "read_file" for step in data.get("resultados_recientes", []))
        if "Convierte" in data["peticion"]:
            assert data["proyecto"]["id"]=="dem-studio"
            if recovery.get("inspection_required"):
                plan.update(intent="cambio", actions=[dict(tool="read_file",path="index.html")])
            elif "fallo simulado" in data["peticion"]:
                plan.update(intent="cambio", actions=[dict(tool="studio_module",name="nombre inválido",
                    target="#module-float",placement="append",code="void 0;",test="assert(true);")])
            elif not observed:
                plan.update(intent="cambio", actions=[dict(tool="ui_inspect",target="#inexistente")])
            else:
                assert observed and not recovery.get("inspection_required")
                assert "composicion" in data["contexto"]
                checks=[dict(part=j+1,selector="div",click=False,expect="count",value="1")
                        for j,_ in enumerate(data["objetivo"]["partes"])]
                plan.update(intent="cambio",actions=[dict(tool="studio_module",name="cubo",
                    target="#module-float",placement="append",checks=checks,
                    code="const a=document.createElement('div');a.style.transform='rotateY(25deg)';root.append(a)",
                    test="assert(root.childElementCount===1,'Sin escena')")])
        elif "anclaje" in data["peticion"]:
            if recovery.get("inspection_required"):
                plan.update(intent="cambio", actions=[dict(tool="read_file",path="notas.txt")])
            elif not observed:
                plan.update(intent="cambio", actions=[dict(tool="patch_file", path="notas.txt",find="antiguo",replace="nuevo")])
            else:
                plan.update(intent="aclaracion",answer="¿Qué texto debo sustituir?")
        elif evidence is None:
            plan.update(intent="estudio",goal=topic,answer="Comprobar la referencia")
        elif mark in evidence.get("pasajes",""):
            plan["answer"] = "Manual Kestrelia " + mark
        raw = json.dumps({"response":json.dumps(plan)}).encode()
        self.send_response(200)
        self.send_header("Content-Length",str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

with tempfile.TemporaryDirectory() as home:
    env = dict(HOME=home, XDG_CONFIG_HOME=home+"/cfg", DEM_WORKSPACE=home+"/work",PATH=os.environ["PATH"])
    cfg = Path(home)/"cfg/dem/config.toml"
    cfg.parent.mkdir(parents=True)
    if local:
        port=int(os.environ["DEM_LLAMA_PORT"])
        cfg.write_text(f'[providers.local]\nenabled=true\nmodel="local"\nendpoint="http://127.0.0.1:{port}/v1"\n')
    elif live:
        env["GEMINI_API_KEY"]=os.environ["GEMINI_API_KEY"]
        cfg.write_text('[providers.gemini]\nenabled=true\nmodel="gemini-3.5-flash-lite"\napi_key="env:GEMINI_API_KEY"\n')
    else:
        http=ThreadingHTTPServer(("127.0.0.1",0),Fixture)
        threading.Thread(target=http.serve_forever,daemon=True).start()
        cfg.write_text(f'[providers.local]\nenabled=true\nmodel="test"\nendpoint="http://127.0.0.1:{http.server_port}"\n')

    def ask(q):
        r=subprocess.run([binary,"-q",q],env=env,text=True,capture_output=True,timeout=150)
        if r.returncode:
            tags=("HTTP 400","HTTP 403","HTTP 429","HTTP 503","plan JSON","Respuesta incompleta",
                  "objetivo","checks","Elemento desconocido","comprobación","revisión","Defensa local",
                  "misma acción","lectura","módulo","campo","consulta","pantalla","cambios","terminal",
                  "patrón","rondas","confirmación","estudio","read_file","ui_inspect","list_dir",
                  "prueba","archivo","Tarea incompleta","límite","válido","[failed]")
            print("Diagnóstico",r.returncode,[tag for tag in tags if tag in r.stdout+r.stderr])
            raise RuntimeError("Falló el CLI en "+q.split()[0])
        return r.stdout

    project=Path(home)/"work/projects/principal"
    def rows(sql):
        with sqlite3.connect(project/".presence/memory.db") as db:
            return db.execute(sql).fetchall()
    ask(":biblioteca contexto si")
    ask(":biblioteca oficial no")
    if not live:
        ask(question)
        assert seen[-1]["contexto"]["aprendizaje"]["pendiente"]
        assert rows("select q from study_questions where pending=1")
    book=Path(home)/"Manual Kestrelia.md"
    book.write_text(f"# Manual Kestrelia\nEl identificador de calibración de Kestrelia es {mark}. Este identificador se verifica al iniciar el instrumento.")
    ask(":estudiar "+str(book))
    for iteration in (1,2):
        ask(question)
        run=json.loads(rows("select data from runs order by seq desc limit 1")[0][0])
        assert mark in run["reply"] and "kestrelia" in run["reply"].lower(), (run["status"],run["provider"])
        assert run["status"]=="done"
        assert len(rows("select * from study_extracts"))==1
        if live:
            assert ("llama.cpp" if local else "Gemini") in run["provider"]
        else:
            assert seen[-1]["contexto"]["aprendizaje"]["reutilizada"]==(iteration==2)
        print("OK",run["provider"],"lectura",iteration,"identificador aleatorio correcto")
    ask(":biblioteca quitar 1")
    assert not rows("select * from study_extracts")
    print("OK invalidación tras retirar la fuente")
    if not local:
        ask("Convierte tu interfaz de DEM Studio en 3D con Blender online. Si no está disponible, prepara una alternativa local con un cubo 3D en CSS o WebGL en un módulo. Deja el código para revisión.")
        studio=Path(home)/"work/projects/dem-studio/.presence/memory.db"
        with sqlite3.connect(studio) as db:
            row=db.execute("select data,todo from runs order by seq desc limit 1").fetchone()
        run=json.loads(row[0])
        assert run["status"]=="pending", (run["status"],run["provider"],run["rounds"])
        if live and run["provider"]=="Editor local":
            assert "modules/cubo-3d.js" in row[1] and "alternativa parcial" in run["reply"]
            print("3D local tras rechazo de módulo" if "validación" in run["reply"] else "3D local por indisponibilidad del proveedor")
        else:
            assert ("Gemini" if live else "Ollama") in run["provider"]
        assert any(step["tool"] in ("write_file","patch_file") for step in run["steps"])
        assert any(term in row[1].lower() for term in ("rotatex","rotatey","translatez","webgl","perspective","matrix3d","three.js"))
        assert "#universe" in row[1] and "pointer-events:none" in row[1] and "aria-hidden" in row[1]
        print("OK",run["provider"],"· propuesta 3D en Studio para revisión, sin ejecutarla")
    if not live:
        ask(":biblioteca contexto no")
        ask(question)
        assert "pasajes" not in seen[-1]["contexto"]["aprendizaje"]
        path=project/"notas.txt"
        path.write_text("original")
        for i in range(2):
            start = len(seen)
            ask("Modifica el archivo notas.txt usando un anclaje único")
            assert any("ya falló" in step["ajuste"] for step in seen[start:])==(i==1),seen[start:]
            assert path.read_text()=="original"
        path.write_text("antiguo")
        ask("Modifica el archivo notas.txt usando un anclaje único")
        assert json.loads(rows("select data from runs order by seq desc limit 1")[0][0])["status"]=="pending"
        print("OK bloqueo de repetición y reconsideración al cambiar el archivo")
        env["DEM_WORKSPACE"]=home+"/malformed"
        failed = subprocess.run([binary,"-q","Convierte tu interfaz de DEM Studio en 3D. Prepara una alternativa local con un cubo 3D en CSS para el fallo simulado."], env=env, text=True, capture_output=True, timeout=150)
        assert failed.returncode != 0 and "Pausa de diagnóstico" in failed.stdout, failed.stdout+failed.stderr
        with sqlite3.connect(Path(env["DEM_WORKSPACE"])/"projects/dem-studio/.presence/memory.db") as db:
            raw,todo=db.execute("select data,todo from runs order by seq desc limit 1").fetchone()
        result=json.loads(raw)
        assert result["status"]=="failed" and result["recovery"]["paused"]
        assert len(result["recovery"]["failures"])==2 and not todo
        assert not (Path(env["DEM_WORKSPACE"])/"projects/dem-studio/modules/cubo-3d.js").exists()
        print("OK módulo inválido descartado, dos fallos y pausa persistida sin ejecutar")
        env["DEM_WORKSPACE"]=home+"/placement"
        cfg.write_text(f'[providers.local]\nenabled=true\nmodel="test"\nendpoint="http://127.0.0.1:{http.server_port}"\n')
        assert "[waiting]" in ask("Convierte tu interfaz en 3D con Blender online")
        answer=ask("en el fondo")
        assert "[pending]" in answer and "#universe" in answer and "#module-float" not in answer
        assert "cubo" not in seen[-1]["peticion"].lower()
        print("OK aclaración de alcance y continuación en el mismo proyecto")
        http.shutdown()
