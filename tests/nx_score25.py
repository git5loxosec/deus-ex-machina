"""Recompute V25 from paired Studio replies. No weights, model calls, network or third-party Python dependencies."""
from pathlib import Path
import json,sys,math,collections,hashlib
from nx_score24 import score,category

def paired(a,b):
    assert len(a)==len(b) and len(a)>0
    assert all((x['set'],x['i'],x['sha'],x['gold'])==(y['set'],y['i'],y['sha'],y['gold']) for x,y in zip(a,b))
    trans=collections.Counter((category(x),category(y)) for x,y in zip(a,b))
    gain=sum(n for (s,t),n in trans.items() if t=='correct' and s!='correct')
    loss=sum(n for (s,t),n in trans.items() if t!='correct' and s=='correct')
    changed=gain+loss
    prob=min(1.,2*sum(math.comb(changed,j) for j in range(min(gain,loss)+1))/2**changed)
    def err(x):
        return 'FN' if x['gold'] else 'FP'
    fixes={kind:dict(collections.Counter(category(y) for x,y in zip(a,b) if category(x)=='wrong' and err(x)==kind)) for kind in ('FN','FP')}
    return dict(V24=score(a),V25=score(b),transitions={s+' -> '+t:n for (s,t),n in trans.items()},
                old_errors=fixes,wins=gain,losses=loss,delta_pp=round(100*(gain-loss)/len(a),2),mcnemar_descriptive=prob)

def allsets(rows):
    out={}
    previous=set()
    for section,sets in [('independent',{'paws':200,'s17':200,'stsb':200}),('regression',{'paws':250,'external':546})]:
        parts=rows[section]
        assert set(parts)==set(sets)
        agg={'V24':[],'V25':[]}
        result={}
        for s,n in sets.items():
            for v in agg:
                z=parts[s][v]
                assert len(z)==n and all(r['set']==s for r in z)
                if section=='independent' and s!='paws':
                    assert all(0<=r['target_score']<=5 and r['gold']==int(r['target_score']>=4) for r in z)
                agg[v].extend(z)
            result[s]=paired(parts[s]['V24'],parts[s]['V25'])
        now={r['sha'] for r in agg['V25']}
        assert not previous&now
        previous |= now
        result['pooled']=paired(agg['V24'],agg['V25'])
        out[section]=result
    return out

def check(d):
    file=Path(__file__).with_name('nx_selection25.json')
    assert hashlib.sha256(file.read_bytes()).hexdigest()=='978254c8a3bc4669d9e8d1eab917c8a8052bb10edb9b343a5a0d3b0e5920c163'
    sel=json.loads(file.read_text())
    assert d['selection']==sel
    for name,manifest in sel['sets'].items():
        assert manifest['ids']==[r['i'] for r in d['rows']['independent'][name]['V25']]
    assert allsets(d['rows'])==d['summary']
    return d['summary']

if __name__=='__main__':
    if not __debug__:raise SystemExit('Run without Python optimization')
    print(json.dumps(check(json.load(open(sys.argv[1]))),ensure_ascii=False,indent=2))
