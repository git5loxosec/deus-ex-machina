"""Offline, repeatable fit of the symmetric comparison route. No held-out labels.
Run from the lab root. Record every training logit and original split id. Uses only training
and local development. The external test labels are loaded by an independent scorer.
"""
from pathlib import Path
import sys,hashlib,json,subprocess
import numpy as np
import sklearn
from sklearn.ensemble import GradientBoostingClassifier
from nx_features28 import data,digest
def get(n):
    p=Path('v28/'+n+'.f');values=list(map(json.loads,p.read_text().splitlines()))
    assert len(values)==4780 and Path('v28/'+n+'.done').is_file()
    return values
def score(y,p):
    return dict(n=len(p),correct=int((y==p).sum()),fn=int(((y==1)&(p==0)).sum()),fp=int(((y==0)&(p==1)).sum()),positive=int(y.sum()))
def export(m,z):
    init=float(m._raw_predict_init(z[:1])[0][0]); trees=[]
    for estimator in m.estimators_[:,0]:
        t=estimator.tree_
        trees.append([[int(t.feature[j]),float(t.threshold[j]),int(t.children_left[j]),int(t.children_right[j]),float(t.value[j][0][0]*m.learning_rate)] for j in range(t.node_count)])
    return [init,trees]
def predict(model,row):
    val=model[0]
    for t in model[1]:
        i=0
        while t[i][0]>=0:
            f,b,l,r,_=t[i];i=l if float(row[f])<=b else r
        val+=t[i][4]
    return val
def train(mode):
    assert mode in ('fast','full')
    base=mode=='fast'
    def ks():return ['e5','beto'] if base else ['e5','beto','multi','albert']
    records=[get(k) for k in ks()]; names=[];tx=[];groups=[]; labels=[];tags=[]
    for r,*other in zip(data(),*records,strict=True):
        s,i,a,b,y,_=r;assert all(q[:3]==[s,i,y] for q in other)
        vals=sum([v[3] for v in other],[])
        if base:vals+=[0]*4
        assert len(vals)==7 and all(not any(c in t for c in '\t\n\r') for t in (a,b))
        tx.append('\t'.join(map(str,[*vals,a,b])))
        key=hashlib.sha256('\n'.join(sorted([a.strip().lower(),b.strip().lower()])).encode()).hexdigest()
        groups.append(int(key[:10],16)%5); labels.append(y);tags.append(s);names.append([s,i,y,key])
    mat=subprocess.run(['v28/row'],input='\n'.join(tx)+'\n',text=True,capture_output=True,check=True)
    X=np.asarray([json.loads(t) for t in mat.stdout.splitlines()],np.float32)[:,:20 if base else 24]
    assert X.shape[0]==4780 and np.isfinite(X).all()
    tags=np.asarray(tags);y=np.asarray(labels);g=np.asarray(groups)
    w=np.where(tags=='p',3.5,1.0)
    def fit(mask):
        return GradientBoostingClassifier(n_estimators=112,learning_rate=0.072,max_depth=3,min_samples_leaf=15,random_state=28,subsample=0.90).fit(X[mask],y[mask],sample_weight=w[mask])
    oof=np.zeros(len(y))
    # The 420 dev rows are evaluated out of training every time.
    for k in range(5):
        pick=(g==k)&(tags!='t');m=fit((g!=k)&(tags!='t'))
        oof[pick]=m.decision_function(X[pick])
    m=fit(tags!='t');oof[tags=='t']=m.decision_function(X[tags=='t'])
    # Choose recall-aware operating point only from out-of-fold development.
    grid=[]
    for cutoff in np.arange(-0.80,0.101,0.05).round(2):
        pred=oof>=cutoff
        cost=np.sum(w*(tags!='t')*(y!=pred)*np.where(y==1,1.50,1.0))
        grid.append([float(cost),float(cutoff)])
    thresh=min(grid)[1]
    perf={k:{s:score(y[tags==s],oof[tags==s]>=z) for s in ('p','s','t')} for k,z in [('zero',0.),('selected',thresh)]}
    model=export(m,X)
    ref=m.decision_function(X);calc=np.asarray([predict(model,v) for v in X])
    assert np.allclose(calc,ref,rtol=1e-6,atol=1e-6)
    path=Path('dem28/tools/nx-native/src/pair28_'+mode+'.json')
    path.write_text(json.dumps([thresh,*model],separators=(',',':'),allow_nan=False)+'\n')
    report=dict(mode=mode,sklearn=sklearn.__version__,inputs={k:digest('v28/'+k+'.f') for k in ks()},training_count=int((tags!='t').sum()),threshold=thresh,grid=grid,metrics=perf,max_abs=float(abs(calc-ref).max()),sha=digest(path),bytes=path.stat().st_size)
    print(json.dumps(report,ensure_ascii=False),flush=True)
    report.update(rows=[[*n,int(g[i]),float(oof[i]),float(calc[i])] for i,n in enumerate(names)])
    if not base:report['feature_rows']=X.tolist()
    Path('v28/fit-'+mode+'.json').write_text(json.dumps(report,ensure_ascii=False,separators=(',',':')))
    # Non-text regression fixture checks production traversal against trained estimates.
    fixtures=[[X[i].tolist(),float(calc[i]-thresh)] for i in (0,178,742,1164,1975,2406,3272,4755)]
    Path('dem28/tools/nx-native/src/fixtures28_'+mode+'.json').write_text(json.dumps(fixtures,separators=(',',':'))+'\n')
if __name__=='__main__':train(sys.argv[1])
