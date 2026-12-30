"""Fit on existing development partitions plus Spanish 2014. Never open the 2015 scoring key."""
from pathlib import Path
import hashlib,json,sys,subprocess
import numpy as np
from sklearn.ensemble import GradientBoostingClassifier
from nx_develop30 import training,sha,digest

def matrix(root,inputs,log28,row):
    assert sha(log28)=='af83cbf0d220c76d2f61fadcf5523d2bcf53d2f5f4d9f4d29ab9b2a3c8c3a309'
    old=json.loads(log28.read_text())['training']['data']['full']
    tags=[]; groups=[]; labels=[]; features=[]
    for rec,x in zip(old['rows'],old['feature_rows'],strict=True):
        s,i,y,h,g,*_=rec
        if s=='t':continue # preserve dev
        tags.append(s);groups.append(g);labels.append(y);features.append(x)
    assert len(tags)==4360
    records=[list(map(json.loads,(inputs/f'{m}.f').read_text().splitlines())) for m in ('e5','beto')]
    # The shared V28 extractor expects 24 features. Only the first 20 are
    # used here. The last four logits can be zero without running two more models.
    tx=[]
    for (g,i,a,b,y),*parts in zip(training(root),*records,strict=True):
        assert all(f[:3]==[g,i,y] for f in parts)
        if not parts[0][3]:continue
        assert not any(c in a+b for c in '\t\r\n')
        tags.append('n'); labels.append(y)
        groups.append(int(digest(*sorted((a,b)))[:10],16)%5)
        tx.append('\t'.join(map(str,[*sum([f[3] for f in parts],[]),0.,0.,0.,0.,a,b])))
    mat=subprocess.run([str(row.resolve())],input='\n'.join(tx)+'\n',text=True,capture_output=True,check=True)
    features.extend(json.loads(x) for x in mat.stdout.splitlines())
    x=np.array(features,np.float32)
    assert np.isfinite(x).all() and x.shape==(len(tags),24)
    return x,np.array(tags),np.array(groups),np.array(labels)

def fit(root,inputs,log28,row):
    x,s,g,y=matrix(root,inputs,log28,row)
    # Symmetric features already available in the fast branch. No sentence, corpus ID,
    # label, or test index is available to the deployed function.
    x=x[:,:20]
    w=np.where(s=='n',6.,np.where(s=='p',3.5,1.))
    def learn(t):
        return GradientBoostingClassifier(n_estimators=112,max_depth=3,learning_rate=.075,
            min_samples_leaf=12,subsample=.90,random_state=30).fit(x[t],y[t],sample_weight=w[t])
    oof=np.zeros(len(y))
    for i in range(5):
        test=g==i
        oof[test]=learn(~test).decision_function(x[test])
    fitset=s=='n'
    # Select on 2014 only, leaving 2015 labels untouched. Prefer fewer false
    # positives at equal cost and bound false positives on the development set.
    choices=[]
    for t in np.arange(-1.5,1.6,.05).round(2):
        pred=oof>=t
        fp=int(((pred==1)&(y==0)&fitset).sum())
        fn=int(((pred==0)&(y==1)&fitset).sum())
        if fp<=.085*((y==0)&fitset).sum():choices.append((fp+1.75*fn,fp,float(t)))
    cut=min(choices)[2]
    model=learn(np.ones(len(y),bool))
    base=float(model._raw_predict_init(x[:1])[0,0])
    trees=[]
    for est in model.estimators_[:,0]:
        t=est.tree_
        trees.append([[int(t.feature[j]),float(t.threshold[j]),int(t.children_left[j]),int(t.children_right[j]),float(t.value[j,0,0]*model.learning_rate)] for j in range(t.node_count)])
    data=json.dumps([cut,base,trees],separators=(',',':'),allow_nan=False)+'\n'
    p=Path(__file__).resolve().parents[1]/'tools/nx-native/src/narrative30.json'
    if p.exists():assert data==p.read_text()
    else:p.write_text(data)
    def decode(xs):
        v=base
        for t in trees:
            j=0
            while t[j][0]>=0:
                k,u,l,r,_=t[j];j=l if float(xs[k])<=u else r
            v+=t[j][4]
        return v
    diff=float(np.max(np.abs([decode(z) for z in x]-model.decision_function(x))))
    assert diff<1e-6
    stats={}
    for tag in ('n','s','p'):
        take=s==tag
        stats[tag]=dict(count=int(take.sum()),positive=int(y[take].sum()),fp=int((take&(y==0)&(oof>=cut)).sum()),fn=int((take&(y==1)&(oof<cut)).sum()))
    print(json.dumps(dict(model=sha(p),cut=cut,difference=diff,development_only=stats,
        scores=[sha(inputs/(m+'.f')) for m in ['e5','beto']])))
if __name__=='__main__':
    if not __debug__:raise RuntimeError('Assertions required')
    fit(*map(Path,sys.argv[1:]))
