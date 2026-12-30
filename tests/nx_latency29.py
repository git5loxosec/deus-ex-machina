"""Paired comparison on the same 48 unscored development pairs used by V28."""
import hashlib, json, sys, tempfile
from contextlib import ExitStack
from pathlib import Path
from nx_bench29 import Client, pairs
from nx_studio21 import sha, start, stop

def compare(log, root, models, old, new, reverse=False):
    assert sha(log) == "af83cbf0d220c76d2f61fadcf5523d2bcf53d2f5f4d9f4d29ab9b2a3c8c3a309"
    source=json.loads(log.read_text())
    assert sha(root/"paws-validation.parquet")==source["inputs"]["local_sha256"]["v22/validation.parquet"]
    data=pairs(root,"paws-validation")
    cases=source["timing"]["cases"]
    ids={r["i"] for r in cases}
    assert len(ids)==len(cases)==48 and ids<=set(json.loads(Path(__file__).with_name("nx_selection27.json").read_text())["exclusion"])
    with ExitStack() as stack:
        servers={}
        for label,path in [("v28",old),("v29",new)][::-1 if reverse else 1]:
            tmp=stack.enter_context(tempfile.TemporaryDirectory())
            p,base,key=start(path,models,tmp)
            stack.callback(stop,p)
            servers[label]=Client(base,key)
        warm=[]
        for a,b in [("El niño duerme.","El niño descansa."),
                    ("Los científicos presentaron un informe sobre las corrientes marinas.","Mi hermana compró frutas en el mercado local.")]:
            warm.append({k:v.answer(a,b) for k,v in servers.items()})
        print(json.dumps(dict(warm=warm,v28=sha(old),v29=sha(new)),ensure_ascii=False),flush=True)
        for j,item in enumerate(cases):
            i=item["i"]
            a,b=data[i]
            assert hashlib.sha256((":comparar "+a+" || "+b).encode()).hexdigest()==item["sha"]
            row=dict(i=i,query_hash=item["sha"])
            for k in list(servers)[::1 if j%2==0 else -1]:
                row[k]=servers[k].answer(a,b)
                assert row[k]["status"]=="done"
            print(json.dumps(row,ensure_ascii=False),flush=True)
if __name__=="__main__":
    if not __debug__:raise RuntimeError("Assertions required")
    files=sys.argv[1:]
    reverse=files[-1]=="--reverse"
    if reverse:files.pop()
    compare(*(Path(x).resolve() for x in files),reverse=reverse)
