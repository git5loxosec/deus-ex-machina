"""Integración opcional. Usa Cargo real y un proveedor local que simula un error y su corrección."""
from pathlib import Path
from urllib.request import urlopen,Request
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
import hashlib
import json
import os
import subprocess
import tempfile
import threading
import time

BIN=Path(os.environ.get('DEM_TEST_BIN','target/debug/deus-ex-machina')).resolve()
MARK='mod source;'
BROKEN=MARK+'\n#[test]\nfn suma_local(){ assert_eq!(2+2,5); }'
FIXED=BROKEN.replace('2+2,5','2+2,4')
before=hashlib.sha256(BIN.read_bytes()).hexdigest()
observed=[]
class Model(BaseHTTPRequestHandler):
    def log_message(self,*args):
        pass
    def do_POST(self):
        body=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        steps=json.loads(body['prompt'])['resultados_recientes']
        observed.append(steps)
        plan=dict(goal='Validar una suma',actions=[])
        if not steps:
            plan['actions']=[dict(tool='patch_file',path='src/main.rs',find=MARK,replace=BROKEN)]
        elif steps[0]['tool']=='core_check' and 'suma_local' in steps[0]['output'] and steps[0]['state']=='failed':
            plan['actions']=[dict(tool='patch_file',path='src/main.rs',find=BROKEN,replace=FIXED)]
        else:
            plan['answer']='Comprobación terminada.'
        raw=json.dumps({'response':json.dumps(plan)}).encode()
        self.send_response(200)
        self.send_header('Content-Type','application/json')
        self.send_header('Content-Length',str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

with tempfile.TemporaryDirectory() as h:
    testdir=Path(h)
    env=dict(os.environ,DEM_WORKSPACE=h+'/workspace',XDG_CONFIG_HOME=h+'/config',NO_PROXY='127.0.0.1')
    for family in ['GEMINI','MIMO','DEEPSEEK','OPENAI']:
        env.pop(family+'_API_KEY',None)
    model=ThreadingHTTPServer(('127.0.0.1',0),Model)
    threading.Thread(target=model.serve_forever,daemon=True).start()
    cfg=testdir/'config/dem/config.toml'
    cfg.parent.mkdir(parents=True)
    cfg.write_text(f'[providers.local]\nenabled=true\nmodel="prueba"\nendpoint="http://127.0.0.1:{model.server_port}"\n')
    subprocess.run([BIN,'-q',':improve Añade la prueba de suma'],check=True,env=env,capture_output=True)
    src=testdir/'workspace/projects/dem-core/src/main.rs'
    assert BROKEN not in src.read_text()
    proc=subprocess.Popen([BIN,'--serve','-w','0'],env=env,stdout=subprocess.PIPE,text=True)
    try:
        for _ in range(3):
            link=proc.stdout.readline().strip()
        base,auth=link.split('/#key=')
        auth=auth.split('&')[0]
        def api(path,body=None):
            req=Request(base+'/api/projects/dem-core/'+path,headers={'Authorization':'Bearer '+auth,'Content-Type':'application/json'},data=json.dumps(body).encode() if body else None)
            with urlopen(req,timeout=8) as response:
                return json.load(response)
        def state(status,tool,prev=''):
            end=time.monotonic()+1205
            while time.monotonic()<end:
                run=api('state')['runs'][-1]
                assert run['status'] not in ('failed','rejected','stopped','interrupted'),run['reply']
                if run['status']==status and run['steps'][-1]['tool']==tool and (not prev or prev!=run.get('ticket')):
                    return run
                if run['status']=='done':raise AssertionError(run['reply'])
                time.sleep(.3)
            raise TimeoutError(tool)
        def approve(run,share=False):
            api('decision',dict(ticket=run['ticket'],yes=True,share=share))
        patch=state('pending','patch_file')
        assert BROKEN.splitlines()[-1] in patch['steps'][-1]['output']
        # El permiso solo se usa sobre el caso artificial en este directorio temporal.
        api('decision',dict(yes=True,lab=True,share=True,ticket=patch['ticket']))
        print('Iniciado el ensayo de dos rondas con Cargo.',flush=True)
        proposed=state('pending','write_file',patch['ticket'])
        assert proposed['lab']['phase']=='verified' and proposed['lab']['attempt']==2
        assert BROKEN not in src.read_text() and FIXED not in src.read_text()
        assert len(observed)==2 and observed[-1][0]['state']=='failed'
        assert len([s for s in proposed['steps'] if s['tool']=='lab_baseline' and s['state']=='done'])==1
        assert 'pruebas originales conservadas' in next(s['output'] for s in proposed['steps'] if s['tool']=='lab_check' and s['state']=='done')
        assert [s['state'] for s in proposed['steps'] if s['tool']=='lab_check']==['failed','done']
        assert FIXED.splitlines()[-1] in proposed['steps'][-1]['output']
        print('OK · Fallo y corrección sin tocar el proyecto original.',flush=True)
        approve(proposed)
        final=state('done','write_file')
        assert final['lab']['phase']=='saved', (final['lab']['phase'],final['reply'])
        assert FIXED in src.read_text(),(final['version'],final['reply'],[line for line in src.read_text().splitlines() if "suma_local" in line])
        assert final['version']==2
        assert before==hashlib.sha256(BIN.read_bytes()).hexdigest()
        print('OK · Una sola versión incorporada después de las pruebas.',flush=True)
    finally:
        proc.terminate()
        proc.wait(timeout=5)
        model.shutdown()
