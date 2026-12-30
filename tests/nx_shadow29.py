"""Offline long-form similarity experiment. Isolated scorer, cannot call tools or affect DEM.
Split and train before opening the second Spanish test key. The CLI uses only local inputs.
"""
import collections, gzip, hashlib, json, os, random, re, sys, tarfile, tempfile, zipfile
from pathlib import Path
from nx_bench29 import PIN, GROUPS, Client, pairs, digest, norm
from nx_studio21 import sha, start, stop
PLAN=PIN.with_name("nx_shadow29.json")
H14="0577ab8dadba522ff64c3036a696ad2498b3e3b7d13e0c9bb5b9c3f5adbe481a"
K14="dcb180c559684fd906be28c984097c180d71533ae0b584c590dcbc0d6dbba0c2"

def source14(root):
    assert sha(root/"es14.tar.gz")==H14 and sha(root/"es14.zip")==K14
    with tarfile.open(root/"es14.tar.gz") as t,zipfile.ZipFile(root/"es14.zip") as z:
        for group in ("news","wikipedia"):
            xs=t.extractfile(f"STS.input.{group}.txt").read().decode("utf-8-sig").splitlines()
            ys=z.read(f"STS.gs.{group}.txt").decode("utf-8-sig").splitlines()
            assert len(xs)==len(ys)
            for i,(row,value) in enumerate(zip(xs,ys)):
                a,b=row.split("\t")
                yield group,i,a,b,float(value)

def split(root):
    spec=json.loads(PIN.read_text())
    used=set()
    for name,h in spec["prior_sources"].items():
        assert sha(root/name)==h
        for pair in pairs(root,Path(name).stem):
            used.update(map(norm,pair))
    assert len(used)==spec["prior_forms"]
    for g in GROUPS:
        data=pairs(root,g)
        for i,h in spec["groups"][g]["selected"]:
            assert digest(*data[i])==h
            used.update(map(norm,data[i]))
    assert len(used)==spec["prior_forms"]+480
    prior=len(used)
    # Sample from the unused 2015 inputs. Training rows with repeated forms are excluded.
    selected=[]
    for g,limit in zip(GROUPS,[80,160]):
        data=pairs(root,g)
        count=0
        for i in random.Random("DEM-es-shadow29-"+g).sample(range(len(data)),len(data)):
            a,b=data[i]
            x,y=map(norm,(a,b))
            if not x or not y or x==y or {x,y}&used or "||" in a+b: continue
            used.update([x,y])
            selected.append([g,i,digest(a,b)])
            count+=1
            if count==limit:break
        print(g,count)
    train=[]
    for g,i,a,b,score in source14(root):
        x,y=map(norm,(a,b))
        if not x or not y or x==y or {x,y}&used:continue
        train.append([g,i,digest(a,b)])
        used.update([x,y])
    print("train",len(train))
    assert len(used)-prior==2*(len(train)+len(selected))
    plan=dict(version=29,prior=sha(PIN),prior_forms=prior,archive14=H14,key14=K14,train=train,test=selected,
              protocol="No test fitting. Score >=3 on 0-4. Threshold from five out-of-fold partitions on deduplicated Spanish STS 2014. Highest recall at <=7.5% false positive rate, then highest specificity. Report both binary systems separately. No automatic promotion.")
    if PLAN.exists(): assert json.loads(PLAN.read_text())==plan
    else:PLAN.write_text(json.dumps(plan,separators=(",",":"))+"\n")
    print(sha(PLAN))

def testset(root):
    plan=json.loads(PLAN.read_text())
    rows={k:pairs(root,k) for k in GROUPS}
    for g,i,h in plan["test"]:
        a,b=rows[g][i]
        assert digest(a,b)==h
        yield g,i,a,b

def reference(root,exe,models):
    with tempfile.TemporaryDirectory() as tmp:
        p,base,key=start(exe,models,tmp)
        try:
            client=Client(base,key)
            print(json.dumps(dict(exe=sha(exe),selection=sha(PLAN))),flush=True)
            for g,i,a,b in testset(root):
                print(json.dumps(dict(set=g,i=i,**client.answer(a,b)),ensure_ascii=False),flush=True)
        finally:stop(p)

def featurizer(assets):
    import numpy as np, onnxruntime as ort, tokenizers
    resources=json.loads((PIN.parents[1]/"tools/nx-native/src/bilingual.json").read_text())
    for name in ["e5-tokenizer.json","e5-model_quantized.onnx"]:
        assert sha(assets/name)==resources[name]
    ort.disable_telemetry_events()
    opts=ort.SessionOptions()
    opts.intra_op_num_threads=opts.inter_op_num_threads=1
    opts.enable_cpu_mem_arena=False
    session=ort.InferenceSession(str(assets/"e5-model_quantized.onnx"),opts,providers=["CPUExecutionProvider"])
    tok=tokenizers.Tokenizer.from_file(str(assets/"e5-tokenizer.json"))
    tok.enable_truncation(max_length=128)
    prefix=len(tok.encode("query:",add_special_tokens=False).ids)
    def represent(s):
        ids=np.array([tok.encode("query: "+s).ids],dtype=np.int64)
        z=session.run(None,dict(input_ids=ids,attention_mask=np.ones_like(ids),token_type_ids=np.zeros_like(ids)))[0][0]
        v=z.mean(axis=0)
        t=z[1+prefix:-1]
        if not len(t):t=z[1:-1]
        return v/max(np.linalg.norm(v),1e-12),t/np.maximum(np.linalg.norm(t,axis=1,keepdims=True),1e-12)
    def dice(a,b):
        return 2*len(a&b)/max(1,len(a)+len(b)) if a or b else 1.
    def feat(a,b):
        va,ta=represent(a)
        vb,tb=represent(b)
        sim=ta@tb.T
        ab,ba=sim.max(axis=1),sim.max(axis=0)
        left,right=[re.findall(r"\w+",s) for s in (a,b)]
        x,y=[set(map(norm,w)) for w in (left,right)]
        c,d=[{s for s in w if len(s)>3} for w in (x,y)]
        q,r=[{s[k:k+3] for k in range(len(s)-2)} for s in map(norm,(a,b))]
        numbers=[set(re.findall(r"\d+(?:[,.]\d+)?",s)) for s in (a,b)]
        names=[{norm(w) for w in ws[1:] if w[0].isupper()} for ws in (left,right)]
        neg={"no","ningun","ninguna","nunca","jamas","tampoco","sin","ni"}
        return [float(va@vb),float((ab.mean()+ba.mean())/2),float(min(ab.mean(),ba.mean())),
                float(min(ab.min(),ba.min())),dice(x,y),dice(c,d),dice(q,r),dice(*numbers),
                float(numbers[0]!=numbers[1]),dice(*names),float(bool(x&neg)!=bool(y&neg)),
                min(len(x),len(y))/max(len(x),len(y),1),np.log1p(len(x)+len(y))]
    return feat

