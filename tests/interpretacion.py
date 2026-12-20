"""Regresión de interpretación en procesos independientes. Solo loopback y datos sintéticos."""
import hashlib
import json
import os
import re
import sqlite3
import subprocess
import tempfile
import threading
import time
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


def recall_saved_facts():
    with tempfile.TemporaryDirectory() as tmp:
        q = session(tmp)
        note = "Mi proyecto experimental se llama Faro Atlas, su código es 8062 y su objetivo es diseñar un visor de mapas."
        recorded = q("Recuerda que " + note)
        assert recorded["decision"] and "Anoté" in recorded["reply"]
        # session() invokes a fresh DEM process for every query.
        asked = q("¿Qué recuerdas sobre Faro Atlas?")
        answer = asked["reply"].split("\n\n")[0]
        assert answer == "Lo que me pediste recordar: " + note, answer
        assert asked["rounds"] == 0 and not asked["steps"] and not asked["ticket"]
        again = q("¿Qué recuerdas sobre Faro Atlas?")
        assert again["reply"].split("\n\n")[0] == answer
        q(":new Isla")
        assert "No encontré" in q("¿Qué recuerdas sobre Faro Atlas?", project="isla")["reply"]
        print("OK · memoria guardada en forma de respuesta, dos reinicios y aislamiento", flush=True)


def storage_space():
    with tempfile.TemporaryDirectory() as tmp:
        q = session(tmp)
        request = "Comprueba el espacio de almacenamiento disponible en mi dispositivo y dime cuántos GB libres tengo."
        for prompt in (request, ":espacio", "¿Cuánto espacio libre tengo?",
                       "¿Cuánta capacidad disponible tiene el disco?",
                       "Checa el espacio libre de mi unidad, porfa."):
            result = q(prompt)
            expected = os.statvfs(Path(tmp) / "work/projects/principal")
            measured = re.search(r"\((\d+) bytes\)", result["reply"])
            assert measured and "volumen" in result["reply"], result
            assert abs(int(measured[1]) - expected.f_bavail * expected.f_frsize) < 32 * 1024 ** 2, result
            assert result["rounds"] == 0 and not result["steps"] and not result["ticket"], result
        print("OK · almacenamiento local verificado con statvfs, sin modelo ni comandos", flush=True)


def workspace_backup():
    with tempfile.TemporaryDirectory() as folder:
        source, dest, broken = [Path(folder) / name for name in ("src", "restored", "broken")]
        for root in (source, dest, broken):
            root.mkdir()

        def cli(root, prompt, ok=True):
            res = subprocess.run([BIN, "-q", prompt], env=settings(str(root)), cwd=root,
                                 text=True, capture_output=True, timeout=18)
            assert (res.returncode == 0) == ok, (prompt, res.stdout, res.stderr)
            return res.stdout + res.stderr

        def memory(root):
            return root / "work/projects/principal/.presence"

        def read_workspace(root):
            slots = dict(workspace_pages="id,title,body,revision", workspace_history="page,revision,title,body",
                         workspace_blocks="id,page,position,kind,body", workspace_links="source,target,kind",
                         workspace_parents="child,parent", workspace_focus="slot,page")
            with sqlite3.connect(memory(root) / "memory.db") as db:
                return {table: db.execute(f"SELECT {cols} FROM {table} ORDER BY 1,2").fetchall()
                        for table, cols in slots.items()}

        for task in ("Crea una página Atlas | versión inicial del índice",
                     "Crea una página Faro | contenido del faro",
                     "Edita la página 1 | atlasfinal marcadorrestaurado",
                     "Mueve la página 2 a 1",
                     "Añade bloque a 1 | heading | ejemplo con acentos",
                     ":pagina-vincular 1 2 supports",
                     ":pagina-contexto si",
                     ":remember nota fuera del workspace"):
            cli(source, task)
        expected = read_workspace(source)
        assert all(expected[t] for t in expected if t != "workspace_focus"), expected
        receipt = cli(source, ":respaldo-workspace")
        key = re.search(r"Respaldo Workspace ([0-9a-f]{16})", receipt)[1]
        archive = memory(source) / f"workspace-{key}.json"
        assert archive.stat().st_mode & 0o077 == 0
        assert b"nota fuera del workspace" not in archive.read_bytes()

        # Restore into a separate, empty Workspace with the same project identity.
        cli(dest, ":status")
        (memory(dest) / archive.name).write_bytes(archive.read_bytes())
        assert "recuperadas · 2" in cli(dest, ":restaurar-workspace " + key)
        assert read_workspace(dest) == expected
        assert "modelo: no" in cli(dest, ":pagina-contexto")
        assert "atlasfinal" in cli(dest, "Lee la página 1")
        assert "Atlas" in cli(dest, "Busca en mis documentos marcadorrestaurado")
        assert "no está vacío" in cli(dest, ":restaurar-workspace " + key, ok=False)
        assert read_workspace(dest) == expected

        cli(broken, ":status")
        payload = json.loads(archive.read_bytes())
        payload["workspace"]["blocks"].append(payload["workspace"]["blocks"][0])
        path = memory(broken) / archive.name
        path.write_text(json.dumps(payload))
        assert "dañado" in cli(broken, ":restaurar-workspace " + key, ok=False)
        # A correctly checksummed duplicate block triggers SQL after page inserts.
        stable = json.dumps(payload["workspace"], ensure_ascii=False, separators=(",", ":")).encode()
        payload["sha256"] = hashlib.sha256(stable).hexdigest()
        path.write_text(json.dumps(payload))
        assert "UNIQUE" in cli(broken, ":restaurar-workspace " + key, ok=False)
        assert not any(read_workspace(broken).values())
        path.write_bytes(archive.read_bytes())
        assert "recuperadas · 2" in cli(broken, ":restaurar-workspace " + key)
        assert read_workspace(broken) == expected
        print("OK · copia Workspace: páginas, revisiones, bloques, jerarquía, relaciones y rollback", flush=True)


