"""Deterministic evaluation on external test splits and paired comparison on retained V16 cases.
The caller starts pinned llama.cpp at loopback:8081. No tools, providers or project files.
"""
import json,sys,time,hashlib,pathlib,random,subprocess,statistics,math,importlib.util
from pathlib import Path
root=Path(__file__).resolve().parents[1]
folder=Path(sys.argv[1]).resolve()
binary=root/'target/debug/deus-ex-machina'
sources={'high_school_computer_science':'6e1b210896afc60f2ea3a1b011733b86dedd74690adce6ff0893346089f83252','college_computer_science':'08b79916057e75938a2a0d5ceb10c517cf923580e6058af48b1b7b3f7a52c5b8','es':'5ba872e113a79c783616e59d3d28ec0e922b6db745d797e5eb95010a32928bee','en':'fdb1e43f1068cf0cec955327cfdedc2d3065f15d3cd673c9d0002e6e87cc7915'}
def sha(b):return hashlib.sha256(b).hexdigest()
def load(name):
 import pyarrow.parquet as pq
 p=folder/(name+'.parquet')
 assert sha(p.read_bytes())==sources[name]
 return pq.read_table(p).to_pylist()
def selection():
 return {name:sorted(random.Random('DEM-V17-20261227/'+name).sample(range(len(load(name))),10)) for name in sources}
def quick(prompt,k=None):
 t=time.monotonic()
 try:
  command=[str(binary),'--hce-nx-quick='+prompt]+(['--nx-choices',str(k)] if k else [])
  p=subprocess.run(command,capture_output=True,text=True,timeout=65)
  if p.returncode:raise ValueError(p.stderr[:240])
  result=json.loads(p.stdout)
 except Exception as e:result=dict(error=str(e)[:240])
 result['ms']=round((time.monotonic()-t)*1000)
 return result
def check(result,expected):
 return result.get('actions')==[] and result.get('answer','').strip().casefold()==expected.casefold()
def emit(name,rows):
 p=folder/(name+'.json')
 p.with_suffix('.tmp').write_text(json.dumps(rows,ensure_ascii=False,indent=2))
 p.with_suffix('.tmp').replace(p)
def external():
 ids=selection()
 assert ids==json.loads((folder/'selection.json').read_text())
 rows=[]
 for name in sources:
  data=load(name)
  for i in ids[name]:
   r=data[i]
   if name in ('en','es'):
    desc=('¿Las dos oraciones tienen el mismo significado? A = No, B = Sí.' if name=='es' else 'Do these two sentences mean the same thing? A = No, B = Yes.')
    prompt=desc+'\n1. '+r['sentence1']+'\n2. '+r['sentence2']
    gold='AB'[r['label']];k=2
   else:
    prompt=r['question']+'\n'+'\n'.join(c+'. '+s for c,s in zip('ABCD',r['choices']))
    gold='ABCD'[r['answer']];k=4
   v=quick(prompt,k)
   rows.append(dict(group=name,index=i,question_hash=sha(prompt.encode()),gold=gold,correct=check(v,gold),**v))
   emit('external',rows)
   print(name,len(rows),sum(r['correct'] for r in rows),v['ms'],flush=True)
def paired():
 import hce_nx_qwen_holdout as h
 b=h.b
 rows=[]
 for i,(q,y) in enumerate(h.CASES):
  if i<10:
   v=quick(q)
   rows.append(dict(i=i,arm='pal',gold=y,correct=check(v,y),**v))
  else:
   for arm in (['old','quick'] if i%2==0 else ['quick','old']):
    if arm=='old':
     b.CASES=[(q,y)]
     r=b.benchmark(b.endpoint('http://127.0.0.1:8081/v1'),'qwen3-4b')['cases'][0]
     rows.append(dict(i=i,arm=arm,correct=r['correct'],ms=r['elapsed_ms'],raw=r))
    else:
     v=quick(q)
     rows.append(dict(i=i,arm=arm,gold=y,correct=check(v,y),**v))
    print(i,arm,rows[-1]['correct'],rows[-1]['ms'],flush=True)
  emit('paired',rows)
if sys.argv[2]=='freeze':emit('selection',selection())
elif sys.argv[2]=='run':
 assert len(open('/proc/net/route').read().splitlines())==1
 paired();external()
