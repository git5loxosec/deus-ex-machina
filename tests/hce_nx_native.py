"""Real Rust tokenizer + persistent ORT vs the pinned Python reference, no cloud inference."""
import argparse, json, os, pathlib, socket, subprocess, sys, time, urllib.request
import numpy as np
ROOT=pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/"scripts"))
from nx_e5 import Encoder, probability
from nx_context_gate import veto
from nx_shadow import load_head
from nx_context_audit import corpus
from nx_prospective import R_EN,D_EN,R_ES,D_ES

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--binary",required=True)
    p.add_argument("--assets",required=True)
    p.add_argument("--report",required=True)
    a=p.parse_args()
    head_path=ROOT/"models/nx-e5-head.json"
    head=load_head(head_path); e=Encoder(a.assets)
    args=[a.binary,a.assets,str(head_path),"2"]
    rows=[q[0] for q in corpus()]+R_EN+D_EN+R_ES+D_ES
    rows+=["  ¿Qué significa café? ","Hello 🌍","今の東京の天気とは","¿Cuál es la raíz cuadrada de 81?","A\u0301rbol y pingüino","¿Continúa el plan?", "Ｃｏｎｔｉｎｕｅ with the existing task"]
    rows+=["token "*180,"","a"*2050]
    proc=subprocess.Popen(args+["jsonl","embeddings"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    out=[]
    try:
        for q in rows:
            t=time.perf_counter()
            proc.stdin.write(json.dumps({"state":q},ensure_ascii=False)+"\n");proc.stdin.flush()
            line=proc.stdout.readline()
            assert line, f"native process exited: {proc.poll()}"
            v=json.loads(line); elapsed=(time.perf_counter()-t)*1000
            assert v["truncated"] is True and v["diagnostic_only"] is True
            if not q.strip() or len(q)>2048 or len(e.tok.encode("query: "+q).ids)>=128:
                assert v["answers"]=={} and "embedding" not in v;continue
            t=time.perf_counter(); ref=e.encode([q])[0]; py_ms=(time.perf_counter()-t)*1000
            emb=np.asarray(v["embedding"],dtype=np.float32)
            assert v["token_ids"]==e.tok.encode("query: "+q).ids,(q,v["token_ids"])
            err=float(np.max(np.abs(ref-emb)))
            p0=float(probability(ref.reshape(1,-1),head)[0])
            p1=v["answers"]["route"]["probabilities"]["routine"]
            assert err<1e-5 and abs(p1-p0)<1e-4,(q,err,p0,p1)
            assert veto(q)==v["context_veto"],(q,v["context_veto"])
            out.append({"query":q,"max_abs":err,"delta_p":abs(p0-p1),"native_ms":elapsed,"python_ms":py_ms,"veto":v["context_veto"]})
        proc.stdin.close(); assert proc.wait(timeout=10)==0
    finally:
        if proc.poll() is None: proc.kill();proc.wait()
    # Native endpoint, same persistent session shape with diagnostic-only decisions.
    with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
    server=subprocess.Popen(args+["http",str(port)])
    op=urllib.request.build_opener(urllib.request.ProxyHandler({}))
    def req(path,body):
        try:
            with op.open(urllib.request.Request(f"http://127.0.0.1:{port}"+path,body,{"Content-Type":"application/json"}),timeout=8) as r:return r.status,json.loads(r.read())
        except urllib.error.HTTPError as e:return e.code,None
    try:
        for _ in range(100):
            try:
                status,r=req("/v1/systemone",b'{"state":"What is a byte?"}')
                break
            except (ConnectionError,OSError):time.sleep(.1)
        else:raise RuntimeError("HTTP startup failed")
        assert status==200 and r["truncated"] is True and r["diagnostic_only"] is True and "embedding" not in r
        assert req("/v1/systemone",b'{"state":null}')[0]==400
        assert req("/bad",b'{}')[0]==400
        assert req("/v1/systemone",b"x"*16385)[0]==400
    finally: server.terminate();server.wait(timeout=5)
    # Ignore cold start from measurement (first embedding), preserve raw rows.
    print("PASS",len(out),"native parity rows, 3 invalid/long abstentions, HTTP four cases")
    report={"compared":len(out),"max_abs":max(r["max_abs"] for r in out),"max_delta_p":max(r["delta_p"] for r in out),"native_p50_ms":float(np.median([r["native_ms"] for r in out[1:]])),"native_p95_ms":float(np.percentile([r["native_ms"] for r in out[1:]],95)),"python_p50_ms":float(np.median([r["python_ms"] for r in out[1:]])),"rows":out,"http":"PASS","long_invalid":3,"session":"one persistent process"}
    pathlib.Path(a.report).write_text(json.dumps(report,ensure_ascii=False,indent=2)+"\n")
    print({k:v for k,v in report.items() if k!="rows"})
if __name__=="__main__":main()
