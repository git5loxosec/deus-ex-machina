"""Interacciones reales para el caso de los diez toques y la protección móvil."""
from pathlib import Path
import json,os,sys,tempfile,subprocess,sqlite3,threading
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from playwright.sync_api import sync_playwright,expect
BIN=Path(os.environ.get('DEM_TEST_BIN','target/debug/deus-ex-machina')).resolve()
def exercise(pw,engine):
    opts={'executable_path':os.environ['DEM_CHROMIUM']} if engine=='chromium' and os.getenv('DEM_CHROMIUM') else {}
    with tempfile.TemporaryDirectory() as tmp:
        env={k:v for k,v in os.environ.items() if k in ['PATH','LANG','LD_LIBRARY_PATH','TERM','TZ']}
        env.update(HOME=tmp,XDG_CONFIG_HOME=tmp+'/cfg',DEM_WORKSPACE=tmp+'/work',NO_PROXY='127.0.0.1')
        folder=Path(tmp)/'work/projects/dem-studio'
        calls=[]
        class Model(BaseHTTPRequestHandler):
            def log_message(self,*a):pass
            def do_POST(self):
                msg=json.loads(json.loads(self.rfile.read(int(self.headers['Content-Length'])))['prompt'])
                calls.append(msg)
                # Defecto intencional. Su propia prueba admite cualquier resultado.
                module=dict(tool='studio_module',name='lectura',target='#settings',placement='before',
                    code="root.innerHTML='<button>Leer</button>';",
                    test="assert(true,'OK');",checks=[dict(part=1,selector='button',expect='text',value='Leer')])
                if len(calls)>2:module['checks'].append(dict(part=2,selector='button',click=True,expect='event',value='notify'))
                steps=[dict(tool='read_file',path='index.html')] if len(calls)==1 else [dict(tool='read_file',path='index.html',start=2,lines=200)] if len(calls)==3 else [module]
                data=json.dumps(dict(response=json.dumps(dict(goal='Prueba',actions=steps,answer='Propuesta')))).encode()
                self.send_response(200);self.send_header('Content-Type','application/json')
                self.send_header('Content-Length',str(len(data)));self.end_headers();self.wfile.write(data)
        provider=ThreadingHTTPServer(('127.0.0.1',0),Model)
        threading.Thread(target=provider.serve_forever,daemon=True).start()
        cfg=Path(tmp)/'cfg/dem/config.toml'
        cfg.parent.mkdir(parents=True,exist_ok=True)
        cfg.write_text(f'[providers.local]\nenabled=true\nmodel="prueba"\nendpoint="http://127.0.0.1:{provider.server_port}"\n')
        app=subprocess.Popen([BIN,'--serve','-w','0','-m','agent'],env=env,text=True,stdout=subprocess.PIPE)
        for _ in range(3):url=app.stdout.readline().strip()
        browser=getattr(pw,engine).launch(**opts)
        page=browser.new_page(viewport={'width':360,'height':800},has_touch=True)
        page.set_default_timeout(11000)
        q=page.locator
        def last():
            with sqlite3.connect('file:'+str(folder/'.presence/memory.db')+'?mode=ro',uri=True) as db:
                return json.loads(db.execute('select data from runs order by seq desc limit 1').fetchone()[0])
        def send(text):
            expect(q('#send')).to_have_attribute('aria-label','Enviar tarea')
            q('#prompt').fill(text)
            q('#send').tap()
            expect(q('#labActivate')).to_be_visible(timeout=16000)
        def activate(success=True):
            q('#labActivate').tap()
            expect(q('.run').last).to_contain_text('activado tras superar' if success else 'Pausa de diagnóstico',timeout=35000)
            expect(q('#send')).to_have_attribute('aria-label','Enviar tarea',timeout=12000)
        try:
            page.goto(url);expect(q('#liveBadge')).to_contain_text('×')
            send('Crea un botón «Pulso» antes de Enviar que cuente los toques y al llegar a diez muestre «Meta alcanzada»')
            proposal=last()
            assert len(proposal['objective']['parts'])==2
            assert proposal['objective']['probes'][0]['number']==10
            expect(q('.run').last).to_contain_text('toque 10')
            activate()
            assert last()['status']=='done' and last()['objective']['observations']
            assert not calls
            button=q('[data-dem-module="pulso"] button')
            expect(button).to_have_text('Pulso 0')
            expect(q('#toast')).to_be_hidden(timeout=6500)
            for i in range(1,10):
                button.tap()
                expect(button).to_have_text('Pulso '+str(i))
                expect(q('#toast')).to_be_hidden()
            page.reload();expect(button).to_have_text('Pulso 9')
            button.tap()
            expect(button).to_have_text('Pulso 10')
            expect(q('#toast')).to_have_text('Meta alcanzada')
            expect(q('#toast')).to_be_visible()
            expect(q('#toast')).to_be_hidden(timeout=6500)
            button.tap();expect(button).to_have_text('Pulso 11')
            expect(q('#toast')).to_be_hidden()
            print('OK',engine,'nueve, recarga, diez con aviso y once sin repetir',flush=True)
            for w,h in [(320,580),(844,390),(768,1024),(1440,900),(390,844)]:
                page.set_viewport_size({'width':w,'height':h})
                assert page.evaluate('document.body.scrollWidth<=innerWidth+1 && !DemRuntime.faults().length && !Missions.health().length')
            send('Crea un botón «Lectura» en tu interfaz para calcular una media y al pulsarlo muestra un aviso')
            assert len(calls)==4 and 'Faltan condiciones' in calls[2]['ajuste']
            activate(False)
            failed=last()
            assert failed['status']=='failed' and failed['recovery']['paused'] and len(calls)==4,failed
            assert 'parte 2' in failed['steps'][-1]['output'],failed['steps'][-1]
            assert not (folder/'modules/lectura.js').exists()
            expect(button).to_have_text('Pulso 11')
            print('OK',engine,'el plan incompleto se rechaza y la prueba independiente impide activar un módulo incompleto',flush=True)
            q('#settings').tap();q('#sheetBody .item').filter(has_text='Proteger sesión').tap()
            q('#sheetBody .danger').tap()
            expect(q('h1').filter(has_text='Sesión protegida')).to_have_text('Sesión protegida',timeout=13000)
            page.reload();expect(q('h1').filter(has_text='Sesión protegida')).to_have_text('Sesión protegida')
            assert (folder/'modules/pulso.js').is_file()
            for w,h in [(320,580),(390,844),(768,1024),(1440,900)]:
                page.set_viewport_size({'width':w,'height':h})
                assert page.evaluate('document.body.scrollWidth<=innerWidth+1')
            print('OK',engine,'contención desde el móvil y conservación de fuentes',flush=True)
        except Exception:
            print(q('body').inner_text()[-850:],flush=True)
            raise
        finally:
            browser.close();app.terminate();app.wait(timeout=6)
            provider.shutdown();provider.server_close()
if __name__=='__main__':
    with sync_playwright() as driver:
        for engine in sys.argv[1:] or ['chromium','firefox','webkit']:exercise(driver,engine)
