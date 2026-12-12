"""Paginación, cambios desde otra sesión y respuesta explícita tras reiniciar."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile

from playwright.sync_api import sync_playwright, expect

BIN = Path(os.environ.get('DEM_TEST_BIN','target/debug/deus-ex-machina')).resolve()

def test(browser,engine):
    with tempfile.TemporaryDirectory() as tmp:
        env={k:v for k,v in os.environ.items() if k in ('PATH','LD_LIBRARY_PATH','LANG','TZ','TERM')}
        env.update(HOME=tmp,DEM_WORKSPACE=tmp+'/work',XDG_CONFIG_HOME=tmp+'/cfg')
        def cmd(q):
            return subprocess.run([BIN,'-q',q],capture_output=True,text=True,check=True,env=env,timeout=15).stdout
        def start():
            proc=subprocess.Popen([BIN,'--serve','-w','0'],stdout=subprocess.PIPE,text=True,env=env)
            for _ in range(3):
                link=proc.stdout.readline().strip()
            return proc,link
        initial='Hola dem, puedes cambiar los colores de la UI?'
        assert '[waiting]' in cmd(initial)
        for i in range(23):
            cmd(f'Recuerda que la colección incluye el elemento {i+1}')
        proc,url=start()
        p=browser.new_page(viewport={'width':320,'height':640},has_touch=True)
        p.set_default_timeout(10000)
        errors=[]
        p.on('pageerror',lambda exc:errors.append(str(exc)))
        q=p.locator
        try:
            p.goto(url)
            expect(q('#history .run')).to_have_count(12)
            expect(q('#older')).to_be_visible()
            p.evaluate("()=>{$('older').click();$('older').click()}")
            expect(q('#history .run')).to_have_count(24)
            expect(q('#older')).to_be_hidden()
            expect(q('#history .run').first).to_contain_text(initial)
            p.evaluate("()=>{window.primerTurno=document.querySelector('.run')}")
            cmd(':remember Anotación desde la terminal')
            p.evaluate('()=>sync()')
            expect(q('#history .run')).to_have_count(24)
            assert p.evaluate("primerTurno===document.querySelector('.run')")
            assert p.evaluate("new Set(runs.map(r=>r.id)).size===24")
            assert p.evaluate("pins[0].text==='Anotación desde la terminal'")
            cmd('Recuerda que la colección incluye el elemento 24')
            p.evaluate('()=>sync()')
            expect(q('#history .run')).to_have_count(25)
            expect(q('#older')).to_be_hidden()
            p.goto('about:blank')
            proc.terminate()
            proc.wait(6)
            proc,url=start()
            p.goto(url)
            expect(q('#liveBadge')).to_contain_text('×')
            q('#nav [data-page=memory]').tap()
            q('#journal>summary').tap()
            q('[data-section=decisions]').tap()
            expect(q('#journalRows .journalEntry')).to_have_count(10)
            q('#journalRows .older').tap()
            expect(q('#journalRows .journalEntry')).to_have_count(20)
            q('#journalRows .older').tap()
            expect(q('#journalRows .journalEntry')).to_have_count(24)
            assert p.evaluate("new Set([...document.querySelectorAll('.journalEntry b')].map(x=>x.textContent)).size===24")
            q('[data-section=open]').tap()
            expect(q('#journalRows .journalEntry')).to_have_count(1)
            q('#journalRows .journalEntry > button').tap()
            expect(q('#prompt')).to_be_visible()
            prefix=q('#prompt').input_value()
            assert prefix.startswith(':responder ')
            q('#prompt').fill(prefix+'Cian y violeta')
            q('#send').tap()
            expect(q('.run').last.locator('.identity')).to_contain_text('Aplicado en pantalla')
            assert p.evaluate("DemPalette.sample()")==['#00E5FF','#8B5CF6']
            q('#nav [data-page=memory]').tap()
            expect(q('#journalRows')).to_contain_text('No tienes tareas pendientes')
            assert p.evaluate("document.documentElement.scrollWidth<=innerWidth+1")
            assert not errors,errors
            print('OK',engine,'páginas sin duplicados, nota desde terminal, reinicio, aclaración y comprobación')
        finally:
            p.close()
            proc.terminate()
            proc.wait(6)

if __name__=='__main__':
    with sync_playwright() as pw:
        for engine in sys.argv[1:] or ['chromium','firefox','webkit']:
            opts={'executable_path':os.environ['DEM_CHROMIUM']} if engine=='chromium' and os.getenv('DEM_CHROMIUM') else {}
            b=getattr(pw,engine).launch(**opts)
            test(b,engine)
            b.close()
