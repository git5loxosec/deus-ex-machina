"""Studio comparison. Does not read labels. Separate the output from scoring."""
from nx_develop30 import HOLD,PLAN,PIN,GROUPS,digest,pairs
from nx_studio21 import sha,start,stop
from nx_bench29 import Client
from pathlib import Path
import json,sys,tempfile

def select(root,group):
    if group=='new':
        assert sha(HOLD)=='db2cc43d08b040f0e3c2bf14ed51dddf6250914cf250fb453d93c8b1d04976a9'
        items=json.loads(HOLD.read_text())['test']
    elif group=='second':
        items=json.loads(PLAN.read_text())['test']
    elif group=='first':
        items=[(g,i,h) for g in GROUPS for i,h in json.loads(PIN.read_text())['groups'][g]['selected']]
    else:
        kind,v=group.split('-')
        g={'paws':'paws-validation','stsb':'sts-test'}[kind]
        assert sha(root/(g+'.parquet'))==json.loads(PIN.read_text())['prior_sources'][g+'.parquet']
        items=[(g,i,None) for i in json.loads(PIN.with_name('nx_selection'+v+'.json').read_text())['sets'][kind]['ids']]
    data={g:pairs(root,g) for g in set(x[0] for x in items)}
    for g,i,h in items:
        a,b=data[g][i]
        assert h is None or digest(a,b)==h
        yield g,i,a,b

def run(root,exe,models,groups):
    opt=groups[0]=='--experimental'
    if opt:groups=groups[1:]
    with tempfile.TemporaryDirectory() as tmp:
        p,base,key=start(exe,models,tmp,narrative=opt)
        try:
            c=Client(base,key)
            print(json.dumps(dict(exe=sha(exe),experimental=opt,selection=sha(HOLD),groups=groups)),flush=True)
            for ds in groups:
                for g,i,a,b in select(root,ds):
                    v=c.answer(a,b)
                    print(json.dumps(dict(group=ds,set=g,i=i,**v),ensure_ascii=False),flush=True)
        finally:stop(p)

if __name__=='__main__':
    if not __debug__:raise RuntimeError('Assertions required')
    run(*(Path(x).resolve() for x in sys.argv[1:4]),sys.argv[4:])
