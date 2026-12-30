"""Independent paired recount. No networking. Infer both variants before looking up gold."""
from pathlib import Path
import json,sys,hashlib,zipfile
from nx_develop30 import HOLD,sha
from nx_report29 import unique
from nx_report30 import ORDER,CASES30,BLOCK,validate_profile
from statistics import median
import math

def stats(rows,version):
    n=len(rows);p=sum(r['gold'] for r in rows);negative=n-p
    assert p and negative
    tp=sum(x[version]==1 and x['gold']==1 for x in rows)
    tn=sum(x[version]==0 and x['gold']==0 for x in rows)
    fp=sum(x[version]==1 and x['gold']==0 for x in rows)
    fn=sum(x[version]==0 and x['gold']==1 for x in rows)
    return dict(n=n,correct=tp+tn,accuracy=round(100*(tp+tn)/n,2),balanced=round(50*(tp/p+tn/negative),2),
                positives=p,detected=tp,fp=fp,fn=fn,other=n-tp-tn-fp-fn,always_negative=negative)

def recount(groups):
    out={}
    for group,rows in groups.items():
        assert len(rows)==dict(first=240,second=240,new=107,history27=600,history28=240)[group]
        assert len({r['sha'] for r in rows})==len(rows)
        assert all(x['gold'] in (0,1) and x['v29'] in (0,1,None) and x['v30'] in (0,1,None) for x in rows)
        if group=='new':
            assert [[x['set'],x['i'],x['sha']] for x in rows]==json.loads(HOLD.read_text())['test']
        out[group]={k:stats(rows,k) for k in ('v29','v30')}
        out[group].update(changes=sum(r['v29']!=r['v30'] for r in rows),
            gains=sum(r['v29']!=r['gold']==r['v30'] for r in rows),
            losses=sum(r['v29']==r['gold']!=r['v30'] for r in rows))
    return out

def collect(root,out,prior,only_new=False):
    plan=json.loads(HOLD.read_text())
    assert sha(root/'es15.zip')==plan['archive']
    assert sha(prior)=='cb45bdcf3df75bb014ab7e7240649cf03a7c2f5e943e3d4edb668b4f9cb3d667'
    e=json.loads(prior.read_text())
    def load(name,groups):
        it=iter((out/(name+'.jsonl')).read_text().splitlines())
        sig=json.loads(next(it))
        assert sig['groups']==groups and sig['selection']==sha(HOLD)
        data=[json.loads(line) for line in it]
        for x in data:
            assert x['provider']=='Local' and not x['actions'] and x['status']=='done'
            assert x['verdict']==(1 if x['reply'].startswith('Sí, ') else 0 if x['reply'].startswith('No, ') else None)
        return sig['exe'],data
    old,ref=load('base-new',['new'])
    new,current=load('new',['new'])
    assert len(ref)==len(current)==len(plan['test'])==107 and old!=new
    assert [[x['set'],x['i'],x['sha']] for x in ref]==plan['test']
    with zipfile.ZipFile(root/'es15.zip') as z:
        targets={g:z.read(f'STS.gs.{g}.txt').decode('utf-8-sig').splitlines() for g in ('wikipedia','newswire')}
    for x in ref:
        v=float(targets[x['set']][x['i']])
        assert 0<=v<=4
        x['gold']=int(v>=plan['threshold'])
    def join(a,b):
        assert a['sha']==b['sha'] and a['i']==b['i'] and a['status']=='done'
        return dict(set=a['set'],i=a['i'],sha=a['sha'],gold=a['gold'],v29=a['verdict'],v30=b['verdict'],
                    narrative='extensos' in b['evidence'])
    table={'new':[join(a,b) for a,b in zip(ref,current,strict=True)]}
    if not only_new:
        for label,names in (('first',['first','second']),('paws-27',['paws-27','stsb-27']),('paws-28',['paws-28','stsb-28'])):
            pin,data=load(label,names);assert pin==new
            for key in names:
                if key=='first':
                    g=key;base=[r for k in ('wikipedia','newswire') for r in e['rows']['external'][k]['v29']]
                elif key=='second':g=key;base=e['shadow']['v29']
                else:
                    tag,v=key.split('-');g='history'+v;base=e['rows'][g][tag]['v29']
                table.setdefault(g,[]).extend(join(a,b) for a,b in zip(base,[x for x in data if x['group']==key],strict=True))
    return dict(old=old,new=new,rows=table,metrics=recount(table))

