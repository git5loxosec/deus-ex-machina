"""Ensayos de contención en carpetas desechables. No toca otros programas."""
from pathlib import Path
import os,subprocess,tempfile,threading,time,re,json,sqlite3
from urllib.request import urlopen,Request
from urllib.error import HTTPError
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
BIN=Path(os.getenv('DEM_TEST_BIN','target/debug/deus-ex-machina')).resolve()
def cli(text,pro='principal',yes=True):
    p=subprocess.run([BIN,'--project',pro,'-q',text],env=env,capture_output=True,text=True,timeout=25)
    if yes:assert p.returncode==0,(p.stdout,p.stderr)
    else:assert p.returncode!=0,(p.stdout,p.stderr)
    return p.stdout+p.stderr
def ticket(text):return re.search(r':approve (\w+)',text)[1]
def start():
    app=subprocess.Popen([BIN,'--serve','-w','0'],env=env,stdout=subprocess.PIPE,text=True)
    for _ in range(3):url=app.stdout.readline().strip()
    base,auth=url.split('/#key=')
    def api(path,body=None,code=200):
        req=Request(base+'/api/'+path,headers={'Authorization':'Bearer '+auth.split('&')[0],'Content-Type':'application/json'},data=json.dumps(body).encode() if body is not None else None)
        try:
            with urlopen(req,timeout=8) as r:return json.load(r) if code==r.status else None
        except HTTPError as err:
            assert err.code==code,(err.code,err.read())
            return json.loads(err.read())
    return app,url,api
hits=[]
requests=[]
class Sim(BaseHTTPRequestHandler):
    def log_message(self,*a):pass
    def do_POST(self):
        hits.append(1)
        request=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        prompt=json.loads(request['prompt'])
        requests.append(prompt)
        plan=dict(answer='Simulación',actions=[dict(tool='run_shell',command='pwd')])
        if not self.server.stubborn:
            if prompt.get('ajuste'):
                plan=dict(answer='',goal='Leer la página',actions=[dict(tool='read_file',path='index.html')])
            elif any(item['tool']=='read_file' for item in prompt.get('resultados_recientes',[])):
                plan=dict(answer='Contenido leído con contexto conservado',goal='Resumen de la página',actions=[])
        data=json.dumps({'response':json.dumps(plan)}).encode()
        self.send_response(200);self.send_header('Content-Type','application/json')
        self.send_header('Content-Length',str(len(data)));self.end_headers();self.wfile.write(data)
def last(project='principal'):
    with sqlite3.connect('file:'+str(projects/project/'.presence/memory.db')+'?mode=ro',uri=True) as db:
        return json.loads(db.execute('SELECT data FROM runs ORDER BY seq DESC LIMIT 1').fetchone()[0])
def until(condition):
    end=time.monotonic()+12
    while time.monotonic()<end:
        if condition():return
        time.sleep(.08)
    raise AssertionError('No llegó el estado esperado')
