"""Offline audit of all scored replies, without inference or third-party packages."""
import json,sys,hashlib,collections,statistics
from pathlib import Path
from nx_score25 import paired
from nx_score24 import category
def js(p):return json.loads(Path(p).read_text())
def plan(ver):
    p=Path(__file__).with_name(f'nx_selection{ver}.json')
    if ver==28:assert hashlib.sha256(p.read_bytes()).hexdigest()=='065107c3d6564407ed9d92ac872a450c4b597f50792cfe2625b9118b7ce4a7ed'
    return js(p)
def calc(rows):
    result={};used=set()
    for stage,n in [('independent',120),('regression',300)]:
        planv=plan(28 if stage=='independent' else 27)
        by=rows[stage];out={};total={k:[] for k in ('V27','V28')}
        def compare(a,b):
            z=paired(a,b);z['V27']=z.pop('V24');z['V28']=z.pop('V25')
            z['prior_fn']=dict(collections.Counter(category(y) for x,y in zip(a,b) if x['gold']==1 and x['verdict']==0))
            z['new_fn']=dict(collections.Counter(category(x) for x,y in zip(a,b) if y['gold']==1 and x['verdict']!=0 and y['verdict']==0))
            z['routes']=dict(collections.Counter(r['evidence'] for r in b))
            for k,rs in [('V27',a),('V28',b)]:
                p=z[k];p['positive_recall_pct']=round(100*p['true_positives']/p['positives'],2)
                p['missed_positive_total']=p['positives']-p['true_positives']
            return z
        assert set(by)=={'paws','stsb'}
        for ds in ('paws','stsb'):
            ids=planv['sets'][ds]['ids']
            if stage=='independent':
                for ver in [25,26,27]:assert set(ids).isdisjoint(plan(ver)['sets'][ds]['ids'])
            for v in total:
                arr=by[ds][v]
                assert len(arr)==n and [r['i'] for r in arr]==ids and all(r['set']==ds for r in arr)
                if ds=='stsb':assert all(0<=r['target_score']<=5 and r['gold']==int(r['target_score']>=4) for r in arr)
                total[v].extend(arr)
            out[ds]=compare(by[ds]['V27'],by[ds]['V28'])
        out['pooled']=compare(total['V27'],total['V28'])
        hashes=set(r['sha'] for r in total['V28'])
        assert len(hashes)==2*n and not used&hashes
        used|=hashes;result[stage]=out
    return result
def tasks(log):
    assert len(log)==31 and log[0]['planned']==30 and log[0]['providers']==[] and log[0]['local']
    counts=collections.defaultdict(list)
    for r in log[1:]:
        assert type(r['ok']) is bool
        counts[r['area']].append(r['ok'])
    assert len(counts)==5 and all(len(v)==6 for v in counts.values())
    return {k:sum(v) for k,v in counts.items()}
def verify(d):
    if not __debug__:raise RuntimeError('Run without optimization')
    assert d['selection']==plan(28) and d['selection']['normalized_overlap']==0
    assert d['summary']==calc(d['rows'])
    for v in ('V27','V28'):
        f=d['functionality'][v]; assert f['scores']==tasks(f['log'])
        assert f['log'][0]['binary']==d['warm'][v+'-paws']['exe']==d['warm'][v+'-stsb']['exe']
    assert [x['case'] for x in d['functionality']['V27']['log'][1:]]==[x['case'] for x in d['functionality']['V28']['log'][1:]]
    for k,z in d['summary'].items():
        for ds,p in z.items():
            for v in ('V27','V28'):
                t=p[v]
                assert t['required']==(95*t['n'])//100+1
                print(k,ds,v,*[t[a] for a in ('n','correct','accuracy_pct','false_negatives','false_positives','abstentions','failed','positive_recall_pct','missing')])
            print('wins/losses',p['wins'],p['losses'],'original FN',p['prior_fn'],'new FN',p['new_fn'])
    for v in ('V27','V28'):print(v,d['functionality'][v]['scores'])
if __name__=='__main__':verify(js(sys.argv[1]))
