"""Comprueba corrección de planes, selección de proyecto y edición desde una petición libre."""
import os,sys,json,tempfile,subprocess,threading
from pathlib import Path
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from playwright.sync_api import sync_playwright,expect
BIN=os.environ.get("DEM_TEST_BIN","target/debug/deus-ex-machina")
events=[]
class Replies(BaseHTTPRequestHandler):
    def log_message(self,*a):pass
    def do_POST(self):
        inp=json.loads(json.loads(self.rfile.read(int(self.headers["Content-Length"])))['prompt'])
        events.append(inp)
        idx=len(events)
        actions=[]
        answer="Ya está instalado"
        if idx==1:actions=[dict(tool='patch_file',path="extension.js",find="espera un error",replace="prueba")]
        if idx==2:actions=[dict(tool='read_file',path='extension.js')]
        if idx==3:
            match='// Studio carga esta función en cada pestaña al activar la versión.'
            actions=[dict(tool='patch_file',path="extension.js",find=match,replace=match+'\ndocument.body.dataset.ciclo="activo";')]
        if idx==4:actions=[dict(tool='ui_apply',changes=[dict(op='imposible')])]
        if idx==5:actions=[dict(tool='ui_inspect')]
        if idx==6:actions=[dict(tool='ui_apply',changes=[dict(op='scene',wallpaper='ocean',effect='network')])]
        data=json.dumps(dict(response=json.dumps(dict(goal='Prueba del editor',answer=answer,actions=actions)))).encode()
        self.send_response(200)
        self.send_header('Content-Type','application/json')
        self.send_header('Content-Length',str(len(data)))
        self.end_headers()
        self.wfile.write(data)
server=ThreadingHTTPServer(('127.0.0.1',0),Replies)
threading.Thread(target=server.serve_forever,daemon=True).start()
with tempfile.TemporaryDirectory() as h, sync_playwright() as play:
    cfg=Path(h)/'cfg/dem/config.toml'
    cfg.parent.mkdir(parents=True)
    cfg.write_text(f'[providers.local]\nenabled=true\nmodel="prueba"\nendpoint="http://127.0.0.1:{server.server_port}"\n')
    env=dict(os.environ,HOME=h,XDG_CONFIG_HOME=h+'/cfg',DEM_WORKSPACE=h+'/work',NO_PROXY='127.0.0.1')
    for family in ['GEMINI','MIMO','DEEPSEEK','OPENAI']:env.pop(family+'_API_KEY',None)
    app=subprocess.Popen([BIN,'--serve','-w','0'],env=env,text=True,stdout=subprocess.PIPE)
    try:
        engine=sys.argv[1] if len(sys.argv)>1 else 'chromium'
        opts={'executable_path':os.environ['DEM_CHROMIUM']} if engine=='chromium' and os.getenv('DEM_CHROMIUM') else {}
        browser=getattr(play,engine).launch(**opts)
        p=browser.new_page(viewport={'width':390,'height':844},has_touch=True)
        for _ in range(3):url=app.stdout.readline().strip()
        p.goto(url)
        q=p.locator
        expect(q('#liveBadge')).to_contain_text('×')
        def task(text):
            expect(q('#send')).to_have_attribute('aria-label','Enviar tarea')
            q('#prompt').fill(text)
            q('#send').click()
        task('Modifica el código de tu web UI y añade un indicador para el ciclo de edición')
        expect(q('#projectName')).to_have_text('Principal')
        expect(q('#labActivate')).to_be_visible(timeout=13000)
        assert len(events)==3 and all(e['proyecto']['id']=='dem-studio' for e in events)
        assert events[1]['diagnostico_recuperacion']['inspection_required']
        assert 'export function mount' in events[2]['resultados_recientes'][0]['output']
        assert any(e['ruta']=='extension.js' for e in events[0]['mapa']['entradas'])
        assert 'anclaje' in events[1]['ajuste']
        assert not Path(h+'/work/projects/principal/extension.js').exists()
        q('#labActivate').click()
        expect(q('body')).to_have_attribute('data-ciclo','activo',timeout=22000)
        expect(q('#send')).to_have_attribute('aria-label','Enviar tarea',timeout=10000)
        task('Rediseña tu interfaz como un espacio de calma')
        expect(q('#universe')).to_have_attribute('data-effect','network',timeout=15000)
        assert len(events)==6 and events[4]['diagnostico_recuperacion']['inspection_required']
        print('OK',engine,'destino, mapa, respuesta sin cambios, lectura, parche corregido, activación y reparación de JSON',flush=True)
        browser.close()
    finally:
        app.terminate()
        app.wait(timeout=5)
server.shutdown()
