"""Run paired DEM V20/V21 processes offline. One call per item, no retries.
CLI differences reflect the automatic route, plus a separate guarded verdict.
Run under nx_offline19.py with V20, V21, assets, test and validation arguments.
"""
import hashlib,json,subprocess,sys,time,contextlib
from pathlib import Path
import pyarrow.parquet as pq
v20,v21,assets,test,dev=sys.argv[1:]
pin=Path(__file__).with_name('nx_selection21.json')
def sha(f):return hashlib.sha256(Path(f).read_bytes()).hexdigest()
assert sha(pin)=='66a4357f8cb80623f6c321a50d92376b3c6c68f99cba210eaee7bb8405045ca0'
fixed=json.loads(pin.read_text())
assert sha(test)==fixed['sha']['es.parquet'] and sha(dev)==fixed['sha']['dev.parquet']
rows=pq.read_table(test).to_pylist()
def pair(r):return r['sentence1'],r['sentence2']
def key(r):return tuple(sorted(s.strip().casefold() for s in pair(r)))
old={key(r) for r in pq.read_table(dev).to_pylist()}|{key(rows[j]) for j in fixed['excluded']}
keys={key(rows[j]) for j in fixed['ids']}
assert len(keys)==len(fixed['ids'])==300 and not old&keys
def call(p,a,b):
    start=time.monotonic()
    p.stdin.write(json.dumps(dict(a=a,b=b,language='es',review_facts=True))+'\n')
    p.stdin.flush()
    result=json.loads(p.stdout.readline())
    result['wall_ms']=1000*(time.monotonic()-start)
    assert result['actions']==[]
    return result
with contextlib.ExitStack() as stack:
    procs={}
    for version,exe in [('v20',v20),('v21',v21)]:
        t=time.monotonic()
        p=stack.enter_context(subprocess.Popen([exe,'--hce-nx-bilingual',assets],
                    stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,encoding='utf8'))
        procs[version]=p
        r=call(p,'La casa es roja.','La casa es roja.')
        assert r['answer']=='Sí' and ('reverse' in r)==(version=='v21'),r
        print(json.dumps(dict(warm=version,seconds=time.monotonic()-t,sha=sha(exe),result=r)),flush=True)
    for n,i in enumerate(fixed['ids']):
        a,b=pair(rows[i])
        order=list(procs) if n%2==0 else list(reversed(procs))
        results={k:call(procs[k],a,b) for k in order}
        print(json.dumps(dict(i=i,sha=hashlib.sha256((a+'\n'+b).encode()).hexdigest(),
                              gold=rows[i]['label'],**results)),flush=True)
    for p in procs.values():
        p.stdin.close()
        assert p.wait(timeout=15)==0
