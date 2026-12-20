"""Flujo de chat sin proveedor, cambios visuales y ediciones reales de Studio."""
import os,subprocess,sys,tempfile,base64
from pathlib import Path
from playwright.sync_api import sync_playwright,expect

BIN=os.environ.get('DEM_TEST_BIN','target/debug/deus-ex-machina')

def run(browser,engine):
    with tempfile.TemporaryDirectory() as h:
        env=dict(os.environ,HOME=h,XDG_CONFIG_HOME=h+'/cfg',DEM_WORKSPACE=h+'/work')
        for family in ['GEMINI','MIMO','DEEPSEEK','OPENAI']:env.pop(family+'_API_KEY',None)
        def start():
            app=subprocess.Popen([BIN,'--serve','-w','0'],env=env,stdout=subprocess.PIPE,text=True)
            for _ in range(3):link=app.stdout.readline().strip()
            return app,link
        app,url=start()
        p=browser.new_page(viewport={'width':390,'height':844},has_touch=True,reduced_motion='no-preference')
        p.set_default_timeout(9000)
        errors=[]
        p.on('pageerror',lambda e:errors.append(str(e)))
        capture=lambda name:p.screenshot(path=os.environ['DEM_TEST_SHOTS']+'/'+engine+'-uni-'+name+'.png') if 'DEM_TEST_SHOTS' in os.environ else None
        q=p.locator
        last_sent=None
        last_run=q('.run').last
        send=q('#send[aria-label="Enviar tarea"]:enabled')
        def task(text,chat_run=True):
            nonlocal last_sent
            # Wait on one live actionable locator. The same button can stop or
            # review a task; its earlier label alone does not make it a send.
            before=last_run.get_attribute('data-task') if last_run.count() else None
            q('#prompt').fill(text)
            send.click(timeout=12000)
            expect(q('#prompt')).to_have_value('')
            if chat_run:
                expect(last_run.locator('.question')).to_have_text(text,timeout=12000)
                if before:
                    expect(last_run).not_to_have_attribute('data-task',before,timeout=12000)
                last_sent=last_run.get_attribute('data-task')
            else:
                last_sent=None
        def done():
            if last_sent:
                expect(last_run).to_have_attribute('data-task',last_sent)
            expect(last_run.locator('.answer.done')).to_be_visible(timeout=16000)
            expect(send).to_be_visible(timeout=16000)
        def activate():
            expect(q('#labActivate')).to_be_visible()
            q('#labActivate').click()
            expect(q('.run').last).to_contain_text('activado tras superar',timeout=20000)
            done()
        try:
            p.goto(url)
            expect(q('#liveBadge')).to_contain_text('×')
            task('Pon un wallpaper de galaxia con estrellas fugaces en tu interfaz')
            done()
            expect(q('#universe')).to_have_attribute('data-wallpaper','cosmos')
            expect(q('#universe')).to_have_attribute('data-effect','meteors')
            assert p.evaluate("wallArt.getContext('2d').getImageData(15,15,1,1).data[3]===255")
            a=p.evaluate("wallMotion.toDataURL()")
            p.wait_for_function("s=>wallMotion.toDataURL()!==s",arg=a)
            q('#brand').click()
            capture('inicio')
            assert q('#liveTabs,[data-scene],#photoPick').count()==0
            task('Pon un fondo de aurora con estrellas')
            done()
            expect(q('#universe')).to_have_attribute('data-wallpaper','aurora')
            expect(q('#universe')).to_have_attribute('data-effect','stars')
            for w,hgt in [(320,580),(390,844),(844,390),(768,1024),(1024,768),(1440,900)]:
                p.set_viewport_size({'width':w,'height':hgt})
                assert p.evaluate("!Missions.health().length && document.body.scrollWidth<=innerWidth+1"),(w,hgt)
                if w in (320,768,1440):capture(str(w))
            p.set_viewport_size({'width':390,'height':844})
            task(':ui deshacer')
            done()
            expect(q('#universe')).to_have_attribute('data-wallpaper','cosmos')
            task('Cambia el botón de enviar a turquesa y dale efecto de pulso')
            done()
            expect(q('#send')).to_have_css('background-color','rgb(45, 212, 191)')
            expect(q('#send')).to_have_css('animation-name','demPulse')
            task('Ahora en dorado')
            done()
            expect(q('#send')).to_have_css('background-color','rgb(255, 195, 92)')
            task('Oculta tu esfera')
            done()
            q('#brand').click()
            expect(q('#field')).not_to_be_visible()
            task(':ui deshacer')
            done()
            q('#brand').click()
            expect(q('#field')).to_be_visible()
            task('Cambia el título a «Universo de pruebas»')
            done()
            q('#brand').click()
            expect(q('#welcome h1')).to_have_text('Universo de pruebas')
            print('OK',engine,'fondo, movimiento, instrucciones, estilos, deshacer, título y seis tamaños',flush=True)
            task('Usa una foto de mi galería como fondo de pantalla',chat_run=False)
            expect(q('#photoFile')).to_be_visible()
            data=p.evaluate("""()=>{const c=document.createElement('canvas');c.width=260;c.height=380;const g=c.getContext('2d');g.fillStyle='#248561';g.fillRect(0,0,260,380);return c.toDataURL().split(',')[1]}""")
            q('#photoFile').set_input_files({'name':'foto.png','mimeType':'image/png','buffer':base64.b64decode(data)})
            expect(q('#sheet')).not_to_be_visible()
            expect(q('#universe')).to_have_attribute('data-wallpaper','photo')
            p.reload()
            expect(q('#universe')).to_have_attribute('data-wallpaper','photo')
            assert p.evaluate("wallArt.getContext('2d').getImageData(15,15,1,1).data[1]>118")
            look=Path(h+'/work/projects/.studio-state.json').read_text()
            assert 'data:image' not in look
            task('Quita el fondo y los efectos')
            done()
            expect(q('#universe')).to_be_hidden()
            task(':ui deshacer')
            done()
            expect(q('#universe')).to_have_attribute('data-wallpaper','photo')
            print('OK',engine,'imagen privada, recarga y recuperación',flush=True)
            task('Pon un fondo de aurora con partículas y cambia el botón de enviar a turquesa')
            done()
            expect(q('#universe')).to_have_attribute('data-wallpaper','aurora')
            expect(q('#universe')).to_have_attribute('data-effect','particles')
            expect(q('#send')).to_have_css('background-color','rgb(45, 212, 191)')
            task('Pon un fondo de aurora con partículas')
            done()
            task('Añade un reloj digital a tu interfaz')
            expect(q('#projectName')).to_have_text('DEM Studio')
            expect(q('#toast')).to_be_hidden(timeout=6000)
            capture('aprobar')
            await_file=Path(h+'/work/projects/dem-studio/extension.js')
            assert 'dem-clock' not in await_file.read_text()
            activate()
            expect(q('#dem-clock')).to_be_visible()
            assert 'dem-clock' in await_file.read_text()
            capture('reloj')
            task('Cambia el reloj a dorado')
            activate()
            expect(q('#dem-clock')).to_have_css('color','rgb(255, 195, 92)')
            expect(q('#dem-clock')).to_have_count(1)
            task('Elimina el reloj de tu interfaz')
            activate()
            expect(q('#dem-clock')).to_have_count(0)
            assert 'dem-clock' not in await_file.read_text()
            print('OK',engine,'inserción, modificación y retirada de JS en vivo',flush=True)
            css=await_file.with_name('studio.css')
            task(':css borde #brand { border-bottom: 3px solid #21ffbb; }')
            activate()
            expect(q('#brand')).to_have_css('border-bottom-width','3px')
            task(':editar studio.css 3px solid #21ffbb => 5px solid #21ffbb')
            activate()
            expect(q('#brand')).to_have_css('border-bottom-width','5px')
            task(':quitar borde')
            activate()
            assert 'DEM:borde' not in css.read_text()
            expect(q('#brand')).to_have_css('border-bottom-width','0px')
            before=css.read_text()
            task(':css fallo body { min-width: 1800px }')
            q('#labActivate').click()
            expect(q('.run').last).to_contain_text('Falló el ensayo',timeout=20000)
            assert before==css.read_text()
            print('OK',engine,'alta, edición y retirada de CSS, bloqueo de versión rota',flush=True)
            task(':html aviso <div id="localNote">Capa local</div>')
            expect(q('#labActivate')).to_be_visible()
            q('#labActivate').click()
            expect(q('#localNote')).to_have_text('Capa local',timeout=20000)
            p.goto('about:blank')
            app.terminate()
            app.wait(timeout=5)
            app,url=start()
            p.goto(url)
            expect(q('#localNote')).to_have_text('Capa local')
            expect(q('#universe')).to_have_attribute('data-wallpaper','aurora')
            task(':quitar aviso')
            expect(q('#labActivate')).to_be_visible()
            q('#labActivate').click()
            expect(q('#localNote')).to_have_count(0,timeout=20000)
            assert 'localNote' not in await_file.with_name('index.html').read_text()
            assert not errors,errors
            print('OK',engine,'HTML, recarga y reinicio del servidor',flush=True)
        except Exception:
            capture('error')
            print('Fallo',engine,errors,flush=True)
            print(q('body').inner_text()[-760:],flush=True)
            raise
        finally:
            p.close()
            app.terminate()
            app.wait(timeout=5)

