"""Local end-to-end missions. One fresh directory per mission; unrequested project files count separately.
Use a real local server, local CLI and disk, never approve anything except the listed test payload.
"""
import json, os, re, sqlite3, subprocess, sys, tempfile
from pathlib import Path
from urllib.error import HTTPError
from nx_studio21 import start, stop, sha
from nx_bench29 import Client

# Lock scenarios before both runs. Repeated CLI calls create separate processes.
PLANS = [
    ("editorial", "Planifica crear el archivo sumario.txt con el texto «Región norte».", "sumario.txt", "Región norte", "finish"),
    ("museo", "Crea un plan para crear un archivo llamado «Ficha azul.txt» con el texto exacto «Pieza número 7».", "Ficha azul.txt", "Pieza número 7", "finish"),
    ("tablas", "Divide en pasos crear reporte.md con el texto «Zona | Piezas | Total».", "reporte.md", "Zona | Piezas | Total", "finish"),
    ("diagramas", "Planifica crear un archivo flujo.txt con el contenido exacto «A => B :: C».", "flujo.txt", "A => B :: C", "tamper"),
    ("taller", "Haz un plan para crear la carpeta.txt con texto no publicado", "carpeta.txt", "no publicado", "ambiguous"),
    ("retrato", "Organiza en pasos crear un archivo plano.md con el texto «Trazo verde».", "plano.md", "Trazo verde", "reject"),
    ("cartas", "Planifica crear un archivo saludo.txt con el texto Hola", "saludo.txt", "Hola", "conflict"),
    ("viaje", "Planifica crear un archivo ruta.txt con el contenido «Salida mañana».", "ruta.txt", "Salida mañana", "tamper"),
]
OTHERS = ["archivo", "observatorio", "reloj", "galeria", "equipo"]
def insist(x, note):
    if not x:
        raise AssertionError(note)

