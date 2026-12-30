"""Evaluate the deployed guarded interface, including abstentions as misses.
An independent run of the same 300 cases. Local loopback only. Never retries a prompt.
"""
from pathlib import Path
import sys,os,hashlib,time,json,tempfile,urllib.request
import pyarrow.parquet as pq
from nx_studio21 import sha,start,stop
second=sys.argv[-1]=='--holdout-b'
exe,assets,test=(Path(x).resolve() for x in sys.argv[1:4])
pin=Path(__file__).with_name('nx_selection21b.json' if second else 'nx_selection21.json')
assert sha(pin)==('10dd666922d457a6c97d5909036f98598e0a7a18386a1a9d2af4062bdb82400c' if second else '66a4357f8cb80623f6c321a50d92376b3c6c68f99cba210eaee7bb8405045ca0')
fixed=json.loads(pin.read_text())
assert sha(test)==fixed['sha']['es.parquet']
rows=pq.read_table(test).to_pylist()
def keypair(i):return tuple(sorted(rows[i][k].strip().casefold() for k in ('sentence1','sentence2')))
keys={keypair(i) for i in fixed['ids']}
assert len(keys)==len(fixed['ids'])==300 and keys.isdisjoint({keypair(i) for i in fixed['excluded']})
opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
with tempfile.TemporaryDirectory() as tmp:
    p,base,key=start(exe,assets,tmp)
    def api(path,body=None):
        req=urllib.request.Request(base+'/api/projects/principal/'+path,
              data=json.dumps(body,ensure_ascii=False).encode() if body else None,
              headers={'Content-Type':'application/json','Authorization':'Bearer '+key})
        with opener.open(req,timeout=35) as f:return json.load(f)
    def answer(text):
        t=time.monotonic()
        body={'query':text}
        intent=api('intent',body)
        assert intent['kind']=='local' and intent['target']=='principal'
        job=api('chat',body)
        assert job['target']=='principal'
        cursor=''
        while time.monotonic()-t<145:
            state=api('state'+('?cursor='+cursor if cursor else ''))
            if not state.get('idle'):
                cursor=state['cursor']
                r=next((r for r in state['runs'] if r['id']==job['run']),None)
                if r and r['status'] not in ('planning','executing','verifying','running'):
                    assert r['provider']=='Local' and r['prompt']==text and not r.get('steps')
                    result=None
                    if r['status']=='done':
                        if r['reply'].startswith('Sí, parecen'):result=1
                        if r['reply'].startswith('No, parecen'):result=0
                    return dict(status=r['status'],verdict=result,evidence=r['evidence'],ms=r.get('elapsed_ms'),
                                wall_ms=round((time.monotonic()-t)*1000,3),rss_kb=state['info'].get('rss_kb'))
            time.sleep(.10)
        raise TimeoutError('Studio')
    try:
        warm=answer('Compara «La casa es roja.» y «La casa es roja.»')
        assert warm['verdict']==1
        print(json.dumps(dict(warm=warm,exe=sha(exe))),flush=True)
        for i in fixed['ids']:
            a,b=rows[i]['sentence1'],rows[i]['sentence2']
            assert '||' not in a+b
            result=answer(':comparar '+a+' || '+b)
            print(json.dumps(dict(i=i,sha=hashlib.sha256((a+'\n'+b).encode()).hexdigest(),gold=rows[i]['label'],**result),ensure_ascii=False),flush=True)
    finally:stop(p)
