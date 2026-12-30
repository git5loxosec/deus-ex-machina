"""Physical-device acceptance entry point, never installs or dispatches cloud inference.
Run in Termux only when the candidate is explicitly deployed for QA.
Requires absolute paths to verified artifacts. This is not an attestation.
"""
import argparse, hashlib, json, os, pathlib, platform, shutil, subprocess, time
def sha(p):
    with open(p,"rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def main():
    p=argparse.ArgumentParser()
    for n in ("dem","native","llama","assets","head","model","report"):
        p.add_argument("--"+n,required=True)
    a=p.parse_args()
    if os.getuid()==0 or platform.machine() not in ("aarch64","arm64") or not shutil.which("getprop"):
        raise SystemExit("Require ARM64 Android/Termux, non-root; desktop unsupported")
    props={k:subprocess.check_output(["getprop",k],text=True).strip() for k in ("ro.build.version.sdk","ro.product.cpu.abi")}
    if props["ro.product.cpu.abi"]!="arm64-v8a":raise SystemExit("ARM64 required")
    if sha(a.model)!="7485fe6f11af29433bc51cab58009521f205840f5b4ae3a32fa7f92e8534fdf5":raise SystemExit("model SHA mismatch")
    def resources():
        r={"meminfo":pathlib.Path("/proc/meminfo").read_text().splitlines()[:5]}
        if shutil.which("termux-battery-status"):
            try:r["battery"]=json.loads(subprocess.check_output(["termux-battery-status"],timeout=8))
            except Exception:r["battery"]="unavailable"
        return r
    env={k:v for k,v in os.environ.items() if k in ("PATH","HOME","PREFIX","TMPDIR","LD_LIBRARY_PATH","LANG")}
    env.update(DEM_COST_POLICY="local-only",DEM_LOCAL_ONLY="1",DEM_HCE="1",DEM_HCE_NX="1")
    report={"props":props,"uid":os.getuid(),"page_size":os.sysconf("SC_PAGE_SIZE"),"sha":{k:sha(getattr(a,k)) for k in ("dem","native","llama","model")},"before":resources()}
    def checked(argv,stdin=None,timeout=30):
        start=time.monotonic()
        r=subprocess.run(argv,input=stdin,text=True,capture_output=True,env=env,timeout=timeout)
        return {"code":r.returncode,"ms":round((time.monotonic()-start)*1000),"stdout":r.stdout[:4096],"stderr":r.stderr[:4096]}
    report["dem"]=checked([a.dem,"--hce-nx-eval","Cuánto es 17 por 3"])
    native=checked([a.native,a.assets,a.head,"2","jsonl"],'{"state":"¿Qué es un byte?"}\n',120)
    report["native"]=native
    report["llama_version"]=checked([a.llama,"--version"])
    # Run actual local CPU generation (not merely a version/symbol check).
    import urllib.request
    op=urllib.request.build_opener(urllib.request.ProxyHandler({}))
    import socket
    with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
    log=pathlib.Path(a.report).with_suffix(".llama.log")
    with log.open("w") as f:
        proc=subprocess.Popen([a.llama,"-m",a.model,"--host","127.0.0.1","--port",str(port),"-t","2","-c","2048","-ngl","0","--alias","qwen3-4b","--no-webui"],env=env,stdout=f,stderr=f)
        try:
            url=f"http://127.0.0.1:{port}"
            for _ in range(180):
                if proc.poll() is not None:raise RuntimeError("llama startup failed")
                try:
                    with op.open(url+"/health",timeout=2) as r:
                        if r.status==200:break
                except OSError:time.sleep(1)
            else:raise RuntimeError("health timeout")
            start=time.monotonic()
            body={"model":"qwen3-4b","messages":[{"role":"user","content":"Answer only the number: 7+5"}],"max_tokens":32,"temperature":0,"chat_template_kwargs":{"enable_thinking":False}}
            req=urllib.request.Request(url+"/v1/chat/completions",json.dumps(body).encode(),{"Content-Type":"application/json"})
            with op.open(req,timeout=120) as r:response=json.load(r)
            report["qwen"]={"ms":round((time.monotonic()-start)*1000),"response":response}
        except Exception as e:report["qwen"]={"error":str(e)}
        finally:
            proc.terminate()
            try:proc.wait(timeout=10)
            except subprocess.TimeoutExpired:proc.kill();proc.wait()
    def decoded(value):
        try:return json.loads(value["stdout"])
        except (KeyError,ValueError):return {}
    dem=decoded(report["dem"])
    nx=decoded(report["native"])
    try:qwen=report["qwen"]["response"]["choices"][0]["message"]["content"].strip()
    except (KeyError,IndexError,TypeError,AttributeError):qwen=""
    report["checks"]={
        "dem":report["dem"]["code"]==0 and str(dem.get("answer",dem.get("reply",""))).strip()=="51",
        "native":report["native"]["code"]==0 and nx.get("truncated") is True and nx.get("diagnostic_only") is True and bool(nx.get("answers",{}).get("route")),
        "llama_version":report["llama_version"]["code"]==0,
        "qwen":qwen=="12",
    }
    report["passed"]=all(report["checks"].values())
    report["after"]=resources()
    pathlib.Path(a.report).write_text(json.dumps(report,ensure_ascii=False,indent=2)+"\n")
    return 0 if report["passed"] else 1
if __name__=="__main__":raise SystemExit(main())
