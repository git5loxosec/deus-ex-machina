"""Ensayos de Studio v2 con un servidor determinista local y el navegador real."""
from pathlib import Path
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
import json,os,re,subprocess,sys,tempfile,threading
from playwright.sync_api import sync_playwright,expect

BIN=os.environ.get('DEM_TEST_BIN','target/debug/deus-ex-machina')
BROKEN='document.body.style.minWidth="1800px";'
FIX='document.body.dataset.studioRevision="verificada";'
MARK='// Studio carga esta función en cada pestaña al activar la versión.'
seen=[]
class Assistant(BaseHTTPRequestHandler):
    def log_message(self,*args): pass
    def do_POST(self):
        message=json.loads(json.loads(self.rfile.read(int(self.headers['Content-Length'])))['prompt'])
        seen.append(message)
        if not message.get('laboratorio'):
            action={'tool':'patch_file','path':'extension.js','find':MARK,'replace':MARK+'\n'+BROKEN}
        elif 'Cancelar' in message['peticion']:
            action={'tool':'run_shell','command':'echo Inesperado'}
        else:
            action={'tool':'patch_file','path':'extension.js','find':BROKEN,'replace':FIX}
        data=json.dumps({'response':json.dumps(dict(goal='Comprobar anchos',actions=[action]))}).encode()
        self.send_response(200)
        self.send_header('Content-Type','application/json')
        self.send_header('Content-Length',str(len(data)))
        self.end_headers()
        self.wfile.write(data)