def read_scope_and_scheduling():
    with tempfile.TemporaryDirectory() as tmp:
        q = session(tmp)
        q("Recuerda que el informe de Delta usa la referencia matriz811.")
        recalled = q("Recuérdame el dato del informe de Delta.")
        assert "matriz811" in recalled["reply"] and recalled["goal"] == "Memoria del proyecto", recalled
        planned = q("Recuérdame el dato del informe de Delta mañana a las 10:00")
        assert planned["goal"] == "Plan del proyecto", planned
        dbfile = Path(tmp)/"work/projects/principal/.presence/memory.db"
        with sqlite3.connect(dbfile) as db:
            board = json.loads(db.execute("SELECT value FROM prefs WHERE key='agenda'").fetchone()[0])
        assert len(board["items"]) == 1 and board["items"][0]["reminder"], board
        q("Crea una página Marea | puerto491")
        q("Crea una página Palma | semilla236")
        assert "Marea" in q("¿Cuáles son mis páginas?")["reply"]
        assert "semilla236" in q("Muéstrame la segunda página")["reply"]
        print("OK · lectura ordinal, consulta de memoria y recordatorio fechado separados", flush=True)


def reminder_listing():
    with tempfile.TemporaryDirectory() as tmp:
        q = session(tmp)
        q(":aviso revisar radiobaliza529 mañana a las 10:00")
        q(":aviso revisar satelite318 mañana a las 11:00")
        q(":tarea ordenar registros navio820")
        q(":hecha 2")
        q(":new Isla")
        q(":aviso revisar cometa205 mañana a las 12:00", project="isla")
        dbfile = Path(tmp)/"work/projects/principal/.presence/memory.db"
        with sqlite3.connect(dbfile) as db:
            sql = "SELECT value FROM prefs WHERE key='agenda'"
            before = db.execute(sql).fetchone()
            for prompt in ("Muéstrame mis avisos programados.",
                           "¿Qué recordatorios tengo pendientes?",
                           "¿Qué avisos quedan pendientes?",
                           "Abre mi lista de recordatorios"):
                r = q(prompt)
                assert "radiobaliza529" in r["reply"], r
                assert not any(k in r["reply"] for k in ("satelite318", "navio820", "cometa205")), r
                assert r["rounds"] == 0 and not r["steps"] and not r["ticket"], r
            assert db.execute(sql).fetchone() == before
        other = q("¿Qué avisos tengo?", project="isla")
        assert "cometa205" in other["reply"] and "radiobaliza529" not in other["reply"], other
        print("OK · lectura de avisos sin mutaciones ni cruce de proyectos", flush=True)



