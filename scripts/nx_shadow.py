#!/usr/bin/env python3
"""Unqualified E5/ONNX diagnostics only. Never emits an actionable route."""
import argparse
import json
import math
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
from nx_e5 import Encoder, MODEL_SHA, TOKENIZER_SHA, probability
from nx_context_gate import veto

def load_head(path):
    head=json.loads(Path(path).read_text())
    if (head.get("schema")!=1 or head.get("qualified") is not False
        or head.get("model_sha256")!=MODEL_SHA or head.get("tokenizer_sha256")!=TOKENIZER_SHA
        or len(head.get("coef",[]))!=384 or len(head.get("calibration",[]))!=2
        or not all(isinstance(x,(float,int)) and math.isfinite(x)
                   for x in [*head["coef"],*head["calibration"],head["intercept"]])):
        raise ValueError("Invalid shadow head")
    return head

def response(encoder,head,query):
    if not isinstance(query,str) or not query.strip() or len(query)>2048:
        raise ValueError("Invalid task")
    if len(encoder.tok.encode("query: "+query).ids)>=128:
        return {"truncated":True,"answers":{}}
    p=float(probability(encoder.encode([query]),head)[0])
    if not math.isfinite(p): raise ValueError("Invalid probability")
    # Mandatory abstention; Rust hce::decision explicitly rejects truncated responses.
    return {"truncated":True,"diagnostic_only":True,"context_veto":veto(query),"answers":{"route":{
        "type":"choice","choice":"routine" if p>=.5 else "deep",
        "probabilities":{"routine":p,"deep":1-p}}}}

def serve(enc,head,port):
    class Handler(BaseHTTPRequestHandler):
        def log_message(self,*args): pass
        def do_POST(self):
            self.connection.settimeout(5)
            try:
                size=int(self.headers.get("Content-Length","0"))
                if self.path!="/v1/systemone" or not 0<size<=16384:
                    self.send_error(400);return
                req=json.loads(self.rfile.read(size))
                if not isinstance(req,dict):raise ValueError("Invalid request")
                body=json.dumps(response(enc,head,req.get("state"))).encode()
            except (ValueError,TypeError,KeyError,OSError):
                self.send_error(400);return
            self.send_response(200);self.send_header("Content-Type","application/json")
            self.send_header("Content-Length",str(len(body)));self.end_headers();self.wfile.write(body)
    with HTTPServer(("127.0.0.1",port),Handler) as server:
        server.serve_forever()

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--assets",required=True)
    p.add_argument("--head",default=str(Path(__file__).resolve().parents[1]/"models/nx-e5-head.json"))
    p.add_argument("--port",type=int,default=8093)
    p.add_argument("--predict")
    a=p.parse_args()
    head=load_head(a.head); enc=Encoder(a.assets)
    if a.predict is not None: print(json.dumps(response(enc,head,a.predict)))
    else: serve(enc,head,a.port)
if __name__=="__main__": main()