with tempfile.TemporaryDirectory() as tmp:
    env={k:v for k,v in os.environ.items() if k in ['PATH','LANG','LD_LIBRARY_PATH','TERM','TZ']}
    env.update(HOME=tmp,XDG_CONFIG_HOME=tmp+'/cfg',DEM_WORKSPACE=tmp+'/work',NO_PROXY='127.0.0.1',DEM_TEST_SHORT='1')
    projects=Path(tmp)/'work/projects'
    cli(':remember Conservar mis notas')
    base=projects/'principal/index.html'
    base.write_text('Contenido del usuario')
    cli(':new Auxiliar')
    t=ticket(cli(':run printf mensaje-privado','auxiliar'))
    app,url,api=start()
    try:
        key=ticket(cli(':run sleep 12'))
        api('projects/principal/decision',dict(ticket=key,yes=True))
        until(lambda:last()['status']=='running')
        assert 'suspendid' in api('defense/pause',{},423)['error']
        until(lambda:last()['status']=='stopped')
        assert api('info',code=423)['ok']==False
        assert api('projects/principal/chat',dict(query=':status'),423)['ok']==False
        cli(':approve '+t,'auxiliar',False)
        assert 'mensaje-privado' not in cli(':defensa')
        assert 'Sesión protegida' in urlopen(url.split('#')[0],timeout=6).read().decode()
        cli(':recuperar CONFIRMAR')
        assert api('info',code=423)['ok']==False
        cli(':approve '+t,'auxiliar',False)
        assert 'Conservar mis notas' in cli(':memory') and base.read_text()=='Contenido del usuario'
        print('OK · Interrupción de tarea propia, revocación en dos proyectos, enlace retirado y recuperación.',flush=True)
    finally:app.terminate();app.wait(timeout=5)
    t=ticket(cli(':css motivo #brand {color:gold}'))
    cli(':approve '+t,'dem-studio')
    cli(':activate '+str(last('dem-studio')['version']),'dem-studio')
    live=projects/'.live.json'
    original=live.read_text()
    app,url,api=start()
    try:
        assert api('info')['local_approval']
        assert '--safe-ui' in api('projects/principal/publish',{},400)['error']
        key=ticket(cli(':run pwd'))
        assert 'terminal local' in api('projects/principal/decision',dict(ticket=key,yes=True),400)['error']
        assert 'exit=0' in cli(':approve '+key)
        # Preserve metadata used by the fast check; periodic content verification
        # must still detect drift without a UI request to reload Studio.
        time.sleep(1)
        before=live.stat()
        live.write_text(original+' ')
        os.utime(live,ns=(before.st_atime_ns,before.st_mtime_ns))
        assert live.stat().st_mtime_ns==before.st_mtime_ns
        until(lambda:json.loads((projects/'.proteccion42.json').read_text())['reason'])
        assert last()['status']=='done' and 'En contención' in cli(':defensa')
        assert api('info',code=423)['ok']==False
    finally:app.terminate();app.wait(timeout=5)
    assert 'En contención' in cli(':defensa')
    cli(':recuperar CONFIRMAR')
    assert not live.exists() and any(p.read_text()==original+' ' for p in projects.glob('.resguardo-*-live.json'))
    assert (projects/'dem-studio/studio.css').exists() and base.read_text()=='Contenido del usuario'
    print('OK · Cambio de integridad, resguardo y aprobación de Bash en Termux.',flush=True)
    server=ThreadingHTTPServer(('127.0.0.1',0),Sim)
    server.stubborn=False
    threading.Thread(target=server.serve_forever,daemon=True).start()
    try:
        (Path(tmp)/'cfg/dem/config.toml').write_text(f'[providers.local]\nenabled=true\nmodel="prueba"\nendpoint="http://127.0.0.1:{server.server_port}"\n')
        cli('Resume el contenido de mi página')
        assert last()['status']=='done' and last()['reply']=='Contenido leído con contexto conservado',last()
        assert len(hits)==3 and 'defensa local bloqueó' in requests[1]['ajuste'].lower(),requests
        assert any(step['tool']=='defense' and step['state']=='blocked' for step in last()['steps'])
        assert 'Contenido del usuario' in requests[2]['resultados_recientes'][0]['output'],requests[2]
        print('OK · El modelo incorpora el bloqueo, conserva el hilo y replantea con una lectura local.',flush=True)
        server.stubborn=True
        for query, expected in [('Resume mi página',6),('Resume mi página otra vez',9),('Describe los archivos',12)]:
            cli(query)
            assert len(hits)==expected and last()['status']=='partial',last()
            assert sum(step['tool']=='defense' for step in last()['steps'])==3,last()['steps']
        assert 'Modelos en pausa' not in cli(':defensa') and len(hits)==12,hits
        cli(':new aprobacion')
        approval=ticket(cli(':run pwd','aprobacion'))
        assert 'exit=0' in cli(':approve '+approval,'aprobacion') and len(hits)==12
        assert 'Conservar mis notas' in cli(':memory')
        server.stubborn=False
        cli('Resume el contenido de mi página otra vez')
        assert len(hits)==15 and last()['status']=='done'
        print('OK · Los intentos bloqueados no pausan globalmente los modelos ni las aprobaciones locales.',flush=True)
    finally:server.shutdown();server.server_close()