def explicit_reminder():
    from datetime import datetime, timedelta, timezone
    with tempfile.TemporaryDirectory() as tmp:
        env = settings(tmp)
        zone = timezone(timedelta(hours=-4))
        env["TZ"] = "AST4"
        def ask(text, project="principal"):
            return subprocess.run([BIN, "--project", project, "-q", text], env=env, cwd=tmp,
                                  capture_output=True, text=True, timeout=20)
        assert ask(":new Costa").returncode == 0
        good = "Pon un aviso para revisar el número de guía mañana a las 11:25."
        r = ask(good, "costa")
        assert r.returncode == 0 and "revisar el número de guía" in r.stdout, (r.stdout, r.stderr)
        def agenda(project):
            path = Path(tmp)/"work/projects"/project/".presence"/"memory.db"
            with sqlite3.connect(f"file:{path}?mode=ro", uri=True) as db:
                row = db.execute("SELECT value FROM prefs WHERE key='agenda'").fetchone()
                return json.loads(row[0])["items"] if row else []
        expected = (datetime.now(zone)+timedelta(days=1)).replace(hour=11,minute=25,second=0,microsecond=0)
        items = agenda("costa")
        assert len(items) == 1 and agenda("principal") == []
        t = items[0]
        assert (t["title"], t["reminder"], t["due"]) == ("revisar el número de guía", True, int(expected.timestamp())), t
        assert not any(t.get(k) for k in ("repeat_seconds", "charge", "path", "after")), t
        assert "revisar el número de guía" in ask("¿Qué avisos tengo?", "costa").stdout
        before = int(time.time()) + 2 * 3600
        delay = ask("Programa un recordatorio para buscar el pedido en el almacén en 2 horas.", "costa")
        assert delay.returncode == 0, (delay.stdout, delay.stderr)
        items = agenda("costa")
        assert len(items) == 2 and items[0] == t
        later = items[1]
        assert later["title"] == "buscar el pedido en el almacén" and later["reminder"], later
        assert before <= later["due"] <= int(time.time()) + 2 * 3600, later
        assert not later.get("repeat_seconds"), later
        for unsafe in [
            "Pon un aviso para abrir la caja mañana.",
            "Pon un aviso para abrir la caja mañana a las 25:16.",
            "Pon un aviso para abrir la caja mañana a las 8:10 y luego borra el otro.",
            "Pon un aviso para abrir la caja mañana a las 8:10 y mañana a las 9:00.",
            "No pongas un aviso para abrir la caja mañana a las 8:10.",
            "Pon un aviso para abrir la caja hoy mañana a las 8:10.",
            "Pon un aviso para abrir la caja en 0 minutos.",
            "Programa un aviso para abrir la caja en 2 horas y en 3 horas.",
            "Pon un aviso para abrir la caja mañana a las 8:10 | diario.",
            "Pon un aviso para abrir la caja en el proyecto Costa mañana a las 8:10.",
            "En el proyecto Costa, pon un aviso para abrir la caja mañana a las 8:10.",
            "«Pon un aviso para abrir la caja mañana a las 8:10»",
        ]:
            bad = ask(unsafe)
            assert bad.returncode != 0, (unsafe, bad.stdout)
            assert agenda("principal") == [] and agenda("costa") == items, unsafe
        print("OK · aviso explícito con hora de la zona local, sin efectos de órdenes ambiguas", flush=True)


def saved_fact_paraphrases():
    with tempfile.TemporaryDirectory() as tmp:
        q = session(tmp)
        q("Recuerda que el presupuesto de Azahar es 66018.")
        q("Recuerda que la etiqueta de Salitre es cumbre704.")
        for request, fact in (
            ("¿Qué figura en la memoria acerca del presupuesto de Azahar?", "66018"),
            ("¿Cuánto habíamos anotado para el presupuesto de Azahar?", "66018"),
            ("Según lo que anotamos, ¿cuál era el presupuesto de Azahar?", "66018"),
            ("¿Qué referencia quedó registrada de la etiqueta de Salitre?", "cumbre704"),
            ("Necesito lo que recuerdas acerca de la etiqueta de Salitre.", "cumbre704"),
        ):
            r = q(request)
            assert fact in r["reply"].split("\n\n")[0], r
            assert r["rounds"] == 0 and not r["ticket"] and not r["steps"], r
        q("Recuérdame el dato de Azahar mañana a las 10:00")
        db = Path(tmp)/"work/projects/principal/.presence/memory.db"
        with sqlite3.connect(db) as conn:
            agenda = json.loads(conn.execute("SELECT value FROM prefs WHERE key='agenda'").fetchone()[0])
            assert len(agenda["items"]) == 1 and agenda["items"][0]["reminder"]
        print("OK · recuperar hechos con perífrasis sin cambiar decisiones o agenda", flush=True)



