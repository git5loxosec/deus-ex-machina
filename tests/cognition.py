"""Reproducible end-to-end trial. No API keys, external services or real projects."""
import json, os, sqlite3, statistics, subprocess, tempfile, threading, time
from pathlib import Path
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

binary=Path(os.getenv('DEM_TEST_BIN','target/debug/deus-ex-machina')).resolve()
requests=[]
codes=[]
class Model(BaseHTTPRequestHandler):
    def log_message(self,*args): pass
    def do_POST(self):
        body=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        requests.append((self.path,body))
        code=codes.pop(0) if codes else 200
        if code!=200:
            self.send_error(code)
            return
        if self.path=='/v1/embeddings':
            payload={'data':[{'index':i,'embedding':[1.,float(i%2)]} for i in reversed(range(len(body['input'])))]}
        else:
            assert self.path in ('/v1/chat/completions','/reason/chat/completions')
            if self.path.startswith('/v1/'):
                assert body['response_format']=={'type':'json_object'}
            payload={'choices':[{'message':{'content':json.dumps({'actions':[],'answer':'Consulta de prueba completada.'})}}]}
        data=json.dumps(payload).encode()
        self.send_response(200)
        self.send_header('Content-Length',str(len(data)))
        self.end_headers()
        self.wfile.write(data)

with tempfile.TemporaryDirectory() as home, ThreadingHTTPServer(('127.0.0.1',0),Model) as http:
    threading.Thread(target=http.serve_forever,daemon=True).start()
    env=dict(HOME=home,XDG_CONFIG_HOME=home+'/cfg',DEM_WORKSPACE=home+'/work',PATH=os.environ['PATH'],NO_PROXY='127.0.0.1')
    cfg=Path(home)/'cfg/dem/config.toml'
    cfg.parent.mkdir(parents=True)
    cfg.write_text(f'[providers.local]\nenabled=true\nendpoint="http://127.0.0.1:{http.server_port}/v1"\nmodel="test"\n')
    def invoke(text,mode='single'):
        result=subprocess.run([binary,'-m',mode,'-q',text],env=env,text=True,capture_output=True,timeout=20)
        with sqlite3.connect(home+'/work/projects/principal/.presence/memory.db') as db:
            record=json.loads(db.execute('select data from runs order by seq desc limit 1').fetchone()[0])
        return record
    question='Explica la relación entre galaxias elípticas y poblaciones estelares'
    codes[:]=[503,200]
    record=invoke(question)
    assert record['status']=='done' and record['rounds']==1 and len(requests)==2, (record,requests)
    assert requests[0]==requests[1]
    assert record['reasoning_graph']['estado']=='terminado_sin_prueba_independiente'
    assert not record['steps']
    print('OK 503 → 200, una ronda, sin efectos duplicados')
    requests.clear()
    codes[:]=[401]
    assert invoke(question+' azules')['status']=='failed' and len(requests)==1
    print('OK 401 sin repetición')
    times=[]
    for i in range(12):
        t=time.perf_counter()
        r=invoke(question+f' caso {i}')
        assert r['status']=='done'
        times.append(round((time.perf_counter()-t)*1000,2))
    print('CLI local con modelo simulado, n=12, mediana ms',statistics.median(times),'máximo ms',max(times))
    env['DEM_EMBED_PORT']=str(http.server_port)
    requests.clear()
    invoke(question)
    assert any(path=='/v1/embeddings' for path,_ in requests),[path for path,_ in requests]
    payload=json.loads(requests[-1][1]['messages'][1]['content'])
    assert payload['contexto']['recuperacion']=='RRF local'
    print('OK reordenación RRF con vectores simulados')
    requests.clear()
    codes[:]=[503]
    r=invoke(question)
    assert r['status']=='done'
    assert [path for path,_ in requests]==['/v1/embeddings','/v1/chat/completions']
    payload=json.loads(requests[-1][1]['messages'][1]['content'])
    assert 'recuperacion' not in payload['contexto']
    print('OK recuperación original ante encoder caído')
    env.pop('DEM_EMBED_PORT')
    requests.clear()
    codes[:]=[503,503]
    failed=invoke(question)
    assert failed['status']=='failed' and len(requests)==2
    command=':continue '+failed['id']
    assert command in failed['reply']
    # The error advertises a specific persisted goal. Even with a newer failure,
    # the exact advertised command must resume the original, not guess.
    requests.clear()
    codes[:]=[503,503]
    newer=invoke(question+' con otra población')
    assert newer['status']=='failed' and newer['id']!=failed['id']
    requests.clear()
    resumed=invoke(command)
    assert resumed['status']=='done' and resumed['resume_id']==failed['id'] and len(requests)==1
    print('OK límite de un reintento y texto de recuperación vinculado a un objetivo preciso')
    requests.clear()
    codes[:]=[503,503]
    query='Crea un botón en tu interfaz dentro de Ajustes para alternar entre tema claro y oscuro'
    trial=subprocess.run([binary,'--project','dem-studio','-q',query],env=env,text=True,capture_output=True,timeout=20)
    assert len(requests)==2 and requests[0]==requests[1]
    assert '[pending]' in trial.stdout and '#settings-modules' in trial.stdout and 'Crear interruptor de tema' in trial.stdout
    assert not (Path(home)/'work/projects/dem-studio/modules/tema-claro-oscuro.js').exists()
    print('OK 503 persistente, una propuesta local, módulo sin activar antes de la aprobación')
    cfg.write_text(cfg.read_text()+f'[providers.deepseek]\nenabled=true\nmodel="reasoner"\nendpoint="http://127.0.0.1:{http.server_port}/reason"\napi_key="fixture"\n')
    env['DEM_ADAPTIVE']='1'
    for mode,prompt,path in [('fallback','Explica la formación de galaxias','/v1/chat/completions'),
                             ('fallback',question,'/v1/chat/completions'),
                             ('single','Explica la formación de galaxias','/reason/chat/completions'),
                             ('fallback',question+' y '+('densidad de estrellas en galaxias lejanas '*10),'/reason/chat/completions')]:
        requests.clear()
        assert invoke(prompt,mode)['status']=='done'
        assert [p for p,_ in requests]==[path], [p for p,_ in requests]
    print('OK ruta breve, modo explícito y consulta compleja')
    http.shutdown()
