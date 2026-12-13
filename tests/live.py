"""Pruebas reales en dos pestañas, proveedor de pruebas local y workspace temporal."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import threading
from playwright.sync_api import sync_playwright, expect

BIN = os.getenv('DEM_TEST_BIN', 'target/debug/deus-ex-machina')
observations = []

class Model(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass
    def do_POST(self):
        query = json.loads(json.loads(self.rfile.read(int(self.headers['Content-Length'])))['prompt'])
        observations.append(query)
        steps = query['resultados_recientes']
        if 'marca en el núcleo' in query['peticion']:
            action = dict(tool='patch_file', path='src/main.rs', find='mod source;', replace='mod source; // Prueba local')
        elif 'marca en Studio' in query['peticion']:
            action = dict(tool='patch_file', path='studio.css', find='/* Control directo de la superficie activa */', replace='/* Interfaz de prueba */')
        elif not steps:
            action = dict(tool='ui_inspect', target='plus')
        else:
            action = dict(tool='ui_apply', changes=[
                dict(op='style', target='plus', css={'border-radius':'17px'}),
                dict(op='theme', accent='#40AAEF'), dict(op='navigate', page='memory')])
        plan = dict(goal='Control visual', actions=[action])
        data = json.dumps({'response':json.dumps(plan)}).encode()
        self.send_response(200)
        self.send_header('Content-Type', 'application/json')
        self.send_header('Content-Length', str(len(data)))
        self.end_headers()
        self.wfile.write(data)

def case(browser, engine, home, model):
    env = dict(os.environ, HOME=home, XDG_CONFIG_HOME=home+'/.config', DEM_WORKSPACE=home+'/work', NO_PROXY='127.0.0.1')
    for family in ['GEMINI','MIMO','DEEPSEEK','OPENAI']:
        env.pop(family+'_API_KEY', None)
    cfg=Path(home)/'.config/dem/config.toml'
    cfg.parent.mkdir(parents=True)
    cfg.write_text(f'[providers.local]\nenabled=true\nmodel="prueba"\nendpoint="http://127.0.0.1:{model.server_port}"\n')
    errors=[]
    def start():
        nonlocal proc,link
        proc=subprocess.Popen([BIN,'--serve','-w','0'],env=env,text=True,stdout=subprocess.PIPE)
        for _ in range(3):
            link=proc.stdout.readline().strip()
        assert link.startswith('http://127.0.0.1:')
    def new(w,h):
        p=browser.new_page(viewport={'width':w,'height':h},has_touch=w<1100,reduced_motion='reduce')
        p.set_default_timeout(6000)
        p.on('pageerror',lambda e:errors.append(str(e)))
        p.goto(link)
        expect(p.locator('#liveBadge')).to_contain_text('×')
        return p
    def capture(p,part):
        if path:=os.environ.get('DEM_TEST_SHOTS'):
            p.screenshot(path=f'{path}/{engine}-live-{part}.png')
    def check(p):
        assert p.evaluate("document.body.scrollWidth<=innerWidth+1 && ['livePanel','liveBody'].every(id=>{const n=document.getElementById(id);return n.scrollWidth<=n.clientWidth+1})")
    def cli(text):
        return subprocess.check_output([BIN,'-q',text],text=True,env=env,timeout=10)
    proc=link=None
    start()
    a=b=None
    try:
        a=new(390,844)
        b=new(1440,900)
        main=a.locator
        other=b.locator
        def panel(p=a):
            p.evaluate("DEM.panel()")
            expect(p.locator('#livePanel')).to_be_visible()
            check(p)
        def submit(text):
            expect(main("#send")).to_have_attribute("aria-label","Enviar tarea")
            main('#prompt').fill(text)
            main('#send').click()
        def accent(p,color):
            p.wait_for_function("c=>document.documentElement.style.getPropertyValue('--accent').toUpperCase()===c",arg=color)
        def open_studio(p):
            panel(p)
            p.locator('#liveBody .item').filter(has_text='Editar la interfaz').click()
            expect(p.locator('#fileList')).to_contain_text('live.js')
        def save(p,name,extra,replace=False):
            p.locator(f'#fileList button[title="{name}"]').click()
            expect(p.locator('#filename')).to_have_text(name)
            field=p.locator('#source')
            expect(field).to_be_editable()
            if replace:
                field.fill(extra)
            else:
                # Agregar una línea con el teclado evita pegar de nuevo el archivo completo.
                original=field.input_value()
                field.focus()
                field.evaluate("(n) => n.setSelectionRange(n.value.length,n.value.length)")
                p.keyboard.insert_text(extra)
                assert field.input_value()==original+extra, name
            p.locator('#saveFile').click()
            expect(p.locator('#fileState')).to_contain_text('Guardado')
            expect(p.locator('#source')).to_be_editable()
        def deploy(p,word):
            p.locator('#codeTools').click()
            expect(p.locator('#sheetBody')).to_contain_text(word)
            p.locator('#deployLive').click()
        assert main('#liveTabs,.palettes,[data-live]').count()==0
        for w,h in [(320,580),(844,390),(768,1024),(1024,768),(390,844)]:
            a.set_viewport_size({'width':w,'height':h})
            panel()
            capture(a,str(w))
            main('#liveClose').click()
        a.evaluate("DEM.ui.theme({accent:'#50E0C1'})")
        accent(b,'#50E0C1')
        capture(b,'pc')
        b.evaluate("DEM.ui.undo()")
        accent(a,'')
        b.evaluate("DEM.ui.redo()")
        accent(a,'#50E0C1')
        a.evaluate("DEM.pick()")
        main('#send').click()
        expect(main('#attachment')).to_contain_text('#send')
        main('#unpick').click();main('#prompt').fill('')
        a.evaluate("DEM.ui.style('send',{'border-radius':'15px','background-color':'#FFB010'})")
        capture(a,'elemento')
        expect(other('#send')).to_have_css('border-radius','15px')
        assert a.evaluate("DEM.ui.inspect('send').css['border-radius']")=='15px'
        a.evaluate("DEM.ui.apply([{op:'order',pages:['terminal','presence','code','preview','memory']},{op:'navigate',page:'terminal'},{op:'focus',target:'command'}])")
        expect(main('#terminal')).to_be_visible()
        expect(main('#command')).to_be_focused()
        expect(other('#presence')).to_be_visible()
        expect(other('#nav button').first).to_have_attribute('data-page','terminal')
        a.keyboard.press('Alt+2')
        expect(main('#presence')).to_be_visible()
        print('OK',engine,'temas, selector, sincronización, foco y funciones',flush=True)
        submit(':ui vista terminal')
        expect(main('#terminal')).to_be_visible()
        main('[data-page=presence]').click()
        expect(main('#history')).to_contain_text('Vista Terminal')
        submit('Inspecciona el botón y cambia mi Studio')
        expect(main('#memory')).to_be_visible(timeout=9000)
        accent(b,'#40AAEF')
        expect(other('#plus')).to_have_css('border-radius','17px')
        expect(other('#presence')).to_be_visible()
        main('[data-page=presence]').click()
        expect(main('#history')).to_contain_text('Vista Memoria')
        assert 'px' in observations[-1]['resultados_recientes'][0]['output']
        assert observations[-1]['studio_en_vivo']['pantalla']['ancho']==390
        cli(':ui titulo Hola desde Termux')
        main('#brand').click()
        expect(main('#welcome h1')).to_have_text('Hola desde Termux')
        main('#resumeChat').click()
        expect(main('#timeline')).to_be_visible()
        print('OK',engine,'chat, modelo simulado, medidas y CLI',flush=True)
        open_studio(a)
        open_studio(b)
        orig=a.evaluate('window.DEM.client')
        orig_b=b.evaluate('window.DEM.client')
        save(a,'studio.css','\n#brand{letter-spacing:3px}\n')
        deploy(a,'letter-spacing:3px')
        expect(other('#brand')).to_have_css('letter-spacing','3px')
        assert orig==a.evaluate('window.DEM.client')
        module='''export function mount({root,signal,ui}){
          const button=document.createElement('button');
          button.id="testExtension";
          button.textContent="Mis notas";
          button.addEventListener("click",()=>ui.navigate("memory"),{signal});
          root.append(button);
          document.addEventListener("dem:view",()=>{window.counter=(window.counter||0)+1},{signal});
        }'''
        save(a,'extension.js',module,True)
        assert other('#testExtension').count()==0
        with a.expect_response(lambda res: '/view/' in res.url and '/dem-studio/extension.js' in res.url,timeout=12000) as preview:
            main('[data-page=preview]').click()
        assert preview.value.ok
        expect(a.frame_locator('#frame').locator('#testExtension')).to_have_text('Mis notas',timeout=10000)
        main('[data-page=code]').click()
        deploy(a,'testExtension')
        expect(other('#testExtension')).to_have_count(1)
        assert orig==a.evaluate('window.DEM.client')
        assert orig_b==b.evaluate('window.DEM.client')
        other('[data-page=presence]').click()
        assert b.evaluate("DEM.ui.address(document.querySelector('#testExtension'))")=='node:testExtension'
        b.evaluate("DEM.pick()")
        other('#testExtension').click()
        expect(other('#attachment')).to_contain_text('#testExtension')
        other('#unpick').click();other('#prompt').fill('')
        b.evaluate("DEM.ui.style('node:testExtension',{'border-radius':'21px'})")
        expect(other('#testExtension')).to_have_css('border-radius','21px')
        other('#testExtension').click()
        expect(other('#memory')).to_be_visible()
        expect(main('#code')).to_be_visible()
        save(a,'extension.js',module.replace('Mis notas','Ir a notas'),True)
        deploy(a,'Ir a notas')
        expect(other('#testExtension')).to_have_text('Ir a notas')
        expect(other('#testExtension')).to_have_css('border-radius','21px')
        b.evaluate('window.counter=0')
        other('[data-page=presence]').click()
        b.wait_for_function('window.counter>0')
        assert b.evaluate('window.counter')==1
        other('[data-page=code]').click()
        print('OK',engine,'extensión en vivo, acciones y limpieza',flush=True)
        other('#source').fill('Mi borrador local')
        save(a,'studio.js','\ndocument.body.dataset.revisionTest="listo";\n')
        deploy(a,'revisionTest')
        expect(main('body')).to_have_attribute('data-revision-test','listo')
        expect(main('#filename')).to_have_text('studio.js')
        assert orig!=a.evaluate('window.DEM.client')
        expect(other('#liveToggle')).to_have_attribute('data-pending','true')
        assert orig_b==b.evaluate('window.DEM.client')
        expect(other('#source')).to_have_value('Mi borrador local')
        b.close()
        b=None
        panel()
        main('#liveBody .item').filter(has_text='Volver al código anterior').click()
        expect(main('#sheetBody')).to_contain_text('revisionTest')
        orig=a.evaluate('window.DEM.client')
        main('#deployLive').click()
        a.wait_for_function('client=>window.DEM && window.DEM.client!==client',arg=orig)
        expect(main('#code')).to_be_visible()
        assert a.locator('body').get_attribute('data-revision-test') is None
        print('OK',engine,'CSS en caliente, JS, borrador protegido y reversión',flush=True)
        main('[data-page=presence]').click()
        submit(':studio Pon una marca en Studio')
        expect(main('.review')).to_be_visible()
        expect(main('#history')).to_contain_text('Interfaz de prueba')
        main('.review button.primary').click()
        expect(main('.review')).to_have_count(0)
        submit(':improve Pon una marca en el núcleo')
        expect(main('#projectName')).to_have_text('DEM Core')
        expect(main('.review')).to_be_visible()
        expect(main('#history')).to_contain_text('Prueba local')
        main('.review button.primary').click()
        expect(main('#history')).to_contain_text('cargo test --locked')
        expect(main('.review')).to_contain_text('Revisión en Termux')
        main('.review button.secondary').click()
        expect(main('.review')).to_have_count(0)
        print('OK',engine,'edición de Studio y núcleo con revisión de pruebas',flush=True)
        a.close()
        a=None
        proc.terminate()
        proc.wait(timeout=5)
        start()
        a=new(390,844)
        accent(a,'#40AAEF')
        expect(a.locator('#send')).to_have_css('border-radius','15px')
        expect(a.locator('#brand')).to_have_css('letter-spacing','3px')
        expect(a.locator('#testExtension')).to_have_text('Ir a notas')
        assert not errors,errors
        print('OK',engine,'persistencia al reiniciar',flush=True)
    except Exception:
        print('Fallo',engine,errors,flush=True)
        if a and not a.is_closed():
            capture(a,'fallo')
        raise
    finally:
        if a: a.close()
        if b: b.close()
        proc.terminate()
        proc.wait(timeout=5)

if __name__=='__main__':
    model=ThreadingHTTPServer(('127.0.0.1',0),Model)
    threading.Thread(target=model.serve_forever,daemon=True).start()
    with sync_playwright() as driver:
        for name in sys.argv[1:] or ['chromium','firefox','webkit']:
            opts={}
            if name=='chromium' and os.getenv('DEM_CHROMIUM'):
                opts['executable_path']=os.environ['DEM_CHROMIUM']
            browser=getattr(driver,name).launch(**opts)
            with tempfile.TemporaryDirectory() as home:
                case(browser,name,home,model)
            browser.close()
    model.shutdown()
