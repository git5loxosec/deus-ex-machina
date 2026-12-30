import json,sys,urllib.request,tempfile,time
from pathlib import Path

from nx_studio21 import start,stop
root=Path(sys.argv[2]).resolve()
exe=Path(sys.argv[1]).resolve()
opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
for mode in ['original_only','partial','bad_hash','no_translator','partial_e5','bad_e5']:
 with tempfile.TemporaryDirectory() as tmp:
    d=Path(tmp)/'assets';d.mkdir()
    for f in root.iterdir():
        if mode=='original_only' and f.name.startswith('e5-'):continue
        if mode=='partial_e5' and f.name=='e5-tokenizer.json':continue
        if mode=='bad_e5' and f.name=='e5-model_quantized.onnx':
            (d/f.name).write_bytes(b'not a model');continue
        if 'v22' in f.name and (mode=='original_only' or (mode=='partial' and f.name!='beto-v22-tokenizer.json')):continue
        if mode=='no_translator' and 'encoder_' in f.name:continue
        if mode=='bad_hash' and f.name=='beto-v22-int8.onnx':
            (d/f.name).write_bytes(b'test invalid model')
        else:(d/f.name).symlink_to(f)
    p,base,key=start(exe,d,tmp)
    def api(path,body=None):
        req=urllib.request.Request(base+'/api/projects/principal/'+path,
              data=json.dumps(body,ensure_ascii=False).encode() if body else None,
              headers={'Content-Type':'application/json','Authorization':'Bearer '+key})
        with opener.open(req,timeout=35) as f:return json.load(f)
    try:
        q='Compara «El niño duerme.» y «El niño descansa.»' if mode!='original_only' else ':comparar Hola || Hola'
        if mode=='bad_e5':q=':comparar Los científicos presentaron un informe sobre las corrientes marinas. || Mi hermana compró frutas en el mercado local.'
        job=api('chat',{'query':q})
        for _ in range(700):
            r=next((r for r in api('state')['runs'] if r['id']==job['run']),None)
            if r and r['status'] in ['done','failed','partial','stopped']:break
            time.sleep(.2)
        else:raise TimeoutError(mode)
        assert r['provider']=='Local' and not r.get('steps')
        print(json.dumps(dict(mode=mode,status=r['status'],reply=r['reply'],evidence=r['evidence'],actions=len(r['steps'])),ensure_ascii=False),flush=True)
        if mode=='original_only':assert r['status']=='done' and 'compatibilidad V21' in r['evidence']
        elif mode=='no_translator':assert r['status']=='done' and not r['reply'].startswith(('Sí,','No,')) and 'falló' in r['evidence']
        else:assert r['status']=='failed' and not r['reply'].startswith(('Sí,','No,'))
    finally:stop(p)