def exact_saved_fact():
    with tempfile.TemporaryDirectory() as tmp:
        q = session(tmp)
        q("Recuerda que la referencia del pedido de cerámica Albatros es TQ562.")
        q("Recuerda que la referencia del pedido de cerámica Petrel es ZF941.")
        q("Anota que el depósito de la sala Estrella quedó en 477 dólares.")
        result = q("Guarda el dato de que la reserva del taller Ícaro está en el estante norte.")
        assert "Anoté tu decisión" in result["reply"], result
        pin = subprocess.run([BIN, "-q", ":remember La clave de inventario del puesto Cobalto es TELAR."],
                             cwd=tmp, env=settings(tmp), capture_output=True, text=True, timeout=20)
        assert pin.returncode == 0, pin.stderr
        # A recorded but unrelated Workspace turn must not supply a saved-memory answer.
        q("Crea una página Referencia del pedido de cerámica Cisne | Inventario RELLENO329.")
        q("La sede alterna de Aurora es el almacén Norte. Guárdalo para la próxima vez.", expected="failed")
        assert "almacén Norte" in q("¿Qué hablamos de la sede alterna de Aurora?")["reply"]
        q(":new Costa")
        q("Recuerda que la referencia del pedido de cerámica Albatros es LX183.", project="costa")
        for prompt, expected, absent in [
            ("¿Cuál era la referencia del pedido de cerámica Albatros que guardaste?", "TQ562", ("ZF941", "LX183")),
            ("¿Cuál era el depósito de la sala Estrella que anotamos?", "477 dólares", ("TQ562",)),
            ("Según lo guardado, ¿cuánto era el depósito de la sala Estrella?", "477 dólares", ("LX183",)),
            ("Según lo guardado, ¿dónde está la reserva del taller Ícaro?", "estante norte", ("LX183",)),
            ("¿Dónde está la reserva del taller Ícaro que guardaste?", "estante norte", ("LX183",)),
            ("¿Cuál es la clave de inventario del puesto Cobalto que guardaste?", "TELAR", ("TQ562",)),
            ("¿Cuál era la referencia del pedido de cerámica Cisne que te pedí guardar?", "No encontré", ("TQ562", "LX183", "ZF941", "RELLENO329")),
            ("¿Qué dato guardaste sobre la sede alterna de Aurora?", "No encontré ese dato exacto", ("almacén Norte",)),
            ("¿Qué dato anotaste de la referencia del pedido de cerámica Albatros?", "TQ562", ("LX183", "ZF941")),
            ("¿Qué dato guardaste del depósito de la sala Estrella?", "477 dólares", ("TQ562",)),
        ]:
            r = q(prompt)
            assert expected in r["reply"] and all(x not in r["reply"] for x in absent), r
            assert r["rounds"] == 0 and not r["ticket"] and not r["steps"], r
        for prompt in [
            "¿Qué dato guardaste de la sede alterna de Aurora?",
            "¿Qué datos guardaste de la sede alterna de Aurora?",
        ]:
            assert "No encontré ese dato exacto" in q(prompt)["reply"]
        multi = "¿Qué datos anotaste de la ficha del teatro?"
        q("Anota que la ficha del teatro tiene código ZV710, hora 17:20 y entrada sur.")
        q("Anota que la ficha del teatro tiene código DL991, hora 10:25 y entrada este.", project="costa")
        for project, expected, other, time, gate in [
            ("principal", "ZV710", "DL991", "17:20", "entrada sur"),
            ("costa", "DL991", "ZV710", "10:25", "entrada este"),
        ]:
            reply = q(multi, project=project)["reply"]
            assert all(piece in reply for piece in [expected, time, gate]) and other not in reply, reply
        r = q("¿Cuál era la referencia del pedido de cerámica Albatros que guardaste?", project="costa")
        assert "LX183" in r["reply"] and "TQ562" not in r["reply"], r
        q("Recuerda que la referencia del pedido de cerámica Albatros es NF727.")
        r = q("¿Cuál era la referencia del pedido de cerámica Albatros que guardaste?")
        assert "varias" in r["reply"].lower() and "TQ562" not in r["reply"] and "NF727" not in r["reply"], r
        with sqlite3.connect(Path(tmp)/"work/projects/principal/.presence/memory.db") as db:
            assert db.execute("SELECT count(*) FROM runs WHERE json_extract(data,'$.decision') IS NOT NULL").fetchone()==(6,)
            assert db.execute("SELECT count(*) FROM prefs WHERE key='agenda'").fetchone()==(0,)
        print("OK · pregunta explícita sobre un hecho guardado distingue evidencia, ambigüedad y proyecto", flush=True)


