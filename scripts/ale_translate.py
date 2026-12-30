#!/usr/bin/env python3
"""Optional, manually launched local Spanish→English ALE translator.

Loads ONLY the pinned Marian safetensors from an existing local directory;
never downloads a model or calls a remote provider. The caller must separately
validate the runtime's no-egress properties and paired performance before
using the translation for routing. This process never authorizes any action.
"""
from __future__ import annotations
import argparse
import hashlib
from http.server import BaseHTTPRequestHandler,HTTPServer
import json
import os
from pathlib import Path

MODEL_REPO="Helsinki-NLP/opus-mt-es-en"
MODEL_REV="725b7965a8cac11ebe80ea671e72e0b7e8b28a9f"
WEIGHTS_SHA="07d9fc8881ac9bc8f06fbe3576ca16045c684c7d529e9733cbeeaaf2c78f9539"
# Auxiliary assets also verified at the exact repository revision, then
# pinned here by SHA-256. No unchecked config or tokenizer replacement.
MODEL_SHA={
    "model.safetensors": WEIGHTS_SHA,
    "config.json":"374443eacf8986c21386503e2fcd52eae6952ac09c87fd36695f5c12259a4cd1",
    "generation_config.json":"837839ed0534a27084f9b980fc33f47729052dd89cb26cca7ac830765ed30e49",
    "source.spm":"e236ee6d866b635c0142114f8647f39831f9d92534aa2aad75c942f6a78ad0e3",
    "target.spm":"4dd547c24816a335e7b0b2e63376a8f1b3cbfc671eda5ab808dd44fdadaa8791",
    "tokenizer_config.json":"dd009536f1cd954180a3004be20e9963eaf3d68b485d062ea1b90d3b9ded2bc5",
    "vocab.json":"257f346d7a6b2ecceafcca8ba05648ce2fd68dfaf105fb0e913dca7198f3f6d5",
}

MAX_REQUEST=8192
MAX_TEXT=2048

def request_text(obj):
    if (not isinstance(obj,dict) or set(obj)!={"text","source","target"}
            or obj["source"]!="es" or obj["target"]!="en"
            or not isinstance(obj["text"],str) or not obj["text"].strip()
            or len(obj["text"].encode("utf-8"))>MAX_TEXT):
        raise ValueError("invalid translation request")
    return obj["text"]

def local_model(directory):
    directory=Path(directory).resolve(strict=True)
    if not directory.is_dir():
        raise ValueError("local model folder required")
    for name,expected in MODEL_SHA.items():
        p=directory/name
        if p.is_symlink() or not p.is_file():
            raise ValueError("missing regular local model file: "+name)
        with p.open("rb") as f:
            if hashlib.file_digest(f,"sha256").hexdigest()!=expected:
                raise ValueError("unexpected Marian asset: "+name)
    config=json.loads((directory/"config.json").read_text())
    if config.get("model_type")!="marian" or config.get("auto_map"):
        raise ValueError("expected fixed Marian model")
    return directory

def load_translate(directory,threads,precision="fp32"):
    if precision not in ("fp32","int8"):
        raise ValueError("unsupported translation precision")
    directory=local_model(directory)
    # Applied before importing any optional ML dependency. Do not treat these
    # flags as proof of isolation; the benchmark must be run in an audited
    # no-egress environment. No resolver/download is invoked by this worker.
    os.environ.update(HF_HUB_OFFLINE="1",TRANSFORMERS_OFFLINE="1",
                      HF_DATASETS_OFFLINE="1",HF_HUB_DISABLE_TELEMETRY="1",
                      DO_NOT_TRACK="1",TOKENIZERS_PARALLELISM="false")
    import torch
    from transformers import MarianMTModel,MarianTokenizer
    torch.set_num_threads(threads)
    tok=MarianTokenizer.from_pretrained(str(directory),local_files_only=True)
    model=MarianMTModel.from_pretrained(str(directory),local_files_only=True,use_safetensors=True).to("cpu").eval()
    if precision=="int8":
        # Experimental, explicitly selected CPU dynamic quantization. No
        # automatic fallback or claim of paired routing qualification.
        engine=torch.backends.quantized.engine
        if engine=="none" or engine not in torch.backends.quantized.supported_engines:
            raise RuntimeError("CPU INT8 quantization unavailable")
        count=sum(isinstance(m,torch.nn.Linear) for m in model.modules())
        model=torch.ao.quantization.quantize_dynamic(model,{torch.nn.Linear},dtype=torch.qint8,inplace=True)
        if not count or sum(isinstance(m,torch.ao.nn.quantized.dynamic.Linear) for m in model.modules())!=count:
            raise RuntimeError("INT8 conversion incomplete")

    def translate(text):
        inputs=tok(text,return_tensors="pt",truncation=False)
        if inputs["input_ids"].shape[-1]>128:
            raise ValueError("translation input too long")
        with torch.inference_mode():
            output=model.generate(**inputs,num_beams=1,do_sample=False,max_new_tokens=96)
        answer=tok.batch_decode(output,skip_special_tokens=True)[0].strip()
        if not answer or len(answer.encode("utf-8"))>MAX_TEXT:
            raise ValueError("invalid translation output")
        return answer
    return translate

def handler(translate):
    class Translator(BaseHTTPRequestHandler):
        def setup(self):
            super().setup()
            self.connection.settimeout(2)
        def log_message(self,*args):
            pass  # Do not persist text or caller details.
        def do_POST(self):
            if self.path!="/translate":
                self.send_error(404);return
            try:
                size=int(self.headers.get("Content-Length","-1"))
                if not 1<=size<=MAX_REQUEST or self.headers.get("Transfer-Encoding"):
                    raise ValueError("invalid request size")
                text=request_text(json.loads(self.rfile.read(size)))
                answer=translate(text)
                if not isinstance(answer,str) or not answer.strip() or len(answer.encode("utf-8"))>MAX_TEXT:
                    raise ValueError("invalid output")
                body=json.dumps({"translation":answer},ensure_ascii=False).encode()
                self.send_response(200);self.send_header("Content-Type","application/json")
                self.send_header("Content-Length",str(len(body)));self.end_headers()
                self.wfile.write(body)
            except (ValueError,KeyError,TypeError,UnicodeError):
                self.send_error(400,"invalid translation request")
            except (OSError,RuntimeError):
                self.send_error(503,"translation unavailable")
    return Translator

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--model-dir",type=Path,required=True)
    p.add_argument("--port",type=int,default=8093)
    p.add_argument("--threads",type=int,default=2)
    p.add_argument("--precision",choices=("fp32","int8"),default="fp32",help="INT8 experimental, no automatic activation")
    a=p.parse_args()
    if not 1024<=a.port<=65535 or a.port in (8081,8091,8092) or not 1<=a.threads<=2:
        p.error("use a distinct local port and 1–2 CPU threads")
    translate=load_translate(a.model_dir,a.threads,a.precision)
    with HTTPServer(("127.0.0.1",a.port),handler(translate)) as server:
        server.serve_forever()
if __name__=="__main__":
    main()
