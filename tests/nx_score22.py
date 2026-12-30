"""Recompute all reported scores from the JSON rows using only Python stdlib."""
import collections,math,statistics
def pct(a,b):return round(100*a/b,2) if b else None
def ci(k,n):
    if not n:return None
    z=1.959964;p=k/n;m=1+z*z/n
    center=(p+z*z/(2*n))/m
    rad=z*(p*(1-p)/n+z*z/(4*n*n))**.5/m
    return [round(100*x,2) for x in (center-rad,center+rad)]
def score(p,y):
    assert len(p)==len(y)
    n=len(y);correct=sum(a==b for a,b in zip(p,y));answered=sum(a is not None for a in p)
    return dict(n=n,answered=answered,coverage_pct=pct(answered,n),correct=correct,abstain_or_error=n-answered,
                overall_pct=pct(correct,n),wilson95=ci(correct,n),conditional_pct=pct(correct,answered),
                false_positive=sum(a==1 and b==0 for a,b in zip(p,y)),
                false_negative=sum(a==0 and b==1 for a,b in zip(p,y)),goal=correct>.95*n)
def times(seq):
    xs=sorted(x for x in seq if x is not None)
    if not xs:return None
    return dict(n=len(xs),p50_ms=round(statistics.median(xs),2),p95_ms=round(xs[math.ceil(.95*len(xs))-1],2),
                mean_ms=round(statistics.mean(xs),2),max_ms=round(max(xs),2),total_s=round(sum(xs)/1000,3))
def studio(rows):
    return dict(result=score([x['verdict'] for x in rows],[x['gold'] for x in rows]),
            routes=dict(collections.Counter(x['evidence'] for x in rows)),
            statuses=dict(collections.Counter(x['status'] for x in rows)),
            engine=times(x['ms'] for x in rows),http=times(x['wall_ms'] for x in rows),
            peak_observed_rss_kb=max(x['rss_kb'] or 0 for x in rows))

def classify(x):
    if x['status']!='done':return 'error'
    if x['verdict'] is None:return 'review'
    return 'correct' if x['verdict']==x['gold'] else 'wrong'

def compare(a,b):
    assert len(a)==len(b)==300 and len({x['i'] for x in a})==300
    changes=collections.Counter()
    for p,q in zip(a,b):
        assert (p['i'],p['sha'],p['gold'])==(q['i'],q['sha'],q['gold'])
        assert p['gold'] in [0,1]
        for row in (p,q):
            text=row['reply'] if row['status']=='done' else ''
            assert row['verdict']==(1 if text.startswith('Sí, ') else 0 if text.startswith('No, ') else None)
        changes[classify(p)+' -> '+classify(q)]+=1
    gains=sum(n for k,n in changes.items() if k.endswith(' -> correct') and not k.startswith('correct'))
    losses=sum(n for k,n in changes.items() if k.startswith('correct') and not k.endswith(' -> correct'))
    n=gains+losses
    prob=min(1.,2*sum(math.comb(n,j) for j in range(min(gains,losses)+1))/2**n)
    return dict(V21=studio(a),V22=studio(b),transitions=dict(changes),gains=gains,losses=losses,
                paired_delta_pp=round((gains-losses)*100/300,2),mcnemar_exact_two_sided=prob,
                missing_to_exceed_95=max(0,286-sum(classify(x)=='correct' for x in b)))

if __name__=='__main__':
    import json,sys
    data=json.load(open(sys.argv[1]))
    result=compare(data['rows']['V21'],data['rows']['V22'])
    assert result==data['summary']
    print(json.dumps(result,ensure_ascii=False,indent=2))
