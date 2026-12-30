"""Pruebas funcionales de DEM. Ejecutar desde la raíz tras cargo build."""
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import traceback
from playwright.sync_api import sync_playwright, expect

BINARY = os.getenv('DEM_TEST_BIN', 'target/debug/deus-ex-machina')
SIZES = [(320, 580), (390, 844), (844, 390), (768, 1024), (1024, 768), (1440, 900)]
def case(browser, engine, w, h):
    with tempfile.TemporaryDirectory() as home:
        env = dict(os.environ, HOME=home, XDG_CONFIG_HOME=home+'/.config', DEM_WORKSPACE=home+'/workspace')
        for name in ['GEMINI_API_KEY','MIMO_API_KEY','DEEPSEEK_API_KEY','OPENAI_API_KEY']:
            env.pop(name, None)
        proc = subprocess.Popen([BINARY, '--serve', '-w', '0'], env=env, text=True, stdout=subprocess.PIPE)
        errors=[]
        try:
            for _ in range(3):
                link=proc.stdout.readline().strip()
            assert link.startswith('http://127.0.0.1:')
            page=browser.new_page(viewport={'width':w,'height':h},has_touch=w<1100,reduced_motion='reduce')
            page.set_default_timeout(4500)
            page.on('pageerror', lambda e:errors.append(str(e)))
            page.goto(link)
            it=page.locator
            expect(it('#modelStatus')).to_contain_text('Modo local')
            assert '#' not in page.url
            def capture(part):
                if path:=os.environ.get('DEM_TEST_SHOTS'):
                    page.screenshot(path=f'{path}/{engine}-{w}-{part}.png')
            def nav(name):
                it(f'nav [data-page="{name}"]').click()
                expect(it('#'+name)).to_be_visible()
                assert page.evaluate('document.body.scrollWidth <= innerWidth+1')
                assert it('#'+name).evaluate('e=>e.scrollWidth<=e.clientWidth+1'),name
            capture('home')
            nav('memory')
            it('#pin').fill('Turquesa en botones')
            it('#pinForm button').click()
            expect(it('#pins')).to_contain_text('Turquesa')
            nav('code')
            it('#createIndex').click()
            it('#sheet button.primary').click()
            expect(it('#source')).to_have_value(re.compile('Hola, mundo'))
            it('#source').fill('<!doctype html><html><head></head><body><h1 id="titulo">Uno</h1></body></html>')
            if w>=1100: page.keyboard.press('Control+s')
            else: it('#saveFile').click()
            expect(it('#fileState')).to_contain_text('Guardado')
            capture('code')
            nav('preview')
            it('#inspect').click()
            page.frame_locator('#frame').locator('#titulo').click()
            expect(it('#picked span')).to_have_text('#titulo')
            it('#askPicked').click()
            expect(it('#attachment')).to_contain_text('#titulo')
            it('#unpick').click()
            it('#prompt').fill(':files')
            it('#send').click()
            expect(it('#history')).to_contain_text('index.html')
            nav('terminal')
            it('#command').fill('printf DEM_E2E')
            it('#shellForm button').click()
            expect(it('.review')).to_be_visible()
            capture('review')
            page.reload()
            expect(it('.review')).to_be_visible()
            it('.review button.primary').click()
            expect(it('#history')).to_contain_text('exit=0')
            nav('terminal')
            expect(it('#console')).to_contain_text('DEM_E2E')
            nav('memory')
            expect(it('#pins')).to_contain_text('Turquesa')
            nav('code')
            it('#source').fill('<p>Dos</p>')
            it('#saveFile').click()
            expect(it('#fileState')).to_contain_text('Guardado')
            it('#version').select_option('1')
            expect(it('#source')).to_have_value(re.compile('Uno'))
            it('#restore').click()
            it('#sheetBody .danger').click()
            expect(it('#source')).to_be_editable()
            expect(it('#source')).to_have_value(re.compile('Uno'))
            it('#switch').click()
            it('#sheetBody input').fill('Trabajo')
            it('#sheetBody .primary').click()
            expect(it('#projectName')).to_have_text('Trabajo')
            nav('memory')
            expect(it('#pins')).to_be_empty()
            if w>=1100:
                page.keyboard.press('Alt+1')
                expect(it('#presence')).to_be_visible()
            if w in (390,768,1440):
                it('#settings').click()
                it('#sheetBody button').filter(has_text='Código de DEM').click()
                expect(it('#projectName')).to_have_text('DEM Core')
                expect(it('#fileList')).to_contain_text('src/main.rs')
                it('#settings').click()
                it('#sheetBody button').filter(has_text='Personalizar Studio').click()
                expect(it('#projectName')).to_have_text('DEM Studio')
                nav('preview')
                if engine == 'firefox':
                    frame = page.locator('#frame').element_handle().content_frame()
                    assert frame is not None
                    expect(frame.locator('#modelStatus')).to_contain_text('Borrador interactivo')
                else:
                    expect(page.frame_locator('#frame').locator('#modelStatus')).to_contain_text('Borrador interactivo')
            assert not errors,errors
            print('OK',engine,w,h,flush=True)
        except Exception:
            print('FAIL',engine,w,h,errors,flush=True)
            capture('failure')
            raise
        finally:
            page.close()
            proc.terminate()
            proc.wait(timeout=5)

if __name__=='__main__':
    failures=0
    with sync_playwright() as driver:
        for name in sys.argv[1:] or ['chromium','firefox','webkit']:
            opts={}
            if name=='chromium' and os.getenv('DEM_CHROMIUM'):
                opts['executable_path']=os.environ['DEM_CHROMIUM']
            b=getattr(driver,name).launch(**opts)
            for size in SIZES:
                try:
                    case(b,name,*size)
                except Exception:
                    failures+=1
                    traceback.print_exc()
                    if os.getenv('DEM_FAILFAST'): break
            b.close()
    sys.exit(int(failures>0))