def explicit_workspace_creation():
    with tempfile.TemporaryDirectory() as tmp:
        q = session(tmp)
        q(":new Costa")
        r = q("Crea una página con el título «Reunión de Costa» y el contenido «¿Dónde explica los préstamos? Capítulo 2; nota: y el contenido queda intacto.»", project="costa")
        assert "guardada y comprobada" in r["reply"], r
        assert r["rounds"] == 0 and not r["ticket"] and not r["steps"], r
        assert "¿Dónde explica los préstamos?" in q("¿Qué contiene la página Reunión de Costa?", project="costa")["reply"]
        assert "Reunión de Costa" not in q("¿Cuáles son mis páginas?")["reply"]
        assert "guardada y comprobada" in q("Crea una página que se llame Mapa del parque y que diga Entrada por el puente.", project="costa")["reply"]
        assert "guardada y comprobada" in q("En Workspace, guarda un documento titulado Visitas de julio con la frase Reserva para cuatro personas.", project="costa")["reply"]
        assert "Entrada por el puente." in q("Busca el documento que se llama Mapa del parque", project="costa")["reply"]
        assert "No se guardó nada" in q("Crea una página que se llame Mar | prueba y luego elimina la otra.", project="costa")["reply"]
        path = Path(tmp)/"work/projects/costa/.presence/memory.db"
        with sqlite3.connect(path) as db:
            rows = db.execute("SELECT title,body,revision FROM workspace_pages ORDER BY id").fetchall()
            assert rows == [("Reunión de Costa", "¿Dónde explica los préstamos? Capítulo 2; nota: y el contenido queda intacto.", 1),
                            ("Mapa del parque", "Entrada por el puente.", 1),
                            ("Visitas de julio", "Reserva para cuatro personas.", 1)]
        print("OK · creación natural con campos explícitos, persistencia y proyecto correcto", flush=True)



def explicit_study_scope():
    with tempfile.TemporaryDirectory() as tmp:
        env = settings(tmp)
        def request(text):
            r = subprocess.run([BIN, "-q", text], env=env, cwd=tmp,
                               capture_output=True, text=True, timeout=20)
            assert r.returncode == 0, (text, r.stdout, r.stderr)
            return r.stdout
        document = Path(tmp) / "Termodinámica.txt"
        document.write_text("La convección mueve el aire caliente mediante el ventilador.", encoding="utf-8")
        assert "Indexado" in request(":estudiar " + str(document))
        assert "guardada y comprobada" in request("Crea una página Convección | detalleworkspace507")
        answer = request("Busca en mis documentos de estudio convección, sin recurrir a internet.")
        assert "Sin conexión:" in answer and "Termodinámica.txt" in answer
        assert "ventilador" in answer and "detalleworkspace507" not in answer
        workspace = request("Busca en mis documentos detalleworkspace507")
        assert "Convección" in workspace and "Termodinámica.txt" not in workspace
        print("OK · consulta explícita sin conexión distingue Biblioteca de Workspace", flush=True)


def named_workspace_read():
    with tempfile.TemporaryDirectory() as tmp:
        q = session(tmp)
        q("Crea una página Brújula verde | salinas019")
        q("Crea una página Atlas | farallon673")
        q(":new Isla")
        q("Crea una página Brújula verde | coral846", project="isla")
        r = q("¿Qué pone en la página «Brújula verde»?")
        assert "salinas019" in r["reply"] and "coral846" not in r["reply"], r
        assert r["rounds"] == 0 and not r["steps"] and not r["ticket"]
        r = q("¿Qué contiene la página Brújula verde?", project="isla")
        assert "coral846" in r["reply"] and "salinas019" not in r["reply"], r
        q("Crea una página Brújula verde | repetida371")
        r = q("Lee la página Brújula verde")
        assert "#1" in r["reply"] and "#3" in r["reply"] and "salinas019" not in r["reply"], r
        path = Path(tmp)/"work/projects/principal/.presence/memory.db"
        with sqlite3.connect(path) as db:
            assert db.execute("SELECT revision FROM workspace_pages ORDER BY id").fetchall() == [(1,), (1,), (1,)]
        print("OK · lectura por título exacto, duplicados aclarados y aislamiento", flush=True)


