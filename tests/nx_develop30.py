"""Offline training and split for the Spanish comparator. Only 2014 labels are used for fitting."""
import json,os,sys,subprocess,hashlib
from pathlib import Path
from nx_bench29 import PIN,GROUPS,norm,pairs,digest
from nx_shadow29 import PLAN,source14
from nx_studio21 import sha
HOLD=PIN.with_name('nx_selection30.json')
def training(root):
    assert sha(PLAN)=='d4a1697be7892f4c704fb339d97ef834c63f0019c9206492aac59159ec9ad2de'
    raw={(g,i):(a,b,y) for g,i,a,b,y in source14(root)}
    for g,i,h in json.loads(PLAN.read_text())['train']:
        a,b,y=raw[g,i]
        assert digest(a,b)==h
        yield g,i,a,b,int(y>=3)

def freeze(root):
    used=set()
    plan=json.loads(PLAN.read_text())
    assert sha(PIN)==plan['prior']
    spec=json.loads(PIN.read_text())
    for name,h in spec['prior_sources'].items():
        assert sha(root/name)==h
        for a,b in pairs(root,Path(name).stem):
            used.update((norm(a),norm(b)))
    for g,_,a,b,_ in source14(root):
        used.update((norm(a),norm(b)))
    for g in GROUPS:
        rows=pairs(root,g)
        for i,h in spec['groups'][g]['selected']+[[i,h] for s,i,h in plan['test'] if s==g]:
            a,b=rows[i];assert digest(a,b)==h
            used.update((norm(a),norm(b)))
    test=[]
    for g in GROUPS:
        for i,(a,b) in enumerate(pairs(root,g)):
            x,y=norm(a),norm(b)
            if not x or not y or x==y or "||" in a+b or {x,y}&used:continue
            used.update((x,y))
            test.append([g,i,digest(a,b)])
    obj=dict(source=spec['source'],archive=spec['sha256'],prior=sha(PLAN),test=test,threshold=3,
             protocol='All remaining disjoint normalized 2015 pairs in source order after excluding 2014 and all prior sets. Both sentences unique. Review/errors count against accuracy. Compare to V29, always-negative and balanced accuracy. No training on the new group.')
    if HOLD.exists():assert json.loads(HOLD.read_text())==obj
    else:HOLD.write_text(json.dumps(obj,indent=1)+'\n')
    print(sha(HOLD),{g:sum(1 for x in test if x[0]==g) for g in GROUPS})

def extract(root,assets,key):
    import numpy as np,onnxruntime as ort,tokenizers
    ort.disable_telemetry_events()
    opt=ort.SessionOptions()
    opt.intra_op_num_threads=opt.inter_op_num_threads=1
    opt.enable_cpu_mem_arena=False
    name,tok={'beto':('beto-v22-int8','beto-v22-tokenizer'),'multi':('pair-int8','tokenizer'),'albert':('albert-v22-int8','albert-v22-tokenizer'),'e5':('e5-model_quantized','e5-tokenizer')}[key]
    pinned=json.loads((PIN.parents[1]/'tools/nx-native/src/bilingual.json').read_text())
    for f in [name+'.onnx',tok+'.json']:assert sha(assets/f)==pinned[f]
    net=ort.InferenceSession(str(assets/(name+'.onnx')),opt,providers=['CPUExecutionProvider'])
    tokenizer=tokenizers.Tokenizer.from_file(str(assets/(tok+'.json')))
    def score(a,b):
        e=tokenizer.encode(a,b)
        v=net.run(None,dict(ids=np.array([e.ids],np.int64),types=np.array([e.type_ids],np.int64)))[0][0]
        return float(v[1]-v[0])
    def vec(a):
        x=np.array([tokenizer.encode('query: '+a).ids],np.int64)
        if x.shape[1]>128:return None
        z=net.run(None,dict(input_ids=x,attention_mask=np.ones_like(x),token_type_ids=np.zeros_like(x)))[0][0].astype(np.float64).mean(axis=0)
        return (z/np.linalg.norm(z)).astype(np.float32)
    for g,i,a,b,y in training(root):
        if key=='e5':
            u,v=vec(a),vec(b)
            values=None if u is None or v is None else [float(u@v)]
        else:values=[score(a,b),score(b,a)]
        print(json.dumps([g,i,y,values],allow_nan=False),flush=True)

if __name__=='__main__':
    if not __debug__:raise RuntimeError('Assertions required')
    if sys.argv[1]=='freeze':freeze(Path(sys.argv[2]))
    elif sys.argv[1]=='extract':extract(Path(sys.argv[2]),Path(sys.argv[3]),sys.argv[4])
