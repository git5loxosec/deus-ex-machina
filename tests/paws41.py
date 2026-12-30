"""V41 precommitted external comparison. No test text is sent out or packaged.
Usage: python paws41.py select|infer|score test.parquet OUT [parity35 MODELS]
"""
import json,sys,hashlib
from pathlib import Path
import pyarrow.parquet as pq
from nx_parity41 import probe
def sha(b):return hashlib.sha256(b).hexdigest()
op,source,dest=sys.argv[1:4]
assert sha(Path(source).read_bytes())=='5ba872e113a79c783616e59d3d28ec0e922b6db745d797e5eb95010a32928bee'
data=pq.ParquetFile(source)
texts=data.read(columns=['sentence1','sentence2']).to_pylist()
ids={}
for i,x in enumerate(texts):
 a,b=x['sentence1'],x['sentence2']
 h=sha(('\n'.join(sorted([a.strip().lower(),b.strip().lower()]))).encode())
 ids.setdefault(h,i)
order=sorted(ids,key=lambda h:sha(('DEM.V41.es.test.'+h).encode()))[:160]
fingerprint=sha(''.join(order).encode())
if op=='select':
 print(len(texts),len(ids),fingerprint)
elif op=='infer':
 inputs=[dict(a=texts[ids[h]]['sentence1'],b=texts[ids[h]]['sentence2'],language="es",mode="selective",review_facts=True) for h in order]
 rows,counters=probe(*sys.argv[4:6],inputs)
 answers=[{'Sí':1,'No':0}.get(r.get('answer')) if not r.get('requires_review') else None for r in rows]
 Path(dest).write_text(json.dumps(dict(selection=fingerprint,answers=answers,router=counters.get('router41'))))
else:
 assert op=='score'
 pairs=[json.loads(Path(n).read_text()) for n in sys.argv[4:6]]
 assert all(x['selection']==fingerprint and len(x['answers'])==160 for x in pairs)
 labels=data.read(columns=['label']).column(0).to_pylist()
 y=[int(labels[ids[h]]) for h in order]
 assert set(y)=={0,1}
 def result(p):
  correct=sum(a==b for a,b in zip(p,y))
  tp=sum(a==b==1 for a,b in zip(p,y))
  tn=sum(a==b==0 for a,b in zip(p,y))
  return dict(n=len(y),correct=correct,accuracy_pct=round(100*correct/len(y),2),abstentions=p.count(None),false_positive=sum(a==1 and b==0 for a,b in zip(p,y)),false_negative=sum(a==0 and b==1 for a,b in zip(p,y)),positives=sum(y),tp=tp,tn=tn,balanced_pct=round(50*(tp/sum(y)+tn/(len(y)-sum(y))),2))
 a,b=[x['answers'] for x in pairs]
 report=dict(selection=fingerprint,V40=result(a),V41=result(b),router=pairs[1]['router'],changes=sum(i!=j for i,j in zip(a,b)),gains=sum(i!=k==j for i,j,k in zip(a,b,y)),losses=sum(i==k!=j for i,j,k in zip(a,b,y)))
 Path(dest).write_text(json.dumps(report));print(report)