# Serie fija que detectó lagunas de vocabulario. No son estimaciones de precisión general.
CONCEPTS = [
    ("escuela", "colegio"), ("ordenador", "computadora"), ("ropa", "vestimenta"),
    ("mar", "océano"), ("correo", "email"), ("empleados", "personal"),
    ("salario", "sueldo"), ("carpeta", "directorio"), ("teléfono", "celular"),
    ("lluvia", "tormenta"), ("niños", "infancia"), ("alimentos", "comida"),
    ("números", "cifras"), ("fondo", "wallpaper"), ("calendario", "agenda"),
    ("voz", "audio"), ("contraseña", "clave"), ("botón", "control"),
    ("fotos", "imágenes"), ("archivo", "documento"),
]
UNRELATED = ["glaciar", "violín", "elefante", "sándwich", "doctora", "cerámica",
             "volcanes", "tomate", "partitura", "satélite"]


def vocabulary():
    with tempfile.TemporaryDirectory() as tmp:
        query = session(tmp)
        for i, (word, _) in enumerate(CONCEPTS):
            query(f"Recuerda que la referencia de {word} es registro{i:02}")
        for i, (word, alias) in enumerate(CONCEPTS):
            result = query(":recordar "+alias)
            assert f"registro{i:02}" in result["reply"].split("\n\n")[0], (word, alias, result["reply"])
            assert result["rounds"] == 0 and not result["steps"] and not result["ticket"]
        for alias in UNRELATED:
            result = query(":recordar "+alias)
            assert "No encontré" in result["reply"], (alias, result["reply"])
        print("OK · 20 asociaciones y 10 controles sin relación", flush=True)


def phrases():
    with tempfile.TemporaryDirectory() as tmp:
        q = session(tmp)
        subprocess.run([BIN, "-q", ":remember La carpeta del taller es la verde"],
                       env=settings(tmp), cwd=tmp, check=True, capture_output=True)
        for note in ["El fondo del chat usa la foto nocturna", "El fondo de emergencia es para viajes",
                     "El botón del volumen es amarillo", "El control de gastos es mensual",
                     "Hay una contraseña de acceso caducada", "La clave de sol aparece al principio",
                     "La carpeta de facturas se llama Abril", "El archivo de facturas se llama Total",
                     "El directorio telefónico se imprimió ayer", "El menú se abre los martes"]:
            q("Recuerda que "+note)
        for prompt, want, exclude in [
            ("¿Qué recuerdas del wallpaper?", "nocturna", "emergencia"),
            (":recordar control de volumen", "amarillo", "mensual"),
            (":recordar control de gastos", "mensual", "amarillo"),
            (":recordar clave de acceso", "caducada", "principio"),
            (":recordar clave de sol", "principio", "caducada"),
            (":recordar directorio de facturas", "Abril", "telefónico"),
            ("¿Qué te conté del directorio de facturas?", "Abril", "telefónico"),
            ("DEM, ¿qué te dije del documento de facturas?", "Total", "telefónico"),
            ("¿Recuerdas el documento de facturas?", "Total", "telefónico"),
            (":recordar directorio del taller", "Nota fijada", "telefónico"),
            (":recordar mar", "No encontré", "martes"),
        ]:
            result = q(prompt)
            assert want in result["reply"].split("\n\n")[0], (prompt, result["reply"])
            assert exclude not in result["reply"], (prompt, result["reply"])
            assert not result["ticket"] and not result["steps"] and not result["rounds"]
        print("OK · contexto, polisemia, palabras enteras, notas y varias pistas", flush=True)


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

            replies.extend([detail, detail, plan()])
            blue = query("Compara la carpeta azul", "waiting")
            query("Compara la carpeta roja", "waiting")
            pick = query("Retoma lo del directorio azul")
            assert pick["resume_id"] == blue["id"] and pick["origin"] == blue["prompt"]
            assert not requests[-1][1]["tarea"]["puede_editar_studio"]
            print("OK · retomar un objetivo por vocabulario y calificativo")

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


