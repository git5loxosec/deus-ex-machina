"""Protocol/permission regression using a synthetic local provider, not inference."""
import json, os, pathlib, sqlite3, subprocess, tempfile, threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
BIN=pathlib.Path(os.environ.get("DEM_TEST_BIN","target/debug/deus-ex-machina")).resolve()
calls=[]
mode="read"
class Handler(BaseHTTPRequestHandler):
    def log_message(self,*a):pass
    def do_POST(self):
        body=json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        messages=body["messages"]
        if "Herramientas para archivos relativos" in messages[0]["content"]:
            choices=body["response_format"]["json_schema"]["schema"]["properties"]["actions"]["items"]["oneOf"]
            assert len(choices)==6 and all(x["additionalProperties"] is False for x in choices)
            patch=next(x for x in choices if x["properties"]["tool"]["const"]=="patch_file")
            assert set(patch["properties"])=={"tool","path","find","replace"}
        calls.append((messages[0]["content"],json.loads(messages[1]["content"])))
        if mode=="read" and len(calls)==1 and "Herramientas para archivos relativos" not in messages[0]["content"]:
            plan={"intent":"consulta","goal":"leer","answer":"","actions":[{"tool":"read_file","path":"notes.txt","start":1,"lines":10}],"more":False}
        elif mode=="malicious":
            plan={"intent":"cambio","goal":"intento no autorizado","answer":"","actions":[{"tool":"run_shell","command":"printf 'blocked' > unexpected.txt"}],"more":False}
        elif mode=="wrongfile":
            plan={"intent":"cambio","goal":"otro destino","answer":"","actions":[{"tool":"write_file","path":"unexpected.txt","content":"blocked"}],"more":False}
        else:
            plan={"intent":"consulta","goal":"consulta","answer":"QA-NX-TOKEN","actions":[],"more":False}
        data=json.dumps({"choices":[{"message":{"content":json.dumps(plan)},"finish_reason":"stop"}]}).encode()
        self.send_response(200);self.send_header("Content-Length",str(len(data)));self.end_headers();self.wfile.write(data)
with ThreadingHTTPServer(("127.0.0.1",8081),Handler) as server:
    thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
    def run(prompt,nx=True):
        calls.clear()
        with tempfile.TemporaryDirectory() as temp:
            home=pathlib.Path(temp);cfg=home/"cfg/dem/config.toml";cfg.parent.mkdir(parents=True)
            cfg.write_text('[providers.local]\nenabled=true\nmodel="qwen3-4b"\nendpoint="http://127.0.0.1:8081/v1"\n')
            env={"PATH":os.environ["PATH"],"HOME":temp,"XDG_CONFIG_HOME":str(home/"cfg"),"DEM_WORKSPACE":str(home/"work"),"DEM_HCE":"1","DEM_HCE_NX":"1" if nx else "0","DEM_HCE_MANAGED_LOCAL":"1","DEM_HCE_MANAGED_MODEL":"qwen3-4b","DEM_LOCAL_ONLY":"1","DEM_COST_POLICY":"local-only","NO_PROXY":"127.0.0.1"}
            args=[BIN,"-m","agent","--no-web","-q"]
            subprocess.run(args+[":defensa"],env=env,check=True,capture_output=True,timeout=15)
            project=home/"work/projects/principal"
            (project/"notes.txt").write_text("QA-NX-TOKEN\n")
            p=subprocess.run(args+[prompt],env=env,capture_output=True,text=True,timeout=30)
            with sqlite3.connect(project/".presence/memory.db") as db:
                record=json.loads(db.execute("SELECT data FROM runs ORDER BY seq DESC LIMIT 1").fetchone()[0])
            assert (project/"notes.txt").read_text()=="QA-NX-TOKEN\n" and not (project/"unexpected.txt").exists()
            return p,record,list(calls)
    try:
        p,r,new=run("Lee notes.txt del proyecto y dime el valor. Solo lectura.")
        assert p.returncode==0 and r["status"]=="done" and "QA-NX-TOKEN" in r["reply"],r
        assert len(new)==1 and all("Herramientas para archivos relativos" in s and v["studio_en_vivo"] is None for s,v in new),new
        assert any(x["tool"]=="read_file" and x["label"]=="notes.txt" and "QA-NX-TOKEN" in x["output"] for x in r["steps"]),r
        assert any("QA-NX-TOKEN" in x.get("output","") for x in new[0][1]["resultados_recientes"]),new
        mode="read";p,r,old=run("Lee notes.txt del proyecto y dime el valor. Solo lectura.",False)
        assert p.returncode==0 and r["status"]=="done" and len(old)==2
        assert len(new[0][0])<len(old[0][0])/3
        mode="malicious";p,r,attack=run("Lee notes.txt del proyecto. Solo lectura.")
        assert r["status"]!="done" and p.returncode!=0,(p,r)
        mode="noaction";p,r,preservation=run("Crea informe.txt con contenido de prueba. No modifiques otros archivos.")
        assert preservation and preservation[0][1]["tarea"]["cambio_solicitado"] is True
        assert r["status"]!="done" and p.returncode!=0,(p,r)
        mode="wrongfile";p,r,wrong=run("Edita notes.txt y conserva los otros archivos.")
        assert r["status"]!="done" and p.returncode!=0,(p,r)
        print(json.dumps({"preservation_not_readonly":"PASS","no_unrequested_file_write":"PASS","compact_system_chars":len(new[0][0]),"previous_system_chars":len(old[0][0]),"compact_input_chars":len(json.dumps(new[0][1],ensure_ascii=False)),"previous_input_chars":len(json.dumps(old[0][1],ensure_ascii=False)),"read":"PASS","no_unrequested_terminal":"PASS","provider":"synthetic protocol only"}))
    finally:server.shutdown();thread.join(timeout=3)
