"""Drive the real mobile Studio UI. Permit requests to this test's loopback server only."""
import json,os,sys,tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright,expect
from nx_studio21 import start,stop
exe,assets=(Path(s).resolve() for s in sys.argv[1:])
with tempfile.TemporaryDirectory() as tmp,sync_playwright() as pw:
    proc,base,key=start(exe,assets,tmp)
    try:
        errors=[];blocked=[]
        browser=pw.chromium.launch(executable_path=os.environ.get('DEM_CHROMIUM'),args=['--disable-background-networking'])
        page=browser.new_page(viewport={'width':390,'height':844},has_touch=True,is_mobile=True,reduced_motion='reduce')
        page.set_default_timeout(30000)
        def guard(route):
            if route.request.url.startswith(base+'/'):return route.continue_()
            blocked.append(route.request.resource_type);return route.abort()
        page.route('**/*',guard)
        page.on('pageerror',lambda e:errors.append(str(e)))
        page.goto(base+'/#key='+key+'&project=principal')
        node=page.locator
        expect(node('#modelStatus')).to_contain_text('Modo local',timeout=30000)
        assert '#' not in page.url
        def sheet():
            node('#plus').click()
            page.get_by_text('Comparar y traducir',exact=True).first.click()
            expect(node('#sheetTitle')).to_have_text('Comparar y traducir')
            assert page.evaluate("document.documentElement.scrollWidth<=innerWidth+1 && document.getElementById('sheet').scrollWidth<=document.getElementById('sheet').clientWidth+1")
        def click(label):page.get_by_role('button',name=label,exact=True).click()
        def history(text,question):
            article=node('#history .run').filter(has=node('.question').filter(has_text=question)).last
            expect(article.locator('.answer.done')).to_contain_text(text,timeout=155000)

        node('#prompt').fill('Borrador sin enviar')
        sheet()
        first=page.get_by_label('Primera frase',exact=True)
        second=page.get_by_label('Segunda frase',exact=True)
        click('Comparar')
        expect(node('#sheetBody [role=status]')).to_contain_text('Completa')
        first.fill('El niño duerme.');second.fill('El niño descansa.')
        click('Comparar')
        history('Comparación local en español e inglés','El niño duerme.')
        expect(node('#prompt')).to_have_value('Borrador sin enviar')
        print('PASS mobile selective + draft + required fields',flush=True)
        node('#prompt').fill('¿Significan lo mismo «La casa es roja.» y «La casa es roja.»?')
        node('#send').click()
        history('Sí, parecen expresar lo mismo.','¿Significan lo mismo')
        node('#prompt').fill('Compara «El teatro está en Madrid.» y «El teatro está en Lima.»')
        node('#send').click()
        history('diferencias en nombres','en Madrid.')
        print('PASS chat, direct and review',flush=True)
        page.set_viewport_size({'width':1280,'height':800})
        sheet()
        first.fill('La casa es roja.')
        click('Traducir la primera')
        history('red.','Traduce al inglés')
        page.reload()
        history('diferencias en nombres','en Madrid.')
        assert not blocked and not errors,(blocked,errors)
        print(json.dumps(dict(desktop=True,persistence=True,external=blocked,errors=errors)),flush=True)
        browser.close()
    finally:stop(proc)