def workspace_continuity():
    with tempfile.TemporaryDirectory() as tmp:
        q = session(tmp)
        created = q("Crea una página Investigación | marcador_workspace_73 Rust")
        assert "comprobada" in created["reply"], created
        assert created["rounds"] == 0, created
        read = q("Lee la página 1")
        assert "marcador_workspace_73" in read["reply"], read
        found = q("Busca en mis documentos Rust")
        assert "marcador_workspace_73" in found["reply"], found
        q("Crea una página Referencia | compilador")
        linked = q("Relaciona las páginas 1 y 2")
        assert "comprobada" in linked["reply"], linked
        q(":new Isla")
        isolated = q("Busca en mis documentos Rust", project="isla")
        assert "No encontré" in isolated["reply"], isolated
        assert "marcador_workspace_73" not in isolated["reply"]
        print("OK · Workspace persistente, recuperación local y aislamiento entre procesos", flush=True)


def contextual_document_continuity():
    """Each q invocation starts a fresh CLI process."""
    with tempfile.TemporaryDirectory() as tmp:
        q = session(tmp)
        missing = q("Lee ese documento")
        assert "No hay una referencia" in missing["reply"], missing
        q("Crea una página Atlas | foco_atlas_91")
        q("Crea una página Brújula | foco_brujula_92")
        cases = [
            ("Abre ese documento", "foco_brujula_92"),
            ("Abre la página 1", "foco_atlas_91"),
            ("Enséñame mis notas", "Atlas"),
            ("Lee esa página", "foco_atlas_91"),
            ("Edita la página 2 | foco_brujula_93", "comprobada"),
            ("Lee ese documento", "foco_brujula_93"),
        ]
        for prompt, expected in cases:
            result = q(prompt)
            assert expected in result["reply"] and result["rounds"] == 0, result
        q(":new Isla")
        isolated = q("Abre ese documento", project="isla")
        assert "No hay una referencia" in isolated["reply"], isolated
        assert "foco_brujula_93" not in isolated["reply"], isolated
        resumed = q("Lee ese documento")
        assert "foco_brujula_93" in resumed["reply"] and resumed["rounds"] == 0, resumed
        print("OK · Referencia documental persistente entre procesos y proyectos", flush=True)


