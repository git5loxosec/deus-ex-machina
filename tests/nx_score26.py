"""Validate both studies. The second study uses new inputs. Never sum its results with the first."""
from pathlib import Path
import sys,json,hashlib
from nx_score25 import check as check25,paired

def calculate(rows):
    out={}
    prior=set()
    for section,sets in [('confirm',{'paws':200,'s17':50,'stsb':200}),('regression',{'paws':250,'external':546})]:
        parts=rows[section]
        assert set(parts)==set(sets)
        agg={'V24':[],'V26':[]}
        result={}
        def report(a,b):
            p=paired(a,b)
            p['V26']=p.pop('V25')
            return p
        for s,n in sets.items():
            for v in agg:
                z=parts[s][v]
                assert len(z)==n and all(r['set']==s for r in z)
                if section=='confirm' and s!='paws':
                    assert all(0<=r['target_score']<=5 and r['gold']==int(r['target_score']>=4) for r in z)
                agg[v].extend(z)
            result[s]=report(parts[s]['V24'],parts[s]['V26'])
        now={r['sha'] for r in agg['V26']}
        assert not prior&now
        prior |= now
        result['pooled']=report(agg['V24'],agg['V26'])
        if section=='confirm':
            result['equal_source_mean_pct']={v:round(100*sum(result[s][v]['correct']/sets[s] for s in sets)/len(sets),2) for v in agg}
        out[section]=result
    return out

def check(d):
    if not __debug__:raise SystemExit('Python assertions must be enabled.')
    check25(d['first'])
    file=Path(__file__).with_name('nx_selection26.json')
    assert hashlib.sha256(file.read_bytes()).hexdigest()=='2b1483da224d549f879bff789eb87c23b542a15d335e907ea733c7cf413992b9'
    sel=json.loads(file.read_text())
    assert sel==d['selection']
    for name,manifest in sel['sets'].items():
        assert manifest['ids']==[r['i'] for r in d['rows']['confirm'][name]['V26']]
        assert not set(manifest['ids'])&set(d['first']['selection']['sets'][name]['ids'])
    for tag in ('paws','external'):
        assert d['first']['rows']['regression'][tag]['V24']==d['rows']['regression'][tag]['V24']
    one={r['sha'] for z in d['first']['rows']['independent'].values() for r in z['V25']}
    two={r['sha'] for z in d['rows']['confirm'].values() for r in z['V26']}
    assert len(one)==600 and len(two)==450 and not one&two
    assert calculate(d['rows'])==d['summary']
    return d['summary']

if __name__=='__main__':print(json.dumps(check(json.load(open(sys.argv[1]))),ensure_ascii=False,indent=2))
