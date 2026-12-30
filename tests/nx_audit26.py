"""Check both studies, the V26 diagnostic replay and the eight original lost cases."""
from pathlib import Path
import json,sys,hashlib
from nx_score25 import paired
from nx_score26 import check

def replay(first,new):
    result={}
    older=[]
    fresh=[]
    for k in ('paws','s17','stsb'):
        a=first['rows']['independent'][k]['V25']
        b=new[k]
        q=paired(a,b)
        q['V26']=q.pop('V25')
        q['V25']=q.pop('V24')
        result[k]=q
        older+=a
        fresh+=b
    q=paired(older,fresh)
    q['V26']=q.pop('V25')
    q['V25']=q.pop('V24')
    result['pooled']=q
    return result

def verify(d):
    check(d)
    assert replay(d['first'],d['replay']['rows'])==d['replay']['summary']
    original=d['history_predictions_v23']
    reg=d['rows']['regression']['paws']
    losses=[dict(i=a['i'],recovered=a['gold']==b['verdict']) for a,b in zip(reg['V24'],reg['V26'])
            if original[str(a['i'])]==a['gold'] and a['verdict']!=a['gold']]
    assert len(original)==250 and len(losses)==8 and losses==d['v23_lost_on_v24_paws']
    assert sum(original[str(a['i'])]==a['gold'] for a in reg['V24'])==214
    assert len(d['replay']['rows'])==3
    return {'first':d['first']['summary']['independent'],'regression':d['summary']['regression'],
            'replay':d['replay']['summary'],'confirmation':d['summary']['confirm'],'previous_losses':losses}
if __name__=='__main__':
    if not __debug__:raise SystemExit('Run without optimization')
    print(json.dumps(verify(json.load(open(sys.argv[1]))),ensure_ascii=False,indent=2))