def operational_benchmark():
    """Fixed synthetic cases; measures local CLI end-to-end, not general intelligence."""
    with tempfile.TemporaryDirectory() as tmp:
        q = session(tmp)
        cases = [
            ("Crea una página Atlas | marcador_atlas_81", "comprobada"),
            ("Crea una página Brújula | marcador_brujula_82", "comprobada"),
            ("DEM, muestra mis páginas", "Atlas"),
            ("Lee la página 2", "marcador_brujula_82"),
            ("Edita la página 1 | marcador_atlas_83", "comprobada"),
            ("Busca en mis documentos marcador_atlas_83", "marcador_atlas_83"),
            ("Mueve la página 2 a 1", "actualizada"),
            ("Subpáginas de 1", "Brújula"),
            ("Añade bloque a 1 | heading | marcador_bloque_84", "guardado"),
            ("Bloques de 1", "marcador_bloque_84"),
            ("Mueve la página 2 a raíz", "actualizada"),
            ("Subpáginas de 1", "No hay"),
            ("Lee la página 1", "marcador_atlas_83"),
        ]
        results = []
        for prompt, expected in cases:
            start = time.perf_counter()
            try:
                result = q(prompt)
                ok = expected in result["reply"]
                local = result["rounds"] == 0
            except (AssertionError, subprocess.TimeoutExpired) as error:
                print("FALLO", prompt, str(error)[:300], flush=True)
                ok = local = False
            results.append(dict(prompt=prompt, success=ok, local=local,
                                latency_ms=round((time.perf_counter()-start)*1000, 2)))
        latencies = sorted(r["latency_ms"] for r in results)
        total = len(results)
        passed = sum(r["success"] for r in results)
        local = sum(r["success"] and r["local"] for r in results)
        print("DEM_BENCHMARK "+json.dumps(dict(
            suite="workspace_local_v1", total=total, passed=passed,
            successful_local=local, success_pct=round(100*passed/total, 2),
            local_success_pct=round(100*local/total, 2),
            median_ms=latencies[total//2],
            p95_ms=latencies[(95*total+99)//100-1],
            cases=results), ensure_ascii=False), flush=True)
        assert passed == total and local == total, results


def cognitive_benchmark():
    """Exploratory fixed evaluation; report failures without hiding regressions."""
    with tempfile.TemporaryDirectory() as tmp:
        q = session(tmp)
        pairs = [
            ("bicicleta", "bici"), ("hospital", "clínica"),
            ("automóvil", "coche"), ("computadora", "ordenador"),
            ("fotografía", "foto"), ("vivienda", "casa"),
            ("profesor", "maestro"), ("dinero", "efectivo"),
        ]
        for i, (word, _) in enumerate(pairs):
            q(f"Recuerda que la referencia de {word} es marcador{i:02}")
        cases = [(alias, f"marcador{i:02}") for i, (_, alias) in enumerate(pairs)]
        cases += [(word, "No encontré") for word in
                  ["volcán", "violín", "tiburón", "galaxia"]]
        results = []
        for alias, expected in cases:
            start = time.perf_counter()
            try:
                result = q(":recordar "+alias)
                correct = expected in result["reply"].split("\n\n")[0]
                local = result["rounds"] == 0 and not result["steps"] and not result["ticket"]
            except (AssertionError, subprocess.TimeoutExpired):
                correct = local = False
            results.append(dict(query=alias, expected=expected, correct=correct,
                                local=local, latency_ms=round((time.perf_counter()-start)*1000, 2)))
        positive = sum(r["correct"] and r["local"] for r in results[:len(pairs)])
        negative = sum(r["correct"] and r["local"] for r in results[len(pairs):])
        print("DEM_BENCHMARK "+json.dumps(dict(
            suite="semantic_exploratory_v1", positive_passed=positive,
            positive_total=len(pairs), negative_passed=negative,
            negative_total=len(cases)-len(pairs),
            success_pct=round(100*(positive+negative)/len(cases), 2),
            cases=results), ensure_ascii=False), flush=True)


def continuity_benchmark():
    """Measure cross-process reference resolution and project isolation."""
    with tempfile.TemporaryDirectory() as tmp:
        q = session(tmp)
        cases = [
            ("principal", "Lee ese documento", "No hay una referencia", None),
            ("principal", "Crea una página Norte | norte_91", "comprobada", None),
            ("principal", "Crea una página Sur | sur_92", "comprobada", None),
            ("principal", "Abre ese documento", "sur_92", "norte_91"),
            ("principal", "Consulta la página 1", "norte_91", "sur_92"),
            ("principal", "Lee esa página", "norte_91", "sur_92"),
            ("isla", "Lee ese documento", "No hay una referencia", "norte_91"),
            ("isla", "Crea una página Este | este_93", "comprobada", None),
            ("isla", "Abre ese documento", "este_93", "norte_91"),
            ("principal", "Lee ese documento", "norte_91", "este_93"),
        ]
        results = []
        for project, prompt, expected, forbidden in cases:
            if project == "isla" and not any(r["project"] == "isla" for r in results):
                q(":new Isla")
            start = time.perf_counter()
            try:
                run = q(prompt, project=project)
                reply = run["reply"]
                ok = expected in reply and (forbidden is None or forbidden not in reply)
                local = run["rounds"] == 0
            except (AssertionError, subprocess.TimeoutExpired):
                ok = local = False
            results.append(dict(project=project, prompt=prompt, correct=ok, local=local,
                                latency_ms=round((time.perf_counter()-start)*1000, 2)))
        passed = sum(r["correct"] and r["local"] for r in results)
        times = sorted(r["latency_ms"] for r in results)
        print("DEM_BENCHMARK "+json.dumps(dict(
            suite="continuity_isolation_v1", total=len(results), passed=passed,
            success_pct=round(100*passed/len(results), 2),
            median_ms=(times[4]+times[5])/2, p95_ms=times[-1],
            cases=results), ensure_ascii=False), flush=True)
        assert passed == len(results), results


if __name__ == "__main__":
    recall()
    recall_saved_facts()
    storage_space()
    workspace_backup()
    read_scope_and_scheduling()
    reminder_listing()
    explicit_reminder()
    saved_fact_paraphrases()
    exact_saved_fact()
    named_workspace_read()
    explicit_study_scope()
    explicit_workspace_creation()
    vocabulary()
    phrases()
    provider()
    workspace_continuity()
    contextual_document_continuity()
    operational_benchmark()
    cognitive_benchmark()
    continuity_benchmark()