def timing(runs):
    assert [x['version'] for x in runs]==list(ORDER)
    out={}
    for v in [29,30]:
        trials=[x for x in runs if x['version']==v]
        cycles=[]
        times={k:[] for k in BLOCK}
        pre=[]
        for trial in trials:
            assert trial['scope']==dict(scope='laboratory',physical=False)
            assert validate_profile(trial['profile'],v)
            data=trial['studio'];rows=data['cases'];load=data['load']
            assert data['ok'] and data['passed']==len(rows)==data['total'] and data['authenticated']
            assert not data['providers'] and not data['actions'] and all(x['ok'] for x in rows)
            assert load['stop']=='duration_reached' and load['elapsed_ms']>=60000
            assert [x['case'] for x in rows]==CASES30+load['cycles']*BLOCK
            head=rows[:len(CASES30)]
            rest=rows[len(CASES30):]
            pre.append(dict(first=head[0]['engine_ms'],invalid=head[9]['engine_ms'],valid=head[10]['engine_ms'],
                        combined=head[9]['engine_ms']+head[10]['engine_ms'],initial=sum(x['engine_ms'] for x in head),
                        cycle_count=load['cycles'],peak=max(x['rss_kb'] for x in rows)))
            cycles.extend(sum(x['engine_ms'] for x in rest[i:i+4]) for i in range(0,len(rest),4))
            for x in rest:times[x['case']].append(x['engine_ms'])
        def summary(vals):
            return dict(p50=median(vals),p95=sorted(vals)[math.ceil(.95*len(vals))-1])
        out[str(v)]=dict(initial=pre,cycle=summary(cycles),times={k:summary(t) for k,t in times.items()})
    return out
def check_delivery(d):
    # v30 in evaluation.rows denotes the experiment. "default" denotes the
    # production setting in the private candidate. Recount them separately.
    rows=d['evaluation']['rows']
    original={}
    for k,v in rows.items():
        assert all(r['default'] in (None,0,1) for r in v)
        original[k]=dict(n=len(v),changes=sum(r['v29']!=r['default'] for r in v),
                         default=stats(v,'default'))
        if k=='new':assert all(r['repeat']==r['v30'] for r in v)
    assert original==d['defaults']
    for r in d['runs']:
        assert r['dem_sha256']==d['linux']['v'+str(r['version'])]
    for name,n in [('tasks28',30),('missions29',13),('variants29',36),('relations29',50),('behavior28',26)]:
        group=d['checks'][name]
        assert len(group)==n and all(x['ok'] is True and not x.get('unexpected') for x in group)
    assert all(r['rejected'] and r['actions']==0 for r in d['checks']['assets'])
    for name in ('arm30','check30'):
        r=d['emulated'][name]
        assert r['scope']==dict(scope='laboratory',physical=False) and r['version']==30
        st=r['studio']
        assert st['ok'] and st['passed']==st['total']==30
        assert st['authenticated'] and st['providers']==st['actions']==0
        assert [x['case'] for x in st['cases']]==CASES30 and all(x['ok'] for x in st['cases'])
    assert d['android']['dem']==__import__('nx_report30').PIN30
    assert d['android']['reference']==__import__('nx_report30').PIN29
    assert sha(HOLD.parent.parent/'tools/nx-native/src/narrative30.json')==d['training']['model']
    return original

if __name__=='__main__':
    if not __debug__:raise RuntimeError('Assertions required')
    if sys.argv[1]=='collect':
        result=collect(*[Path(x) for x in sys.argv[2:5]],only_new='--new' in sys.argv)
        print(json.dumps(result,ensure_ascii=False,separators=(',',':')))
    else:
        evidence=json.loads(Path(sys.argv[1]).read_text(),object_pairs_hook=unique)
        a=recount(evidence['evaluation']['rows'])
        assert a==evidence['evaluation']['metrics']
        b=timing(evidence['runs']);assert b==evidence['timing']
        print(json.dumps(dict(experimental=a,defaults=check_delivery(evidence),timing=b),ensure_ascii=False,indent=2))
