"""Studio offline. Temporary project only. Optional local visual model on loopback."""
import base64, http.client, json, os, subprocess, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright, expect

binary=Path(os.environ.get('DEM_TEST_BIN','target/debug/deus-ex-machina')).resolve()

def inspect_image(png):
    port=os.environ.get('DEM_VISION_PORT')
    if not port:
        return
    conn=http.client.HTTPConnection('127.0.0.1',int(port),timeout=45)
    data='data:image/png;base64,'+base64.b64encode(png).decode()
    prompt='Inspect the theme button crop. Return JSON with keys visible (boolean), clipped (boolean) and state (light or dark). Use its visible Spanish label.'
    payload={'model':os.environ.get('DEM_VISION_MODEL','local'),'stream':False,
             'response_format':{'type':'json_object'},
             'messages':[{'role':'user','content':[{'type':'text','text':prompt},
                                                    {'type':'image_url','image_url':{'url':data}}]}]}
    try:
        conn.request('POST','/v1/chat/completions',json.dumps(payload),{'Content-Type':'application/json'})
        response=conn.getresponse()
        assert response.status==200
        return json.loads(json.loads(response.read(65536))['choices'][0]['message']['content'])
    finally:
        conn.close()

with tempfile.TemporaryDirectory() as home, sync_playwright() as driver:
    env=dict(HOME=home,XDG_CONFIG_HOME=home+'/cfg',DEM_WORKSPACE=home+'/work',PATH=os.environ['PATH'])
    server=subprocess.Popen([binary,'--serve','-w','0'],env=env,stdout=subprocess.PIPE,text=True)
    try:
        for _ in range(3): url=server.stdout.readline().strip()
        browser=driver.chromium.launch(executable_path=os.getenv('DEM_CHROMIUM'))
        page=browser.new_page(viewport={'width':360,'height':800},has_touch=True)
        q=page.locator
        page.goto(url)
        expect(q('#liveBadge')).to_contain_text('×')
        page.wait_for_function("!document.getElementById('send').disabled")
        signals=page.evaluate("""()=>{
          const mask=document.createElement('div');
          mask.style.cssText='position:fixed;inset:0;z-index:2147483647;background:red';
          document.body.append(mask);
          const hidden=DemVision.blocked();mask.remove();
          const layer=document.getElementById('universe'),art=document.getElementById('wallArt');
          const copy=art.cloneNode(),old=layer.dataset.wallpaper,wasHidden=layer.hidden;
          art.replaceWith(copy);layer.hidden=false;layer.dataset.wallpaper='rainbow';
          copy.hidden=false;copy.dataset.ready='yes';
          const c=copy.getContext('2d');c.fillStyle='white';c.fillRect(0,0,copy.width/2,copy.height);
          const painted=DemVision.raster();
          layer.dataset.wallpaper='photo';
          const photo=DemVision.raster();
          copy.replaceWith(art);layer.hidden=wasHidden;layer.dataset.wallpaper=old;
          return [hidden,DemVision.blocked(),painted,photo];
        }""")
        assert signals==[['send','prompt'],[],{'painted':96,'range':0},None],signals
        print('OK control tapado, fondo sintético y exclusión de foto',flush=True)
        q('#prompt').fill('Crea un botón en tu interfaz dentro de Ajustes para alternar entre tema claro y oscuro')
        q('#send').click()
        expect(q('#labActivate')).to_be_visible(timeout=15000)
        q('#labActivate').click()
        expect(q('.run').last).to_contain_text('activado tras superar',timeout=36000)
        q('#settings').click()
        button=q('#settings-modules [data-dem-module="tema-claro-oscuro"] button')
        expect(button).to_be_visible()
        for width,height in [(320,580),(360,800),(768,1024),(1440,900)]:
            page.set_viewport_size({'width':width,'height':height})
            shots=[]
            state=button.get_attribute('aria-pressed')
            for _ in range(2):
                button.tap()
                state='false' if state=='true' else 'true'
                expect(button).to_have_attribute('aria-pressed',state)
                expect(button).to_contain_text('Tema claro' if state=='true' else 'Tema oscuro')
                assert button.evaluate('(b)=>b.scrollWidth<=b.clientWidth+1 && b.getBoundingClientRect().height>=44')
                png=button.screenshot(animations='disabled')
                ratios=button.evaluate("""b=>[b.querySelector('strong'),b.querySelector('small')].map(DemVision.contrast)""")
                assert all(value is not None and value>=4.5 for value in ratios),(state,ratios)
                if width==360:
                    print('Contraste del control',state,[round(v,2) for v in ratios],flush=True)
                shots.append(png)
                if width==360:
                    if os.getenv('DEM_TEST_CROP') and state=='true':
                        Path(os.environ['DEM_TEST_CROP']).write_bytes(png)
                    outcome=inspect_image(png)
                    if os.getenv('DEM_VISION_PORT'):
                        assert outcome['visible'] is True and outcome['clipped'] is False
                        assert outcome['state']==('light' if state=='true' else 'dark')
            assert shots[0]!=shots[1]
            print('OK sin proveedor',width,height,'dos estados y capturas distintas',flush=True)
        browser.close()
    except Exception:
        if 'page' in globals(): print(page.locator('body').inner_text()[-700:])
        raise
    finally:
        server.terminate()
        server.wait(timeout=10)
