"""Spanish first. Translate only when abs(logit difference) < 2.5."""
import sys,time,json,hashlib,concurrent.futures as cf
from pathlib import Path
import pyarrow.parquet as pq
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
from nx_bilingual import Bilingual
root=Path(sys.argv[1])
sel=Path(__file__).with_name('nx_selection20.json')
assert hashlib.sha256(sel.read_bytes()).hexdigest()=='6580d7ccfa8457d7dfcbe76a1bfca189db7df96e593c0ebb0a94f9020a4debfd'
fixed=json.loads(sel.read_text())
for f,h in fixed['sha'].items():assert hashlib.sha256((root/f).read_bytes()).hexdigest()==h
ids=fixed['ids']
assert len(set(ids))==300
rows=pq.read_table(root/'es.parquet').to_pylist()
dev=pq.read_table(root/'dev.parquet').to_pylist()
def key(r):return '\n'.join(sorted(r[n].strip().casefold() for n in ('sentence1','sentence2')))
prev=json.loads(Path(__file__).with_name("nx_selection19.json").read_text())
avoid={key(dev[i]) for i in fixed['dev']}|{key(rows[i]) for i in prev['excluded']+prev['ids']}
assert not avoid&{key(rows[i]) for i in ids}
cfg=json.loads((Path(__file__).resolve().parents[1]/'scripts/nx_bilingual.json').read_text())
start=time.perf_counter()
engine=Bilingual(root,cfg,'selective')
print(json.dumps(dict(init_s=time.perf_counter()-start,config=cfg)),flush=True)
engine.compare('Mi casa es azul.','La casa es azul.','es')
def one(item):
    n,i,a,b=item
    try:res=engine.compare(a,b,'es')
    except Exception as e:res={'error':type(e).__name__}
    return dict(i=i,sha=hashlib.sha256((a+'\n'+b).encode()).hexdigest(),**res)
# No model sees a reference label. The result collector attaches it afterwards.
with cf.ThreadPoolExecutor(3) as pool:
    for r in pool.map(one,[(n,i,rows[i]['sentence1'],rows[i]['sentence2']) for n,i in enumerate(ids)]):
        r['gold']=rows[r['i']]['label']
        print(json.dumps(r,ensure_ascii=False),flush=True)
