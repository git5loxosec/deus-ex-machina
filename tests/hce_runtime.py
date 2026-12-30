"""Actual CLI across three simulated providers; no external inference."""
import json, os, sqlite3, subprocess, tempfile, threading
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from pathlib import Path
BIN=Path(os.environ.get("DEM_TEST_BIN","target/debug/deus-ex-machina")).resolve()
with ThreadingHTTPServer(("127.0.0.1",0),BaseHTTPRequestHandler) as server:
    class Handler(BaseHTTPRequestHandler):
        def log_message(self,*args): pass
        def do_POST(self):
            self.rfile.read(int(self.headers["Content-Length"]))
            calls.append(self.path)
            status,finish=replies.pop(0)
            if status != 200:
                self.send_error(status)
                return
            body=json.dumps({"choices":[{"finish_reason":finish,"message":{"content":json.dumps({"answer":"Consulta de prueba completada.","actions":[]})}}]}).encode()
            self.send_response(200);self.send_header("Content-Type","application/json")
            self.send_header("Content-Length",str(len(body)));self.end_headers();self.wfile.write(body)
    server.RequestHandlerClass=Handler
    thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
    def run(sequence):
        global calls,replies
        calls=[];replies=list(sequence)
        with tempfile.TemporaryDirectory() as d:
            home=Path(d);cfg=home/"cfg/dem/config.toml";cfg.parent.mkdir(parents=True)
            cfg.write_text("[providers.gemini]\nenabled=false\n"
                +f'[providers.huggingface]\nenabled=true\napi_key="synthetic"\nendpoint="http://127.0.0.1:{server.server_port}/unexpected-hf"\n'
                +f'[providers.openrouter]\nenabled=true\napi_key="synthetic"\nendpoint="http://127.0.0.1:{server.server_port}/unexpected-or"\nmodel="auto"\n'
                +"".join(
                f'[providers.{provider}]\nenabled=true\napi_key="synthetic"\nmodel="{provider}"\nendpoint="http://127.0.0.1:{server.server_port}/{provider}"\n'
                for provider in ("deepseek","mimo","openai")))
            env={"HOME":d,"XDG_CONFIG_HOME":str(home/"cfg"),"DEM_WORKSPACE":str(home/"work"),"PATH":os.environ["PATH"],"NO_PROXY":"127.0.0.1","DEM_HCE":"1"}
            subprocess.run([BIN,"-m","fallback","-q","Explica la relación entre galaxias elípticas y poblaciones estelares"],env=env,text=True,capture_output=True,timeout=25)
            with sqlite3.connect(home/"work/projects/principal/.presence/memory.db") as db:
                record=json.loads(db.execute("select data from runs order by seq desc limit 1").fetchone()[0])
            return record,list(calls)
    try:
        r,c=run([(503,None),(200,"stop")])
        assert r["status"]=="done" and c==["/deepseek/chat/completions","/mimo/chat/completions"],(r,c)
        r,c=run([(503,None),(503,None)])
        assert r["status"]=="failed" and len(c)==2,(r,c)
        r,c=run([(200,"length")])
        assert r["status"]=="failed" and c==["/deepseek/chat/completions"],(r,c)
        r,c=run([(401,None)])
        assert r["status"]=="failed" and len(c)==1,(r,c)
        print("PASS HCE actual CLI: unauthorized cloud providers skipped; distinct fallback only on unavailable provider; no same-provider retry, third dispatch, partial, or auth failure retry")
    finally: server.shutdown();thread.join(timeout=3)