def fit(root,assets):
    import numpy as np, onnxruntime as ort, sklearn, tokenizers
    from sklearn.linear_model import LogisticRegression
    from sklearn.model_selection import StratifiedKFold
    from sklearn.pipeline import make_pipeline
    from sklearn.preprocessing import StandardScaler
    plan=json.loads(PLAN.read_text())
    assert sha(PLAN)=="d4a1697be7892f4c704fb339d97ef834c63f0019c9206492aac59159ec9ad2de"
    assert sha(PIN)==plan["prior"]
    feat=featurizer(assets)
    names="e5 alignment worst_mean worst_token words content trigrams numbers number_gap names polarity length_ratio log_size".split()
    raw={(g,i):(a,b,score) for g,i,a,b,score in source14(root)}
    rows=[]
    for g,i,h in plan["train"]:
        a,b,score=raw[g,i]
        assert digest(a,b)==h
        rows.append(dict(set=g,i=i,sha=h,gold=int(score>=3),x=feat(a,b)))
    X=np.array([r["x"] for r in rows])
    y=np.array([r["gold"] for r in rows])
    clf=make_pipeline(StandardScaler(),LogisticRegression(C=.5,class_weight="balanced",max_iter=2000,solver="lbfgs"))
    folds=StratifiedKFold(n_splits=5,shuffle=True,random_state=2901)
    oof=np.zeros(len(X))
    for f,(train,valid) in enumerate(folds.split(X,y)):
        oof[valid]=clf.fit(X[train],y[train]).predict_proba(X[valid])[:,1]
        for k in valid:
            rows[k].update(fold=f,p=float(oof[k]))
    cut=max((int((oof[y==1]>=t).sum()),-int((oof[y==0]>=t).sum()),float(t))
            for t in np.r_[oof,1.] if (oof[y==0]>=t).mean()<=.075)[2]
    scale,model=clf.fit(X,y).steps
    params=dict(cut=cut,names=names,mean=scale[1].mean_.tolist(),scale=scale[1].scale_.tolist(),
                weights=model[1].coef_[0].tolist(),bias=float(model[1].intercept_[0]))
    print(json.dumps(dict(plan=sha(PLAN),parameters=params,training=rows,
             packages=dict(ort=ort.__version__,sklearn=sklearn.__version__,numpy=np.__version__,tokenizers=tokenizers.__version__))),flush=True)
    for g,i,a,b in testset(root):
        x=feat(a,b)
        p=float(clf.predict_proba([x])[0,1])
        print(json.dumps(dict(set=g,i=i,sha=digest(a,b),x=x,p=p,verdict=int(p>=cut))),flush=True)

def audit(root,assets,log):
    """Reuse the fitted model unchanged on challenging contrasts and historical inputs."""
    import math
    from nx_relations29 import CASES
    with log.open() as f:
        stored=json.loads(f.readline())
    assert stored["plan"]==sha(PLAN)
    params=stored["parameters"]
    feat=featurizer(assets)
    def score(g,i,a,b):
        x=feat(a,b)
        z=params["bias"]+sum((t-m)/s*w for t,m,s,w in zip(x,params["mean"],params["scale"],params["weights"],strict=True))
        p=1/(1+math.exp(-z))
        print(json.dumps(dict(set=g,i=i,sha=digest(a,b),x=x,p=p,verdict=int(p>=params["cut"]))),flush=True)
    print(json.dumps(dict(predictions=sha(log),plan=sha(PLAN))))
    for i,(_,a,b,_) in enumerate(CASES):
        score("diagnostic",i,a,b)
    spec=json.loads(PIN.with_name("nx_selection28.json").read_text())
    for k,name in [("paws","paws-validation"),("stsb","sts-test")]:
        assert sha(root/(name+".parquet"))==json.loads(PIN.read_text())["prior_sources"][name+".parquet"]
        data=pairs(root,name)
        for i in spec["sets"][k]["ids"]:
            score(k,i,*data[i])

if __name__=="__main__":
    if not __debug__:raise RuntimeError("Assertions required")
    mode,*args=sys.argv[1:]
    {"split":split,"fit":fit,"reference":reference,"audit":audit}[mode](*(Path(s).resolve() for s in args))
