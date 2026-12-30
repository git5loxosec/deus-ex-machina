"""Recalcula características bidireccionales únicamente en desarrollo."""
import os,json,sys,hashlib,random,unicodedata,re
from pathlib import Path
import numpy as np,onnxruntime as ort,pyarrow.parquet as pq
from tokenizers import Tokenizer
ort.disable_telemetry_events()
def digest(f):return hashlib.sha256(Path(f).read_bytes()).hexdigest()
def data():
 plan=json.load(open('dem28/tests/nx_selection28.json'))
 old=json.load(open('inputs/DEM-HCE-NX-Evidencia-V26.json'))['training']['feature_values']
 lookup={(s,i):v for s,i,y,v,*_ in old if s in 'pst'}
 dev=[i for s,i in lookup if s=='p'];assert len(dev)==960 and set(dev)==set(json.load(open('dem27/tests/nx_selection27.json'))['exclusion'])
 assert not set(dev)&set(plan['sets']['paws']['ids'])
 raw=pq.ParquetFile('v22/validation.parquet')
 texts=raw.read(columns=['sentence1','sentence2']).to_pylist()
 gold={i:y for s,i,y,v,*_ in old if s=='p'}
 for i in dev:
  r=texts[i];yield 'p',i,r['sentence1'],r['sentence2'],gold[i],lookup['p',i]
 for s,f,n in [('s','v24/ststrain.parquet',3400),('t','v25/stsbdev.parquet',420)]:
  rows=pq.read_table(f).to_pylist()
  ids=[i for k,i in lookup if k==s];other=list(set(range(len(rows)))-set(ids))
  ids+=random.Random(2801).sample(sorted(other),n-len(ids))
  for i in ids:
   r=rows[i];yield s,i,r['sentence1'],r['sentence2'],int(r['similarity_score']>=4),lookup.get((s,i))
def calc(k):
 stem={'beto':('beto-v22-int8','beto-v22-tokenizer'),'albert':('albert-v22-int8','albert-v22-tokenizer'),'multi':('pair-int8','tokenizer'),'e5':('e5-model_quantized','e5-tokenizer')}[k]
 tok=Tokenizer.from_file('v24/models/'+stem[1]+'.json')
 assert not tok.padding
 opt=ort.SessionOptions();opt.intra_op_num_threads=1;opt.inter_op_num_threads=1;opt.enable_cpu_mem_arena=False
 net=ort.InferenceSession('v24/models/'+stem[0]+'.onnx',opt,providers=['CPUExecutionProvider'])
 def pair(a,b):
  e=tok.encode(a,b)
  z=net.run(None,dict(ids=np.asarray([e.ids],np.int64),types=np.asarray([e.type_ids],np.int64)))[0][0]
  return float(z[1]-z[0])
 def emb(a):
  x=np.asarray([tok.encode('query: '+a).ids],np.int64);assert x.shape[1]<=128
  v=net.run(None,dict(input_ids=x,attention_mask=np.ones_like(x),token_type_ids=np.zeros_like(x)))[0][0].astype(np.float64).mean(axis=0)
  return (v/np.linalg.norm(v)).astype(np.float32)
 for s,i,a,b,y,old in data():
  if k=='e5':values=[old[0] if old else float(emb(a)@emb(b))]
  else:values=[old[1] if old and k=='beto' else pair(a,b),pair(b,a)]
  print(json.dumps([s,i,y,values]),flush=True)
if __name__=='__main__':calc(sys.argv[1])
