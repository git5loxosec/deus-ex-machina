"""Controles creados con código mientras DEM se ejecuta. Usa datos temporales."""
from pathlib import Path
import json,os,sys,tempfile,subprocess,threading,secrets
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from playwright.sync_api import sync_playwright,expect
BIN=Path(os.environ.get('DEM_TEST_BIN','target/debug/deus-ex-machina')).resolve()
def exercise(driver,engine):
    opts={'executable_path':os.environ['DEM_CHROMIUM']} if engine=='chromium' and os.getenv('DEM_CHROMIUM') else {}
    with tempfile.TemporaryDirectory() as home:
        env=dict(os.environ,HOME=home,XDG_CONFIG_HOME=home+'/cfg',DEM_WORKSPACE=home+'/work',NO_PROXY='127.0.0.1')
        for key in ['GEMINI','MIMO','DEEPSEEK','OPENAI']:env.pop(key+'_API_KEY',None)
        folder=Path(home)/'work/projects/dem-studio'
        def start():
            proc=subprocess.Popen([BIN,'--serve','-w','0'],env=env,stdout=subprocess.PIPE,text=True)
            for _ in range(3):url=proc.stdout.readline().strip()
            return proc,url
        app,url=start()
        browser=getattr(driver,engine).launch(**opts)
        page=browser.new_page(viewport={'width':360,'height':800},has_touch=True)
        q=page.locator
        page.set_default_timeout(8500)
        errors=[]
        page.on('pageerror',lambda e:errors.append(str(e)))
        def shot(part):
            if os.getenv('DEM_TEST_SHOTS'):page.screenshot(path=os.environ['DEM_TEST_SHOTS']+'/'+engine+'-'+part+'.png')
        def say(text):
            expect(q('#send')).to_have_attribute('aria-label','Enviar tarea',timeout=15000)
            q('#prompt').fill(text)
            q('#send').click()
            expect(q('#prompt')).to_have_value('')
        def apply(text,ok=True):
            say(text)
            expect(q('#labActivate')).to_be_visible(timeout=15000)
            q('#labActivate').click()
            expect(q('.run').last).to_contain_text('activado tras superar' if ok else 'Falló el ensayo',timeout=36000)
            expect(q('#send')).to_have_attribute('aria-label','Enviar tarea',timeout=15000)
        def approve_from_terminal():
            expect(q('.review')).to_contain_text('Revisión en Termux')
            assert not q('.review button.primary').count()
            instructions=q('.review pre').inner_text().splitlines()
            project=instructions[0].removeprefix(':use ')
            assert project==page.evaluate("sessionStorage.getItem('dem.project') || 'principal'")
            ticket=instructions[-1].removeprefix(':approve ')
            result=subprocess.check_output([BIN,'--project',project,'-q',':approve '+ticket],env=env,text=True)
            assert 'exit=0' in result,result
            page.evaluate("sync(true)")
        def control(name):return q('[data-dem-module="'+name+'"]')
        server=None
        try:
            page.goto(url)
            expect(q('#liveBadge')).to_contain_text('×')
            assert q('[data-live],#liveTabs,#photoPick,.palettes').count()==0
            composer_y=q('.composer').bounding_box()['y']
            apply('Convierte tu interfaz de DEM Studio en 3D con Blender online. Si no está disponible, prepara una alternativa local con un cubo 3D en CSS o WebGL en un módulo. Deja el código para revisión.')
            cube=control('cubo-3d')
            expect(cube.locator('i')).to_have_count(6)
            assert cube.evaluate("el=>el.inert&&el.previousElementSibling.id==='universe'&&getComputedStyle(el).pointerEvents==='none'&&Number(getComputedStyle(el).zIndex)<0")
            assert cube.locator('.dem-crystal').evaluate("el=>getComputedStyle(el).transformStyle")=='preserve-3d'
            assert abs(q('.composer').bounding_box()['y']-composer_y)<2
            expect(q('#module-float > *')).to_have_count(0)
            for width,height in [(360,800),(768,1024),(1440,900),(320,480)]:
                page.set_viewport_size(dict(width=width,height=height))
                assert page.evaluate("""()=>['prompt','send','nav'].every(id=>{
                    const el=document.getElementById(id),b=el.getBoundingClientRect();
                    return (!b.width&&id==='nav')||el.contains(document.elementFromPoint(b.x+b.width/2,b.y+b.height/2));
                })""")
                expect(cube.locator('button,[tabindex]')).to_have_count(0)
                q('#prompt').fill('texto de prueba')
                expect(q('#prompt')).to_be_focused()
                q('#prompt').fill('')
            page.set_viewport_size(dict(width=360,height=800))
            page.evaluate("async()=>{const p=await api('/api/projects',{name:'Diseño'});await switchTo(p.project.id)}")
            expect(q('#welcome')).to_be_visible()
            for w,h in [(320,700),(768,1024),(1440,900),(360,800)]:
                page.set_viewport_size(dict(width=w,height=h))
                page.wait_for_function("w=>innerWidth===w",arg=w)
                assert page.evaluate("""()=>{
                    const orb=document.querySelector('#orb').getBoundingClientRect();
                    const cx=orb.x+orb.width/2, cy=orb.y+orb.height/2;
                    const radius=.4*Math.min(orb.width,orb.height);
                    return [...document.querySelectorAll('.dem-crystal i')].every(face=>{
                        const box=face.getBoundingClientRect();
                        const dx=Math.max(0,box.left-cx,cx-box.right), dy=Math.max(0,box.top-cy,cy-box.bottom);
                        return Math.hypot(dx,dy)>radius && box.right<=innerWidth;
                    });
                }"""), (w,h)
            shot('inicio')
            page.evaluate("()=>switchTo('principal')")
            apply(':quitar cubo-3d')
            expect(cube).to_have_count(0)
            apply('Agrega a tu interfaz de DEM Studio un cubo 3D en CSS debajo del campo de mensajes')
            face=cube.locator('span')
            expect(q('#module-float button')).to_have_count(1)
            before=face.evaluate('el=>el.style.transform')
            cube.locator('button').click()
            assert face.evaluate('el=>el.style.transform')!=before
            apply(':quitar cubo-3d')
            expect(cube).to_have_count(0)
            print('OK',engine,'fondo 3D sin interferencias y control solo por posición explícita',flush=True)
            assert not (folder/'modules/pulso.js').exists()
            page.evaluate('window.originalDocument = true;window.originalExtension=document.querySelector(`.extensionRoot`)')
            apply('Crea un botón «Pulso» antes de Enviar que cuente los toques')
            assert (folder/'modules/pulso.js').exists()
            assert page.evaluate('document.querySelector("#send").previousElementSibling.dataset.demModule==="pulso"')
            pulse=control('pulso').locator('button')
            pulse.click();pulse.click()
            expect(pulse).to_have_text('Pulso 2')
            assert page.evaluate("window.originalDocument")
            shot('pulso')
            apply('Mueve el botón «Pulso» a la derecha del logo')
            assert page.evaluate('document.querySelector("#brand").nextElementSibling.dataset.demModule==="pulso" && originalExtension && originalExtension.isConnected')
            pulse.click();expect(pulse).to_have_text('Pulso 3')
            apply('Crea un menú «Atajos» en la cabecera con Terminal y Memoria')
            menu=control('atajos')
            menu.locator(':scope > button').click()
            expect(menu.locator('dialog')).to_be_visible()
            shot('atajos')
            menu.get_by_text('Memoria',exact=True).click()
            expect(q('#memory')).to_be_visible()
            q('[data-page=presence]').click()
            for width,height in [(320,580),(390,844),(844,390),(768,1024),(1440,900)]:
                page.set_viewport_size({'width':width,'height':height})
                assert page.evaluate('document.body.scrollWidth<=innerWidth+2 && !DemRuntime.faults().length && !Missions.health().length'),(width,height)
            page.set_viewport_size({'width':390,'height':844})
            page.reload()
            expect(pulse).to_have_text('Pulso 3')
            apply('Quita el menú «Atajos»')
            expect(menu).to_have_count(0)
            assert not (folder/'modules/atajos.js').exists()
            print('OK',engine,'crear, pulsar, mover sin recarga, menú, persistencia, tamaños y retirada',flush=True)
            apply('Crea un botón «Ruta» en la terminal que ejecute «pwd»')
            q('[data-page=terminal]').click()
            control('ruta').get_by_text('Ruta',exact=True).click()
            expect(q('.review')).to_contain_text('pwd')
            approve_from_terminal()
            expect(q('.run').last).to_contain_text('exit=0')
            print('OK',engine,'acción en Terminal conectada a Bash con revisión',flush=True)
            bad={'name':'prueba','target':'#brand','placement':'after','code':"root.textContent='Error';",'test':"assert(false,'incompatible')"}
            apply(':modulo '+json.dumps(bad),False)
            assert not (folder/'modules/prueba.js').exists()
            expect(control('prueba')).to_have_count(0)
            expect(pulse).to_have_text('Pulso 3')
            apply(':editar modules/pulso.js "Pulso" + => "Tacto" +')
            expect(pulse).to_have_text('Tacto 3')
            pulse.click();expect(pulse).to_have_text('Tacto 4')
            assert '"Tacto"' in (folder/'modules/pulso.js').read_text()
            apply(':quitar pulso');expect(pulse).to_have_count(0)
            print('OK',engine,'rechazo de prueba fallida, edición de fuente y retirada en vivo',flush=True)
            say('Crea en tu terminal un comando «directorio» que ejecute «pwd»')
            expect(q('#projectName')).to_have_text('DEM Core')
            expect(q('.run').last).to_contain_text('commands/directorio.sh')
            q('.review button.primary').click()
            expect(q('.review')).to_have_count(0)
            apply('Crea un botón «Lugar» en tu interfaz junto al logo que ejecute mi comando «directorio»')
            control('lugar').get_by_text('Lugar',exact=True).click()
            expect(q('.review')).to_contain_text('pwd')
            approve_from_terminal()
            expect(q('.run').last).to_contain_text('exit=0')
            print('OK',engine,'crear comando y llamar a su última versión desde un nuevo botón',flush=True)
            # Segundo arranque, con proveedor simulado. El nombre, el color y el
            # comportamiento del menú proceden de su respuesta, fuera de la app.
            app.terminate();app.wait(timeout=6)
            calls=[]
            invalid_event=False
            ident='tinte-'+secrets.token_hex(3)
            shade='#'+secrets.token_hex(3)
            class Provider(BaseHTTPRequestHandler):
                def log_message(self,*a):pass
                def do_POST(self):
                    body=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                    calls.append(json.loads(body['prompt']))
                    code="""const menu=document.createElement('details');
menu.innerHTML='<summary>Matiz</summary><button type="button">Pintar</button><button type="button">Borrar</button>';
root.append(menu);
const [a,b]=menu.querySelectorAll('button');
a.onclick=()=>ui.style('send',{'background-color':'TINT'});
b.onclick=()=>ui.undo();""".replace('TINT',shade)
                    test="""root.querySelector('summary').click();
assert(root.querySelector('details').open,'No se abre');
root.querySelector('button').click();
assert(events.at(-1).type==='style','No envió el estilo');"""
                    acts=[dict(tool='read_file',path='index.html')] if len(calls)==1 else [dict(tool='studio_module',name=ident,checks=[dict(part=1,selector='summary',click=True,expect='open',value='true'),dict(part=2,selector='button:first-of-type',click=True,expect='event',value='style'),dict(part=2,selector='button:last-of-type',click=True,expect='event',value='undo')],target='#pinForm',placement='before',code=code,test=test,css=':host {display:block;padding:3px}')]
                    goal='Menú de matiz'
                    if calls[-1]['tarea']['interaccion_tipificada']=='theme_toggle':
                        goal='Alternar colores de Studio'
                        palette=dict(label='Tema',
                            light=dict(background='#F7F5EF',surface='#FFFDF6',text='#172133'),
                            dark=dict(background='#101722',surface='#192433',text='#F5F0E4'))
                        acts=[dict(tool='studio_module',name='tema-claro-oscuro',target='#send',
                                   placement='before',theme_toggle=palette)]
                    elif invalid_event:
                        goal='Alternar colores de Studio'
                        # El módulo pasa su propia prueba, pero emite una acción distinta de la declarada.
                        code="""const button=document.createElement('button');
button.textContent='Tema';
button.onclick=()=>ui.apply({op:'highlight',target:'send'});
root.append(button);"""
                        test="""const before=events.length;
root.querySelector('button').click();
assert(events.length===before+1,'El control no emitió una acción');"""
                        last_part = len(calls[-1]['objetivo']['partes'])
                        checks = [dict(part=i, selector='button', expect='count', value='1')
                                  for i in range(1, last_part)]
                        checks += [dict(part=last_part, selector='button', click=True, expect='event', value='theme')] * 2
                        acts=[dict(tool='studio_module',name='tema-claro-oscuro',target='#send',placement='before',
                                   code=code,test=test,checks=checks)]
                    data=json.dumps(dict(response=json.dumps(dict(goal=goal,answer='Propuesta',actions=acts)))).encode()
                    self.send_response(200);self.send_header('Content-Type','application/json')
                    self.send_header('Content-Length',str(len(data)));self.end_headers();self.wfile.write(data)
            server=ThreadingHTTPServer(('127.0.0.1',0),Provider)
            threading.Thread(target=server.serve_forever,daemon=True).start()
            cfg=Path(home)/'cfg/dem/config.toml'
            cfg.parent.mkdir(parents=True,exist_ok=True)
            cfg.write_text(f'[providers.local]\nenabled=true\nmodel="prueba"\nendpoint="http://127.0.0.1:{server.server_port}"\n')
            app,url=start()
            page.goto(url);expect(q('#liveBadge')).to_contain_text('×')
            expect(control('ruta')).to_have_count(1)
            page.evaluate('window.beforeMenu=true')
            apply('Crea en tu interfaz un menú «Matiz» justo antes del formulario de notas para cambiar el fondo de Enviar a '+shade+' y deshacer el cambio')
            assert len(calls)==2 and all(c['proyecto']['id']=='dem-studio' for c in calls),len(calls)
            assert '#pinForm' in calls[0]['studio_en_vivo']['pantalla']['selectores']
            assert shade in (folder/f'modules/{ident}.js').read_text()
            assert page.evaluate('window.beforeMenu && document.querySelector("#pinForm").previousElementSibling.dataset.demModule')==ident
            q('[data-page=memory]').click()
            bg="getComputedStyle(document.getElementById('send')).backgroundColor"
            q('[data-page=presence]').click()
            before=page.evaluate(bg)
            q('[data-page=memory]').click()
            control(ident).locator('summary').click()
            control(ident).get_by_text('Pintar',exact=True).click()
            rgb='rgb('+', '.join(str(int(shade[i:i+2],16)) for i in [1,3,5])+')'
            q('[data-page=presence]').click()
            expect(q('#send')).to_have_css('background-color',rgb)
            q('[data-page=memory]').click()
            control(ident).get_by_text('Borrar',exact=True).click()
            q('[data-page=presence]').click()
            expect(q('#send')).to_have_css('background-color',before)
            print('OK',engine,'menú programado por proveedor simulado, destino real, estilo y deshacer',flush=True)
            root=q('html')
            saved_accent=page.evaluate("getComputedStyle(document.documentElement).getPropertyValue('--accent').trim()")
            saved_wallpaper=q('#universe').get_attribute('data-wallpaper')
            before_case=len(calls)
            invalid_event=True
            apply('Crea un botón en tu interfaz justo antes de Enviar que aplique una paleta al tocarlo',False)
            invalid_event=False
            expect(q('.run').last).to_contain_text('se esperaba theme, se observó apply')
            expect(q('.run').last).to_contain_text('No se intentó una corrección automática')
            assert len(calls)==before_case+1
            assert not (folder/'modules/tema-claro-oscuro.js').exists()
            expect(control('tema-claro-oscuro')).to_have_count(0)
            apply('Crea un botón en tu interfaz justo antes de Enviar para alternar entre tema claro y oscuro')
            assert (folder/'modules/tema-claro-oscuro.js').exists()
            button=control('tema-claro-oscuro').get_by_role('button',name='Tema',exact=True)
            page.set_viewport_size({'width':360,'height':800})
            expect(button).to_be_visible()
            run_id=q('.run').last.get_attribute('data-task')
            for pressed,bg,color in [('true','rgb(247, 245, 239)','rgb(23, 33, 51)'),('false','rgb(16, 23, 34)','rgb(245, 240, 228)')]:
                button.click()
                expect(button).to_have_attribute('aria-pressed',pressed)
                expect(root).to_have_css('background-color',bg)
                expect(root).to_have_css('color',color)
                expect(q('#send')).to_be_visible()
                q('#send').click(trial=True)
                assert page.evaluate("document.documentElement.scrollWidth<=innerWidth+1")
                assert page.evaluate("getComputedStyle(document.documentElement).getPropertyValue('--accent').trim()")==saved_accent
                assert q('#universe').get_attribute('data-wallpaper')==saved_wallpaper
                assert q('.run').last.get_attribute('data-task')==run_id
            before_calls=len(calls)
            apply('Mueve el botón «Tema» a Ajustes')
            q('#settings').click()
            placed=q('#settings-modules [data-dem-module="tema-claro-oscuro"] button')
            expect(placed).to_be_visible()
            state=placed.get_attribute('aria-pressed')
            for step in range(2):
                placed.click()
                state='false' if state=='true' else 'true'
                expect(placed).to_have_attribute('aria-pressed',state)
                shot('ajustes-'+state)
            page.keyboard.press('Escape')
            apply('Mueve el botón «Tema» antes de Enviar')
            expect(button).to_be_visible()
            assert len(calls)==before_calls
            print('OK',engine,'tema generado: dos eventos, colores visibles y controles intactos',flush=True)
            assert not errors,errors
        except Exception:
            print(q('body').inner_text()[-1100:],errors,flush=True);shot('fallo');raise
        finally:
            browser.close();app.terminate();app.wait(timeout=6)
            if server:server.shutdown();server.server_close()
if __name__=='__main__':
    with sync_playwright() as driver:
        for engine in sys.argv[1:] or ['chromium','firefox','webkit']:exercise(driver,engine)