def run(browser,engine,server):
    with tempfile.TemporaryDirectory() as h:
        env=dict(os.environ,HOME=h,XDG_CONFIG_HOME=h+'/cfg',DEM_WORKSPACE=h+'/work',NO_PROXY='127.0.0.1')
        for family in ['GEMINI','MIMO','DEEPSEEK','OPENAI']:env.pop(family+'_API_KEY',None)
        cfg=Path(h)/'cfg/dem/config.toml'
        cfg.parent.mkdir(parents=True)
        cfg.write_text(f'[providers.local]\nenabled=true\nmodel="prueba"\nendpoint="http://127.0.0.1:{server.server_port}"\n')
        app=subprocess.Popen([BIN,'--serve','-w','0'],env=env,stdout=subprocess.PIPE,text=True)
        p=browser.new_page(viewport={'width':390,'height':844},has_touch=True,reduced_motion='reduce')
        p.set_default_timeout(7000)
        errors=[]
        p.on('pageerror',lambda e:errors.append(str(e)))
        capture=lambda name:p.screenshot(path=os.environ['DEM_TEST_SHOTS']+'/'+engine+'-lab-'+name+'.png') if 'DEM_TEST_SHOTS' in os.environ else None
        q=p.locator
        def task(text):
            expect(q('#send')).to_have_attribute('aria-label','Enviar tarea')
            q('#prompt').fill(text)
            q('#send').click()
            expect(q('#labRun')).to_be_visible()
        try:
            for _ in range(3):url=app.stdout.readline().strip()
            p.goto(url)
            expect(q('#liveBadge')).to_contain_text('×')
            p.evaluate("""DEM.ui.apply([
              {op:'widget',id:'notas',place:'presence',title:'Mis notas',detail:'Abrir memoria',page:'memory'},
              {op:'widget',id:'repaso',place:'presence',title:'Retomar',detail:'Preparar resumen',prompt:'Resume el estado de este proyecto y los próximos pasos.'},
              {op:'style',target:'widget-notas',css:{'border-color':'#2DD4BF'}},
              {op:'navigate',page:'presence'}])""")
            expect(q('#widget-notas')).to_have_css('border-top-color','rgb(45, 212, 191)')
            expect(q('#widget-repaso')).to_be_visible()
            capture('panel')
            q('#widget-notas').click()
            expect(q('#memory')).to_be_visible()
            q('[data-page=presence]').click()
            q('#widget-repaso').click()
            expect(q('#prompt')).to_have_value(re.compile('Resume el estado'))
            q('#prompt').fill('Pendiente')
            q('#widget-repaso').click()
            expect(q('#prompt')).to_have_value('Pendiente')
            q('#prompt').fill('')
            p.reload()
            expect(q('#widget-repaso')).to_be_visible()
            p.evaluate("DEM.ui.removeWidget('repaso')")
            expect(q('#widget-repaso')).to_have_count(0)
            p.evaluate("DEM.ui.undo()")
            expect(q('#widget-repaso')).to_be_visible()
            p.evaluate("DEM.ui.undo()")
            expect(q('#widget-notas')).to_have_count(0)
            print('OK',engine,'tarjetas, conservación de mensajes y reversión',flush=True)
            p.evaluate("DEM.panel()")
            q('#labLaunch').click()
            expect(q('#labStatus')).to_contain_text('Correcto',timeout=9000)
            q('#fileList button[title="extension.js"]').click()
            expect(q('#filename')).to_have_text('extension.js')
            src=q('#source').input_value()
            file=Path(h)/'work/projects/dem-studio/extension.js'
            assert MARK in src
            q('#source').fill(src+'\n'+BROKEN)
            expect(q('#labStatus')).to_contain_text('Desbordamiento')
            assert file.read_text()==src
            q('#source').fill(src+'\n'+FIX)
            expect(q('#labStatus')).to_contain_text('Correcto')
            assert p.locator('body').get_attribute('data-studio-revision') is None
            q('#labTest').click()
            expect(q('#labStatus')).to_contain_text('1366 px ✓',timeout=15000)
            for width in [320,360,768,1366]:
                expect(q('#labStatus')).to_contain_text(f'{width} px ✓')
            for w,hgt in [(320,580),(390,844),(844,390),(768,1024),(1024,768),(1440,900)]:
                p.set_viewport_size({'width':w,'height':hgt})
                assert p.evaluate("document.body.scrollWidth<=innerWidth+1 && ['labPane','code','editSplit'].every(id=>{const n=document.getElementById(id);return n.scrollWidth<=n.clientWidth+1})"),(w,hgt)
                assert q('#labCanvas').bounding_box()['height']>40,(w,hgt)
                capture(str(w))
            p.set_viewport_size({'width':390,'height':844})
            q('#labExpand').click()
            expect(q('#labPane')).to_have_class(re.compile('labFull'))
            q('#labSize').select_option('768')
            expect(q('#labStatus')).to_contain_text('768 × 1024')
            q('#labZoom').click()
            expect(q('#labCanvas')).to_have_class('native')
            q('#labZoom').click()
            q('#labSize').select_option('360')
            expect(q('#labStatus')).to_contain_text('360 × 800')
            capture('ampliado')
            q('#labExpand').click()
            q('#source').fill(src)
            q('#labClose').click()
            q('[data-page=presence]').click()
            print('OK',engine,'vista previa sin guardar y cuatro medidas',flush=True)
            n=len(seen)
            task('Prueba con diagnóstico local')
            expect(q('#labRepair')).not_to_be_checked()
            q('#labRun').click()
            expect(q('.run').last).to_contain_text('El diagnóstico se quedó',timeout=16000)
            assert len(seen)==n+1 and file.read_text()==src
            task('Cancelar corrección fuera de ámbito')
            q('#labRepair').check()
            q('#labRun').click()
            expect(q('.run').last).to_contain_text('salió del ámbito',timeout=18000)
            assert file.read_text()==src
            print('OK',engine,'privacidad y rechazo de operaciones externas al ensayo',flush=True)
            task('Corrige en copia y comprueba la interfaz')
            q('#labRepair').check()
            capture('autorizar')
            q('#labRun').click()
            expect(q('.run').last).to_contain_text('Pruebas superadas en el intento 2',timeout=30000)
            assert 'Desbordamiento' in seen[-1]['resultados_recientes'][0]['output']
            assert file.read_text()==src
            capture('revisar')
            p.reload()
            expect(q('.review .primary')).to_have_text('Guardar versión')
            q('.review .primary').click()
            expect(q('.run').last).to_contain_text('Se guardó la versión comprobada')
            assert FIX in file.read_text() and BROKEN not in file.read_text()
            assert p.locator('body').get_attribute('data-studio-revision') is None
            q('.run').last.locator('.receipt button').first.click()
            expect(q('.labHealth')).to_contain_text('1366 px ✓',timeout=16000)
            q('#deployLive').click()
            expect(q('body')).to_have_attribute('data-studio-revision','verificada')
            assert not errors,errors
            print('OK',engine,'autocorrección, revisión persistente y activación',flush=True)
        except Exception:
            print(engine,errors,flush=True)
            capture('error')
            raise
        finally:
            p.close()
            app.terminate()
            app.wait(timeout=10)
if __name__=='__main__':
    server=ThreadingHTTPServer(('127.0.0.1',0),Assistant)
    threading.Thread(target=server.serve_forever,daemon=True).start()
    with sync_playwright() as driver:
        for name in sys.argv[1:] or ['chromium','firefox','webkit']:
            opts={'executable_path':os.environ['DEM_CHROMIUM']} if name=='chromium' and os.getenv('DEM_CHROMIUM') else {}
            browser=getattr(driver,name).launch(**opts)
            run(browser,name,server)
            browser.close()
    server.shutdown()
