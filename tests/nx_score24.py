"""Recompute V24 metrics from the labeled evidence. No model, network or external dependencies."""
import collections,hashlib,json,math,sys
from nx_score22 import times,ci
def category(row):
 if row['status']!='done':return 'failed'
 if row['verdict'] is None:return 'abstained'
 return 'correct' if row['verdict']==row['gold'] else 'wrong'
def score(rows):
 n=len(rows)
 assert n>0 and len({(x['set'],x['i']) for x in rows})==n
 assert len({x['sha'] for x in rows})==n
 y=collections.Counter(x['gold'] for x in rows)
 c=collections.Counter(map(category,rows))
 for x in rows:
  assert x['gold'] in (0,1)
  text=x['reply'] if x['status']=='done' else ''
  assert x['verdict']==(1 if text.startswith('Sí, ') else 0 if text.startswith('No, ') else None)
 tp=sum(x['verdict']==x['gold']==1 for x in rows)
 tn=sum(x['verdict']==x['gold']==0 for x in rows)
 fp=sum(x['verdict']==1 and x['gold']==0 for x in rows)
 fn=sum(x['verdict']==0 and x['gold']==1 for x in rows)
 good=tp+tn;answered=good+fp+fn
 req=(95*n)//100+1
 assert good==c['correct'] and fp+fn==c['wrong'] and n==sum(y.values())
 return dict(n=n,positives=y[1],negatives=y[0],correct=good,wrong=c['wrong'],abstentions=c['abstained'],failed=c['failed'],
  false_positives=fp,false_negatives=fn,true_positives=tp,true_negatives=tn,answered=answered,accuracy_pct=round(100*good/n,2),
  balanced_pct=round(50*(tp/y[1]+tn/y[0]),2),precision_positive_pct=round(100*tp/(tp+fp),2) if tp+fp else None,
  coverage_pct=round(100*answered/n,2),answered_accuracy_pct=round(100*good/answered,2) if answered else None,
  wilson95_descriptive=ci(good,n),required=req,missing=max(0,req-good),passed=good>=req,engine=times(x['ms'] for x in rows),
  wall=times(x['wall_ms'] for x in rows),max_rss_kb=max(x['rss_kb'] or 0 for x in rows))
def paired(a,b):
 assert len(a)==len(b) and all((p['set'],p['i'],p['sha'],p['gold'])==(q['set'],q['i'],q['sha'],q['gold']) for p,q in zip(a,b))
 t=collections.Counter((category(p),category(q)) for p,q in zip(a,b))
 g=sum(v for (x,y),v in t.items() if x!='correct' and y=='correct')
 l=sum(v for (x,y),v in t.items() if x=='correct' and y!='correct')
 n=g+l;prob=min(1,2*sum(math.comb(n,j) for j in range(min(g,l)+1))/2**n)
 return dict(V23=score(a),V24=score(b),transitions={x+' -> '+y:v for (x,y),v in t.items()},wins=g,losses=l,delta_pp=round((g-l)*100/len(a),2),mcnemar_descriptive=prob)
def allsets(runs):
 out={}
 for k,n in [('paws',250),('external',546)]:
  assert len(runs[k]['V24'])==n
  out[k]=paired(runs[k]['V23'],runs[k]['V24'])
 out['pooled']=paired(*[runs['paws'][v]+runs['external'][v] for v in ('V23','V24')])
 return out
if __name__=='__main__':
 d=json.load(open(sys.argv[1]))
 out=allsets(d['rows'])
 assert out==d['summary']
 print(json.dumps(out,ensure_ascii=False,indent=2))
