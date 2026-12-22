"""Contratos de DEM v2 con un proveedor local simulado, sin claves ni servicios externos."""
import os,subprocess,tempfile,sqlite3,json
from pathlib import Path
BIN=Path(os.getenv("DEM_TEST_BIN","target/debug/deus-ex-machina")).resolve()
def init(h):
    env={k:v for k,v in os.environ.items() if k in ['PATH','LANG','LD_LIBRARY_PATH','TERM','TZ']}
    env.update(HOME=h,XDG_CONFIG_HOME=h+'/cfg',DEM_WORKSPACE=h+'/work',NO_PROXY='127.0.0.1')
    return env,Path(h)/"work/projects"
def result(root,pro='principal'):
    db=root/pro/'.presence/memory.db'
    with sqlite3.connect(f'file:{db}?mode=ro',uri=True) as c:
        return json.loads(c.execute('select data from runs order by seq desc limit 1').fetchone()[0])
def call(env,s,pro='principal',mode='fallback'):
    run=subprocess.run([BIN,'--project',pro,'-m',mode,'-q',s],env=env,text=True,capture_output=True,timeout=20)
    return run.returncode,run.stdout,run.stderr
def getlook(root):
    st=root/'.studio-state.json'
    return json.loads(st.read_text()).get('look',{}) if st.exists() else {}
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
import threading
asked=[]
palette_prompt="En tu interfaz cambia el acento que ya ves en rojo: déjalo violeta y respeta lo demás."
class Scripted(BaseHTTPRequestHandler):
 def log_message(self,*a):pass
 def do_POST(self):
    inp=json.loads(json.loads(self.rfile.read(int(self.headers['Content-Length'])))['prompt'])
    asked.append(inp)
    act=[]
    text=inp['peticion']
    answer="Listo, quedó implementado."
    if "mi página" in text and 'dorado' in text:act=[dict(tool='ui_apply',changes=[dict(op='style',target='send',css={'background-color':'#FFC35C'})])]
    if "interfaz" in text and "calma" in text:act=[dict(tool='ui_apply',changes=[dict(op='scene',wallpaper='ocean')])]
    if text.startswith(palette_prompt):
        colors=inp['studio_en_vivo']['apariencia']['colors']
        assert colors['accent']=='#438CFF' and colors['secondary']=='#F04454'
        act=[dict(tool='ui_apply',changes=[{
            'op':'replace_palette_color','from':'#F04454','to':'#8B5CF6','preserve':'#438CFF',
        }])]
    if "otra variante" in text:answer="¿Qué otra variante prefieres?"
    if 'leyenda' in text:
        if inp.get('reanudacion'):
            act=[dict(tool='patch_file',path='index.html',find='Lectura actual 2957',replace='Nueva leyenda')]
        elif inp['tarea']['ronda']==1:act=[dict(tool='read_file',path='index.html')]
        else:
            self.send_error(503)
            return
    raw=json.dumps({'response':json.dumps({'answer':answer,'goal':'Edición controlada','actions':act})}).encode()
    self.send_response(200);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
http=ThreadingHTTPServer(('127.0.0.1',0),Scripted)
threading.Thread(target=http.serve_forever,daemon=True).start()
def mock(h):
    cfg=Path(h)/'cfg/dem/config.toml'
    cfg.parent.mkdir(parents=True)
    cfg.write_text(f'[providers.local]\nenabled=true\nendpoint="http://127.0.0.1:{http.server_port}"\nmodel="simulador"\n')
cases=[('agent','Modifica tu interfaz para añadir una función de contraste automático','dem-studio'),('agent','Añade una función de favoritos a mi página','tienda'),('fallback','Añade una función de favoritos a mi página','tienda'),('agent','Modifica la función de memoria para mostrar la versión en el arranque','dem-core'),('fallback','Cambia en mi página el botón de comprar a dorado','tienda'),('agent','Modifica tu interfaz para usar otra variante del encabezado','dem-studio'),('agent','Rediseña tu interfaz como un espacio de calma y añade una función de guardado','dem-studio')]
for (mode,question,proj),expected in zip(cases,['failed']*5+['waiting','failed'],strict=True):
    with tempfile.TemporaryDirectory() as h:
        env,root=init(h)
        mock(h)
        call(env,':new Tienda')
        call(env,':source')
        page=root/'tienda'/'index.html'
        page.write_text('<button>Comprar</button>')
        asked.clear()
        call(env,question,proj,mode)
        r=result(root,proj)
        assert asked and asked[0]['tarea']['cambio_solicitado'] and asked[0]['tarea']['destino']==proj
        assert r['status']==expected and r['version'] is None,(r,expected)
        assert page.read_text()=='<button>Comprar</button>' and not getlook(root).get('rules')
        assert not getlook(root).get('scene',{}).get('wallpaper')
        print('OK',mode,proj,expected,question)
        if expected=='waiting':
            asked.clear()
            call(env,':responder '+r['id']+' Prefiero el encabezado sencillo',proj,mode)
            assert asked and 'sencillo' in asked[0]['peticion'] and 'otra variante' in asked[0]['reanudacion']['pregunta']
            assert result(root,proj)['resume_id']==r['id']
            print('OK aclaración ligada al objetivo')
