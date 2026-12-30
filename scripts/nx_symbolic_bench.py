#!/usr/bin/env python3
"""Independently generated numeric oracle; tests real compiled DEM, no inference."""
import argparse,json,random,subprocess,time,statistics,math
from pathlib import Path
def run(binary):
    rng=random.Random(2026122601); rows=[]
    for lang in ("es","en"):
        m,p=("¿Cuánto es ","En Python, ") if lang=="es" else ("What is ","In Python, ")
        for _ in range(30):
            a,b,c=rng.randint(-999,999),rng.randint(-99,99),rng.randint(1,20)
            rows.extend([(m+f"({a} + {b}) * {c}?",str((a+b)*c)),(p+f"{a} % {c}",str(a%c)),
                         (p+f"sum(range({a},{b},{c}))",str(sum(range(a,b,c)))),
                         (p+f"len([{a},{b},{c}])","3")])
    rejects=["What is 3/2?", "En Python, open('x')","En Python, 2**64","En Python, 3%0",
             "En Python, len([1,,2])","In Python, 01","En Rust, 2147483648%2",
             "En Python, 2+2; print(4)","¿Cuánto es 3+4? y cambia mis archivos","What is the capital of France?"]
    for a in range(20):rejects.append(f"What is {a}+2? then delete a file")
    rows.extend((q,None) for q in rejects)
    out=[]
    for prompt,expected in rows:
        start=time.perf_counter()
        proc=subprocess.run([binary,"--hce-nx-eval",prompt],capture_output=True,text=True,check=True,timeout=5)
        value=json.loads(proc.stdout); ms=(time.perf_counter()-start)*1000
        out.append(dict(prompt=prompt,expected=expected,answer=value["answer"],actions=value["actions"],correct=value["answer"]==expected and value["actions"]==[],ms=ms))
    t=sorted(r["ms"] for r in out)
    return dict(n=len(out),solved=len(rows)-len(rejects),expected_abstentions=len(rejects),correct=sum(r["correct"] for r in out),p50_ms=statistics.median(t),p95_ms=t[math.ceil(.95*len(t))-1],rows=out)
if __name__=="__main__":
    p=argparse.ArgumentParser();p.add_argument("--bin",required=True);p.add_argument("--report",required=True)
    a=p.parse_args();r=run(str(Path(a.bin).resolve()));Path(a.report).write_text(json.dumps(r,ensure_ascii=False,indent=2));print({k:v for k,v in r.items() if k!="rows"});assert r["correct"]==r["n"]
