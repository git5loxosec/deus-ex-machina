"""Offline recomputation. One V27 holdout and one historical regression, never pooled together."""
import json,sys,hashlib,collections
from pathlib import Path
from nx_score25 import paired

def summarize(rows):
    result={}
    for section,ns in [('final',{'paws':300,'stsb':300}),('regression',{'paws':250,'external':546})]:
        data=rows[section];assert set(data)==set(ns)
        def measure(a,b):
            p=paired(a,b);p['V27']=p.pop('V25')
            p['to_false_negative']=dict(collections.Counter(
                ('previously_correct' if x['verdict']==1 else 'previously_review' if x['verdict'] is None else 'already_wrong')
                for x,y in zip(a,b) if y['gold']==1 and y['verdict']==0))
            p['changed_by_stack']=sum('verificación calibrada' in r['evidence'] for r in b)
            return p
        aggregate={'V24':[],'V27':[]}
        out={}
        for ds,n in ns.items():
            for v in aggregate:
                arr=data[ds][v]
                assert len(arr)==n and all(t['set']==ds for t in arr)
                if ds=='stsb':assert all(0<=t['target_score']<=5 and int(t['target_score']>=4.)==t['gold'] for t in arr)
                aggregate[v].extend(arr)
            out[ds]=measure(data[ds]['V24'],data[ds]['V27'])
        out['pooled']=measure(aggregate['V24'],aggregate['V27'])
        result[section]=out
    return result

def verify(d):
    if not __debug__:raise SystemExit('Please run Python without optimization.')
    path=Path(__file__).with_name('nx_selection27.json')
    assert hashlib.sha256(path.read_bytes()).hexdigest()=='36bdccda611917b101a36aceceaa84dba59c44fab3d2b82976c0ba5320ad6bca'
    sel=json.loads(path.read_text());assert sel==d['selection']
    for ds,spec in sel['sets'].items():
        assert spec['ids']==[t['i'] for t in d['rows']['final'][ds]['V27']]
        for version in (25,26):
            prev=json.loads(path.with_name('nx_selection%d.json'%version).read_text())
            assert not set(spec['ids'])&set(prev['sets'][ds]['ids'])
    reg=d['rows']['regression']['paws'];old=d['v23_original']
    lost=[dict(i=a['i'],recovered=a['gold']==b['verdict']) for a,b in zip(reg['V24'],reg['V27'])
          if old[str(a['i'])]==a['gold'] and a['verdict']!=a['gold']]
    assert sum(old[str(x['i'])]==x['gold'] for x in reg['V24'])==214
    assert len(lost)==8 and lost==d['lost_eight']
    assert summarize(d['rows'])==d['summary']
    return d['summary']

if __name__=='__main__':print(json.dumps(verify(json.load(open(sys.argv[1]))),ensure_ascii=False,indent=2))