for withstatus in [False,True]:
    with tempfile.TemporaryDirectory() as h:
        env,root=init(h)
        mock(h)
        call(env,':new Tienda')
        page=root/'tienda'/'index.html'
        page.write_text('<p>Prueba de lectura 74238</p>')
        asked.clear()
        call(env,'Añade una leyenda a mi página','tienda')
        r=result(root,'tienda')
        assert r['status']=='failed' and r['steps'][0]['tool']=='read_file' and r['steps'][0]['state']=='done'
        page.write_text('<p>Lectura actual 2957</p>')
        if withstatus:call(env,':status','tienda')
        asked.clear()
        call(env,':continue','tienda')
        cur=result(root,'tienda')
        assert asked and '2957' in str(asked[0]['reanudacion']) and '74238' not in str(asked[0]['reanudacion'])
        assert cur['status']=='pending' and cur['resume_id']==r['id'],cur
        assert page.read_text()=='<p>Lectura actual 2957</p>'
        print('OK reanudación con lectura actualizada y aprobación pendiente',withstatus)
with tempfile.TemporaryDirectory() as h:
    env,root=init(h)
    mock(h)
    assert call(env,'Cambia los colores de la interfaz a azul y rojo')[0]==0
    before=getlook(root)
    asked.clear()
    rc,out,err=call(env,palette_prompt)
    r=result(root,'dem-studio')
    assert rc==0 and asked and r['status']=='done',(out,err,r)
    assert any(step['tool']=='ui_apply' and step['state']=='done' for step in r['steps']),r
    before['colors']['secondary']='#8B5CF6'
    assert getlook(root)==before
    assert r['ui_focus']=='palette',r
    print('OK sustitución relativa conserva el otro color, las demás superficies y el foco de paleta')
http.shutdown()
http.server_close()
with tempfile.TemporaryDirectory() as h:
    env,root=init(h)
    assert call(env,'Cambia los colores de la interfaz a rojo y azul')[0]==0
    before=getlook(root)
    replacement={'op':'replace_palette_color','from':'#F04454','to':'#8B5CF6','preserve':'#438CFF'}
    rc,out,err=call(env,':ui '+json.dumps(replacement))
    assert rc==0,(out,err)
    before['colors']['accent']='#8B5CF6'
    assert getlook(root)==before
    state=(root/'.studio-state.json').read_bytes()
    assert call(env,':ui '+json.dumps(replacement))[0]!=0
    assert (root/'.studio-state.json').read_bytes()==state
    print('OK sustitución de acento desde terminal y rechazo atómico de un origen obsoleto')
with tempfile.TemporaryDirectory() as h:
    env,root=init(h)
    call(env,':status')
    base=root/'principal'
    for n in range(750):
        (base/f'f{n:04}.js').write_text('function util(){}')
    late=base/'zreloj.js'
    late.write_text('function campanario(){}')
    def checkmap(q,num,count):
        rc,out,err=call(env,':mapa '+q)
        data=json.loads(out[out.index('{'):out.rindex('}')+1])
        assert rc==0 and data['indexados']==num and data['actualizados']==count,(data,err)
        assert data['entradas'][0]['ruta']=='zreloj.js' and q in str(data['entradas'][0]['simbolos'])
        print('OK',num,'archivos',count,'actualizados')
    checkmap('campanario',751,751)
    for n in range(750,2000):
        (base/f'f{n:04}.js').write_text('function util(){}')
    checkmap('campanario',2001,1250)
    late.write_text('function calendario(){}')
    checkmap('calendario',2001,1)
    checkmap('calendario',2001,0)
    assert 'zreloj.js' in call(env,':search calendario')[1]
