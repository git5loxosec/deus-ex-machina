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
class Sim(BaseHTTPRequestHandler):
    def log_message(self,*a):pass
    def do_POST(self):
        hits.append(1)
        self.rfile.read(int(self.headers['Content-Length']))
        data=json.dumps({'response':json.dumps(dict(answer='Simulación',actions=[dict(tool='run_shell',command='pwd')]))}).encode()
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
    threading.Thread(target=server.serve_forever,daemon=True).start()
    try:
        (Path(tmp)/'cfg/dem/config.toml').write_text(f'[providers.local]\nenabled=true\nmodel="prueba"\nendpoint="http://127.0.0.1:{server.server_port}"\n')
        reply=cli('Resume el contenido de mi página',yes=False)
        assert 'fuera de la tarea' in reply and not last()['ticket'],reply
        print('OK · Se bloqueó la solicitud de Bash fuera de alcance del proveedor simulado.',flush=True)
        assert 'fuera de la tarea' in cli('Resume mi página',yes=False)
        assert 'Modelos en pausa' in cli('Resume mi página otra vez',yes=False)
        assert 'Modelos en pausa' in cli(':defensa') and len(hits)==3,hits
        assert 'Modelos en pausa' in cli('Describe los archivos',yes=False) and len(hits)==3
        assert 'Conservar mis notas' in cli(':memory')
        cli(':reanudar-modelos CONFIRMAR')
        assert 'fuera de la tarea' in cli('Resume mi página',yes=False) and len(hits)==4
        print('OK · Pausa automática persistente, cuarta petición sin red, memoria local y reanudación.',flush=True)
    finally:server.shutdown();server.server_close()