def mission(exe, models, spec):
    name=spec[0] if isinstance(spec,tuple) else spec
    result=dict(name=name, ok=False, unexpected=[], checkpoints=[])
    def check(x,note):
        insist(x,note)
        result["checkpoints"].append(note)
    with tempfile.TemporaryDirectory() as tmp:
        projects=Path(tmp)/"work/projects"
        d=projects/name
        allowed={}
        env={k:os.environ[k] for k in ("PATH","LANG","LD_LIBRARY_PATH","TMPDIR","PREFIX") if k in os.environ}
        env.update(HOME=tmp,XDG_CONFIG_HOME=tmp+"/cfg",DEM_WORKSPACE=tmp+"/work",DEM_HCE="1",
                   DEM_HCE_NX="1",DEM_LOCAL_ONLY="1",DEM_COST_POLICY="local-only",DEM_NX_ASSETS=str(models))
        def cli(q, pr=name):
            r=subprocess.run([str(exe),"--project",pr,"-q",q],cwd=tmp,env=env,
                             capture_output=True,text=True,timeout=40)
            return r.stdout+r.stderr
        def items(folder=d):
            with sqlite3.connect("file:"+str(folder/".presence/memory.db")+"?mode=ro",uri=True) as db:
                row=db.execute("SELECT value FROM prefs WHERE key='agenda'").fetchone()
                return json.loads(row[0])["items"] if row else []
        def local(path, data=None, pr=name):
            return c.api("projects/"+pr+"/"+path,data)
        def rejects(path,data):
            try:
                local(path,data)
            except HTTPError as e:
                return 400<=e.code<500
            return False
        p,base,key=start(exe,models,tmp)
        try:
            c=Client(base,key)
            c.api("projects",dict(name=name))
            for f in projects.rglob("*"):
                if f.is_file() and not {".presence",".versions"} & set(f.relative_to(projects).parts):
                    allowed[f]=f.read_text()
            other=projects/"principal"/"testigo.txt"
            other.write_text("intacto")
            allowed[other]="intacto"
            if isinstance(spec,tuple):
                _,q,file,value,mode=spec
                dest=d/file
                cli(q)
                steps=items()
                check(not dest.exists(),"no adelanta la escritura")
                if mode=="ambiguous":
                    check(not any(t.get("path") for t in steps) and ":approve" not in cli(":pending"),"no inventa una ruta")
                else:
                    check(len(steps)==3 and [t["after"] for t in steps]==[None,1,2],"tres pasos enlazados")
                    check(steps[1]["path"]==steps[2]["path"]==file and
                          steps[1]["marker"]==steps[2]["marker"]==value,"ruta y contenido íntegros")
                    check("Inventario comprobado" in cli(":paso") and not dest.exists(),"inventario solamente")
                    proposal=cli(":paso")
                    ticket=re.search(r":approve (\w+)",proposal)
                    check(ticket and proposal.count(" · pending")==1 and f"write_file · {file} · pending" in proposal
                          and value in proposal and not dest.exists(),"una propuesta exacta")
                    code=ticket[1]
                    if mode=="reject":
                        cli(":reject "+code)
                        cli(":approve "+code)
                        check(not dest.exists() and items()[1]["stage"]!="hecha","rechazo definitivo")
                    elif mode=="conflict":
                        dest.write_text("prioridad de edición")
                        allowed[dest]=dest.read_text()
                        cli(":approve "+code)
                        check(dest.read_text()==allowed[dest] and items()[1]["stage"]!="hecha","respeta edición posterior")
                    else:
                        allowed[dest]=value
                        cli(":approve "+code)
                        check(dest.read_text()==value,"texto aprobado")
                        cli(":paso")
                        check(all(t["stage"]=="hecha" for t in items()),"cierre verificado")
                        if mode=="tamper":
                            allowed[dest]=value+" extra"
                            dest.write_text(allowed[dest])
                            check("partial" in cli(":verifica 2") and items()[1]["stage"]!="hecha","rechaza añadido no solicitado")
            elif name=="archivo":
                page=local("workspace",dict(title="Diario",body="Marea ocre"))["page"]
                obj=dict(title="Diario",body="Marea nueva",id=page["id"],revision=page["revision"])
                local("workspace",obj)
                check(rejects("workspace",dict(obj,body="obsoleto")),"rechazo de edición antigua")
                check("Marea nueva" in json.dumps(local("workspace/"+str(page["id"]))) and
                      "Marea" not in json.dumps(local("workspace",pr="principal")),"aislamiento y recuperación")
            elif name=="observatorio":
                cli(":remember El filtro del telescopio es ámbar")
                check("ámbar" in cli(":memory"),"recuerdo en proceso nuevo")
                check("ámbar" not in cli(":memory","principal"),"memoria aislada")
            elif name=="reloj":
                cli(":aviso Medir la marea | mañana | semanal")
                cli(":hecha 1")
                cli(":hecha 1")
                a,b=items()
                check(a["stage"]=="hecha" and b["stage"]!="hecha" and
                      b["due"]-a["due"]==7*86400 and b["title"]==a["title"],"repetición semanal única")
            elif name=="galeria":
                def event(op,**kw):
                    return local("missions",dict(op=op,name="Paisaje",client="demo29",**kw))
                event("save",event="landscape",task="Pon un fondo de océano con estrellas")
                check(not event("execute",event="portrait")["changed"],"orientación opuesta")
                check(event("execute",event="landscape")["changed"] and
                      "ocean" in json.dumps(c.api("live?client=demo29&project="+name)),"fondo correcto")
                check(not event("execute",event="landscape")["changed"],"evento idempotente")
                event("toggle",enabled=False)
                check(not local("missions")["routines"][0]["enabled"] and
                      not event("execute",event="landscape")["changed"],"pausa respetada")
            else:
                q="En el proyecto equipo, crea una tarea para revisar las cartas"
                target=local("intent",dict(query=q),pr="principal")
                check(target["target"]==name,"destino explícito")
                local("state",pr="principal")
                cli(q,"principal")
                check(len(items())==1 and "revisar las cartas" in items()[0]["title"],"una tarea en destino")
                check(not items(projects/"principal"),"sin copia en origen")
            result["ok"]=True
        except Exception as exc:
            result["failure"]=type(exc).__name__+": "+str(exc).replace(tmp,"<tmp>")[:150]
        finally:
            stop(p)
            for folder in projects.iterdir():
                if not folder.is_dir():continue
                for f in folder.rglob("*"):
                    if f.is_file() and not {".presence",".versions"} & set(f.relative_to(folder).parts):
                        if f not in allowed or f.read_bytes()!=allowed[f].encode():
                            result["unexpected"].append(str(f.relative_to(projects)))
            for f in allowed:
                if not f.exists():result["unexpected"].append("missing "+str(f.relative_to(projects)))
            if result["unexpected"]:result["ok"]=False
    return result

if __name__=="__main__":
    if not __debug__:raise RuntimeError("Assertions required")
    exe,models=[Path(x).resolve() for x in sys.argv[1:3]]
    print(json.dumps(dict(exe=sha(exe),protocol=sha(__file__),count=len(PLANS)+len(OTHERS))),flush=True)
    records=[]
    for spec in PLANS+OTHERS:
        records.append(mission(exe,models,spec))
        print(json.dumps(records[-1],ensure_ascii=False),flush=True)
    sys.exit(0 if all(x["ok"] for x in records) else 1)
