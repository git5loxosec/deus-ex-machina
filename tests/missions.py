"""Pruebas de aceptación de DEM v2 con el navegador y el ejecutable de entrega."""
from playwright.sync_api import sync_playwright,expect
from pathlib import Path
import tempfile,os,subprocess,sys
BIN=Path(os.getenv('DEM_TEST_BIN','target/debug/deus-ex-machina')).resolve()

def run(pw,engine):
    opts={'executable_path':os.environ['DEM_CHROMIUM']} if engine=='chromium' and os.getenv('DEM_CHROMIUM') else {}
    with tempfile.TemporaryDirectory() as home:
        env=dict(os.environ,HOME=home,XDG_CONFIG_HOME=home+'/cfg',DEM_WORKSPACE=home+'/work')
        for k in ('OPENAI','GEMINI','DEEPSEEK','MIMO'):env.pop(k+'_API_KEY',None)
        proc=subprocess.Popen([BIN,'--serve','-w','0'],env=env,stdout=subprocess.PIPE,text=True)
        browser=getattr(pw,engine).launch(**opts)
        p=browser.new_page(viewport={'width':390,'height':844},has_touch=True,reduced_motion='no-preference')
        p.set_default_timeout(7500)
        errors=[]
        p.on('pageerror',lambda e:errors.append(str(e)))
        q=p.locator
        def capture(name):
            path=os.getenv('DEM_TEST_SHOTS')
            if path:p.screenshot(path=f'{path}/{engine}-{name}.png')
        def idle():
            expect(q('#send')).to_have_attribute('aria-label','Enviar tarea',timeout=17000)
        def enter(s):
            idle();q('#prompt').fill(s);q('#send').click();expect(q('#prompt')).to_have_value('')
        def done():
            idle();expect(q('.run').last.locator('.answer.done')).to_be_visible()
        def activate():
            expect(q('#labActivate')).to_be_visible()
            q('#labActivate').click()
            expect(q('.run').last).to_contain_text('activado tras superar',timeout=30000)
            done()
        def missions():
            q('[data-page=memory]').click();q('#missionsOpen').click()
            expect(q('#newRoutine')).to_be_visible()
        try:
            for _ in range(3):url=proc.stdout.readline().strip()
            p.goto(url);expect(q('#liveBadge')).to_contain_text('×')
            enter('Pon un fondo de galaxia sin estrellas fugaces');done()
            expect(q('#universe')).to_have_attribute('data-wallpaper','cosmos')
            assert q('#universe').get_attribute('data-effect') in ['none',None,'']
            enter('Cambia el botón de enviar a turquesa');done()
            expect(q('#send')).to_have_css('background-color','rgb(45, 212, 191)')
            enter(':css cambio #send { background-color: #F04454; }')
            expect(q('.run').last).to_contain_text('usar código')
            activate()
            expect(q('#send')).to_have_css('background-color','rgb(240, 68, 84)')
            p.reload();expect(q('#send')).to_have_css('background-color','rgb(240, 68, 84)')
            print('OK',engine,'negación y conflicto de reglas resuelto',flush=True)
            enter('Pon una aurora sin partículas, añade un reloj dorado y conserva el botón')
            expect(q('#labActivate')).to_be_visible();capture('conjunto')
            expect(q('#universe')).to_have_attribute('data-wallpaper','cosmos')
            activate()
            expect(q('#universe')).to_have_attribute('data-wallpaper','aurora')
            expect(q('#dem-clock')).to_have_css('color','rgb(255, 195, 92)')
            expect(q('#send')).to_have_css('background-color','rgb(240, 68, 84)')
            q('#brand').click();capture('aurora')
            p.reload();expect(q('#dem-clock')).to_be_visible()
            expect(q('#universe')).to_have_attribute('data-wallpaper','aurora')
            enter(':css estrecho @media (max-width: 340px) { .composer { min-width: 370px; } }')
            q('#labActivate').click()
            expect(q('.run').last).to_contain_text('Falló el ensayo',timeout=25000)
            expect(q('.run').last).to_contain_text('320 px')
            assert 'DEM:estrecho' not in (Path(home)/'work/projects/dem-studio/studio.css').read_text()
            print('OK',engine,'misión compuesta, persistencia y bloqueo de desbordamiento a 320 px',flush=True)
            missions();q('#newRoutine').click()
            q('#routeName').fill('Lectura');q('#routeTask').fill('Pon un fondo de océano con estrellas')
            q('#routeEvent').select_option('landscape');capture('crear')
            q('#routeSave').click();expect(q('.missions')).to_contain_text('Lectura')
            expect(q('.missions')).to_contain_text('reloj')
            capture('misiones')
            for w,h in [(320,580),(390,844),(768,1024),(1440,900)]:
                p.set_viewport_size({'width':w,'height':h})
                assert p.evaluate("['sheetBody','sheet'].every(id=>{const n=document.getElementById(id);return n.scrollWidth<=n.clientWidth+1})")
            p.set_viewport_size({'width':390,'height':844})
            q('#close').click();q('[data-page=presence]').click()
            p.wait_for_timeout(800);p.set_viewport_size({'width':844,'height':390})
            expect(q('#universe')).to_have_attribute('data-wallpaper','ocean')
            p.set_viewport_size({'width':390,'height':844});p.wait_for_timeout(600)
            missions();q('.missions').get_by_text('Pausar',exact=True).click()
            expect(q('.missions')).to_contain_text('Pausada')
            q('#close').click();q('[data-page=presence]').click()
            enter(':ui deshacer');done()
            expect(q('#universe')).to_have_attribute('data-wallpaper','aurora')
            p.set_viewport_size({'width':844,'height':390});p.wait_for_timeout(950)
            expect(q('#universe')).to_have_attribute('data-wallpaper','aurora')
            p.reload();p.set_viewport_size({'width':390,'height':844})
            expect(q('#liveBadge')).to_contain_text('×')
            missions();expect(q('.missions')).to_contain_text('Pausada')
            assert not errors,errors
            print('OK',engine,'rutina por orientación, pausa, reversión y reinicio',flush=True)
            q('#close').click();q('[data-page=presence]').click()
            enter(':css fuerte body #send { background-color: #455566 !important; }')
            activate()
            expect(q('#send')).to_have_css('background-color','rgb(69, 85, 102)')
            enter('Cambia el botón de enviar a turquesa')
            idle();expect(q('.run').last).to_contain_text('Resultado parcial')
            enter(':css intento #send { background-color: #EA3344; }')
            q('#labActivate').click()
            expect(q('.run').last).to_contain_text('Falló el ensayo',timeout=25000)
            expect(q('.run').last).to_contain_text('No coincide background-color')
            assert 'DEM:intento' not in (Path(home)/'work/projects/dem-studio/studio.css').read_text()
            expect(q('#send')).to_have_css('background-color','rgb(69, 85, 102)')
            assert not errors,errors
            print('OK',engine,'detección de estilo eclipsado y conservación del código',flush=True)
        except Exception:
            print(q('body').inner_text()[-1150:],errors,flush=True);capture('error')
            raise
        finally:
            browser.close();proc.terminate();proc.wait(timeout=5)
if __name__=='__main__':
    with sync_playwright() as pw:
        for engine in sys.argv[1:] or ['chromium','firefox','webkit']:run(pw,engine)