def workspace_creation(browser, engine):
    """An explicit page from Studio must use the local project without a model."""
    import sqlite3
    with tempfile.TemporaryDirectory() as h:
        env={k:os.environ[k] for k in ('PATH','LANG','LD_LIBRARY_PATH') if k in os.environ}
        env.update(HOME=h,XDG_CONFIG_HOME=h+'/cfg',DEM_WORKSPACE=h+'/work')
        app=subprocess.Popen([BIN,'--serve','-w','0'],env=env,stdout=subprocess.PIPE,text=True)
        p=browser.new_page(viewport={'width':390,'height':844},has_touch=True)
        try:
            for _ in range(3):
                link=app.stdout.readline().strip()
            p.goto(link)
            q=p.locator
            expect(q('#modelStatus')).to_contain_text('Modo local')
            prompt='Crea una página con el título «Cuaderno del faro» y el contenido «¿Dónde están las notas? arena148; en el proyecto Faro.»'
            q('#prompt').fill(prompt)
            q('#send[aria-label="Enviar tarea"]:enabled').click()
            expect(q('.run').last.locator('.question')).to_have_text(prompt)
            expect(q('.run').last.locator('.answer.done')).to_contain_text('guardada y comprobada')
            expect(q('#prompt')).to_have_value('')
            path=Path(h)/'work/projects/principal/.presence/memory.db'
            with sqlite3.connect(f'file:{path}?mode=ro',uri=True) as db:
                assert db.execute('SELECT title,body,revision FROM workspace_pages').fetchall()==[('Cuaderno del faro','¿Dónde están las notas? arena148; en el proyecto Faro.',1)]
            print('OK',engine,'creación explícita local desde el chat, sin proveedor',flush=True)
            commands = [
                ('Recuerda que el número de la ficha de traslado Coral es 6387.', 'Anoté tu decisión'),
                ('¿Cuál era el número de la ficha de traslado Coral que guardaste?', '6387'),
            ]
            for line, expected in commands:
                q('#prompt').fill(line)
                q('#send[aria-label="Enviar tarea"]:enabled').click()
                expect(q('.run').last.locator('.question')).to_have_text(line)
                expect(q('.run').last.locator('.answer.done')).to_contain_text(expected)
            print('OK',engine,'consulta explícita de memoria desde el chat, sin proveedor',flush=True)
        finally:
            p.close()
            app.terminate()
            app.wait(timeout=6)


if __name__=='__main__':
    with sync_playwright() as driver:
        for name in sys.argv[1:] or ['chromium','firefox','webkit']:
            opts={'executable_path':os.environ['DEM_CHROMIUM']} if name=='chromium' and os.getenv('DEM_CHROMIUM') else {}
            browser=getattr(driver,name).launch(**opts)
            workspace_creation(browser,name)
            run(browser,name)
            browser.close()
