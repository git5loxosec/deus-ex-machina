#!/usr/bin/env python3
"""Compare real local Qwen with bounded Rust PAL and actual live model fallback."""
import argparse, importlib.util,json,math,statistics,subprocess,time
from pathlib import Path
spec=importlib.util.spec_from_file_location("v3",Path(__file__).with_name("bench-hce.py"))
v3=importlib.util.module_from_spec(spec);spec.loader.exec_module(v3)
HOLDOUT=[
 ("What is (19 + 3) * 7?","154"),("¿Cuánto es -13 más 21?","8"),
 ("In Python, -4**2","-16"),("En Python, sum(range(3,13,2))","35"),
 ("In Python, sum(range(9,-4,-3))","15"),("En Python, len([4,0,-7,8])","4"),
 ("In Rust, -17 % 5","-2"),("En Python, -17 % 5","3"),
 ("Subtract 13 from 28.","15"),("¿Cuánto es 8 * (2 + 9)?","88"),
 ("In Python, 2**3**2","512"),("¿Cuánto es 19 por 6?","114"),
 ("Add 36 and 78.","114"),("En Python, len([])","0"),
 ("What is the capital of Japan?","Tokyo"),("¿Qué elemento químico tiene símbolo Fe?","hierro"),
 ("In JSON, the literal for false.","false"),("En HTTP, código de recurso no encontrado.","404"),
 ("In JavaScript, typeof 42","number"),("En Python, nombre de la función para ordenar una lista y devolver una nueva.","sorted"),
 ("In SQL, clause that sorts rows.","ORDER BY"),("¿Cuántos bits tiene un byte?","8"),
 ("Binary representation of decimal 10.","1010"),("In Git, subcommand to show commit history.","log"),
]
def summarize(rows):
    t=sorted(r["elapsed_ms"] for r in rows)
    return {"n":len(rows),"correct":sum(r["correct"] for r in rows),"accuracy":sum(r["correct"] for r in rows)/len(rows),"p50_ms":statistics.median(t),"p95_ms":t[math.ceil(.95*len(t))-1],"rows":rows}
def run(binary,url,model,cases):
    v3.CASES=cases
    baseline=v3.benchmark(url,model)
    hybrid=[]
    for prompt,expected in cases:
        start=time.monotonic()
        r=subprocess.run([binary,"--hce-nx-eval",prompt],check=True,text=True,capture_output=True,timeout=5)
        value=json.loads(r.stdout)
        if value["answer"] is not None:
            result={"answer":value["answer"],"expected":expected,"correct":value["answer"].casefold()==expected.casefold() and value["actions"]==[],"actions_empty":value["actions"]==[],"source":"rust","case_sha256":v3.case_digest(prompt,expected)}
        else:
            v3.CASES=[(prompt,expected)]
            result=v3.benchmark(url,model)["cases"][0]
            result["source"]="llama.cpp"
        result["elapsed_ms"]=max(1,round((time.monotonic()-start)*1000))
        hybrid.append(result)
    return {"baseline":baseline,"hybrid":summarize(hybrid),"rust_count":sum(r["source"]=="rust" for r in hybrid)}
if __name__=="__main__":
    p=argparse.ArgumentParser();p.add_argument("--bin",required=True);p.add_argument("--endpoint",required=True);p.add_argument("--model",default="qwen3-4b");p.add_argument("--report",required=True)
    a=p.parse_args(); orig=list(v3.CASES); results={}
    for label,cases in [("v3",orig),("independent",HOLDOUT)]:
        results[label]=run(str(Path(a.bin).resolve()),v3.endpoint(a.endpoint),a.model,cases)
        Path(a.report).write_text(json.dumps(results,ensure_ascii=False,indent=2))
        print(label,results[label]["baseline"]["accuracy"],results[label]["hybrid"]["accuracy"],flush=True)
