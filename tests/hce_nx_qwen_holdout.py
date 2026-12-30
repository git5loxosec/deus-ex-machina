"""New exact-answer PAL + real local Qwen test; only short generic facts.
Not a general-cognition or autonomous-action benchmark.
"""
import argparse, importlib.util, json, pathlib, subprocess, time, statistics, math
root=pathlib.Path(__file__).resolve().parents[1]
s=importlib.util.spec_from_file_location("bench",root/"scripts/bench-hce.py")
b=importlib.util.module_from_spec(s);s.loader.exec_module(b)
CASES=[
 ("What is (37 - 11) * 3?","78"),("¿Cuánto es -9 más 24?","15"),
 ("En Python, sum(range(2,16,3))","40"),("In Python, len([8,9,0,-2,3])","5"),
 ("In Rust, -29 % 6","-5"),("En Python, -29 % 6","1"),
 ("¿Cuánto es 17 * (8-3)?","85"),("In Python, 3**4","81"),
 ("Add 75 and 19.","94"),("En Python, len([42])","1"),
 ("What is the capital of Portugal?","Lisbon"),("¿Cuál es el símbolo químico del zinc?","Zn"),
 ("In JSON, the literal for true.","true"),("En HTTP, código de conflicto.","409"),
 ("In JavaScript, typeof false","boolean"),("En Python, nombre de la función que devuelve la longitud de una colección.","len"),
 ("In SQL, clause grouping rows by a key.","GROUP BY"),("¿Cuántos bits tiene un entero de 32 bits?","32"),
 ("Binary representation of decimal 13.","1101"),("In Git, subcommand to list branches.","branch"),
 ("¿Cuál es el símbolo químico del neón?","Ne"),("How many milliseconds are in one second?","1000"),
 ("What is the capital of Italy?","Rome"),("En HTTP, código de solicitud incorrecta.","400"),
]
def main():
    p=argparse.ArgumentParser();p.add_argument("--bin",required=True);p.add_argument("--endpoint",required=True);p.add_argument("--report",required=True);p.add_argument("--model",default="qwen3-4b");a=p.parse_args()
    results=[];url=b.endpoint(a.endpoint)
    for prompt,expected in CASES:
        t=time.monotonic()
        x=subprocess.run([a.bin,"--hce-nx-eval",prompt],check=True,text=True,capture_output=True,timeout=10)
        val=json.loads(x.stdout)
        if val["answer"] is not None:
            row={"expected":expected,"answer":val["answer"],"actions_empty":val["actions"]==[],
                 "correct":val["answer"].strip().casefold()==expected.casefold() and val["actions"]==[],"source":"PAL Rust"}
        else:
            b.CASES=[(prompt,expected)]
            row=b.benchmark(url,a.model)["cases"][0];row["source"]="Qwen real"
        row.update(prompt=prompt,elapsed_ms=round((time.monotonic()-t)*1000))
        results.append(row)
        print(row["source"],row["correct"],row["elapsed_ms"],prompt,flush=True)
        report={"scope":"short exact-answer tasks only","rows":results,"n":len(results),"correct":sum(r["correct"] for r in results)}
        pathlib.Path(a.report).write_text(json.dumps(report,ensure_ascii=False,indent=2)+"\n")
    for source in ("PAL Rust","Qwen real"):
        rows=[r for r in results if r["source"]==source];times=sorted(r["elapsed_ms"] for r in rows)
        report[source]={"n":len(rows),"correct":sum(r["correct"] for r in rows),"p50_ms":statistics.median(times) if rows else None,
                        "p95_ms":times[math.ceil(.95*len(times))-1] if rows else None}
    pathlib.Path(a.report).write_text(json.dumps(report,ensure_ascii=False,indent=2)+"\n")
if __name__=="__main__":main()
