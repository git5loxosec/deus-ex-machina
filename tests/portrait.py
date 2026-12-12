"""Prueba del autorretrato en el chat, su continuidad y la descarga PNG."""
from pathlib import Path
import os,sys,subprocess,sqlite3,tempfile,json,threading
from http.server import ThreadingHTTPServer,BaseHTTPRequestHandler
from playwright.sync_api import sync_playwright,expect
BIN=Path(os.environ.get('DEM_TEST_BIN','target/debug/deus-ex-machina')).resolve()
ASK='Puedes manifestarte en de forma virtual? Me refiero a mostrar una imagen de como te sientes que eres?'

def test(browser,engine):
    with tempfile.TemporaryDirectory() as tmp:
        env={k:v for k,v in os.environ.items() if k in ('PATH','LANG','LD_LIBRARY_PATH','TZ','TERM')}
        env.update(HOME=tmp,DEM_WORKSPACE=tmp+'/work',XDG_CONFIG_HOME=tmp+'/cfg')
        hits=[]
        class Model(BaseHTTPRequestHandler):
            def log_message(self,*a):pass
            def do_POST(self):
                data=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                inp=json.loads(data['prompt'])
                hits.append(inp)
                action=dict(tool='ui_apply',changes=[dict(op='scene',wallpaper='ocean')])
                packet=json.dumps(dict(response=json.dumps(dict(actions=[action],goal='Ambiente de lectura')))).encode()
                self.send_response(200)
                self.send_header('Content-Type','application/json')
                self.send_header('Content-Length',str(len(packet)))
                self.end_headers()
                self.wfile.write(packet)
        srv=ThreadingHTTPServer(('127.0.0.1',0),Model)
        threading.Thread(target=srv.serve_forever,daemon=True).start()
        cfg=Path(tmp)/'cfg/dem/config.toml'
        cfg.parent.mkdir(parents=True)
        cfg.write_text(f'[providers.local]\nenabled=true\nendpoint="http://127.0.0.1:{srv.server_port}"\nmodel="test"\n')
        def start():
            proc=subprocess.Popen([BIN,'--serve','-w','0'],env=env,text=True,stdout=subprocess.PIPE)
            for _ in range(3):link=proc.stdout.readline().strip()
            return proc,link
        app,url=start()
        pro=Path(tmp)/'work/projects/principal'
        web=pro/'index.html'
        web.write_text('<h1>Mis datos</h1>')
        def last():
            with sqlite3.connect('file:'+str(pro/'.presence/memory.db')+'?mode=ro',uri=True) as db:
                return json.loads(db.execute('SELECT data FROM runs ORDER BY seq DESC LIMIT 1').fetchone()[0])
        p=browser.new_page(viewport={'width':384,'height':686},has_touch=True)
        p.set_default_timeout(12500)
        errors=[]
        p.on('pageerror',lambda e:errors.append(str(e)))
        q=p.locator
        def ask(msg,status='done'):
            expect(q('#send')).to_have_attribute('aria-label','Enviar tarea')
            prev=q('.run').last.get_attribute('data-task') if q('.run').count() else None
            q('#prompt').fill(msg)
            q('#send').tap()
            expect(q('#prompt')).to_have_value('')
            if prev:expect(q('.run').last).not_to_have_attribute('data-task',prev)
            expect(q('.run').last.locator('.answer.'+status)).to_be_visible(timeout=12500)
            return last()
        def proof():
            img=q('.run').last.locator('.dem-portrait img')
            img.scroll_into_view_if_needed()
            expect(img).to_have_js_property('naturalWidth',1080,timeout=12000)
            assert img.evaluate('el=>el.src.length>100000 && el.src.startsWith("data:image/png")')
            assert p.evaluate('document.documentElement.scrollWidth<=innerWidth+1')
            assert web.read_text()=='<h1>Mis datos</h1>' and not (pro/'style.css').exists()
            return img.evaluate("e=>e.src.slice(8000,8150)")
        try:
            p.goto(url)
            expect(q('#liveBadge')).to_contain_text('×')
            r=ask(ASK)
            x=proof()
            assert r['rounds']==0 and r['portrait']['tone']=='cyan' and not r['steps']
            if os.getenv('DEM_TEST_SHOTS'):
                p.screenshot(path=os.environ['DEM_TEST_SHOTS']+'/'+engine+'-chat.png')
                q('.run').last.locator('.dem-portrait img').screenshot(path=os.environ['DEM_TEST_SHOTS']+'/'+engine+'-image.png')
            p.goto('about:blank')
            app.terminate()
            app.wait(7)
            app,url=start()
            p.goto(url)
            expect(q('#liveBadge')).to_contain_text('×')
            expect(q('.run')).to_have_count(1)
            assert x==proof()
            prev=r
            for msg in ['Eso me gustaría','Eso me gustaría','Ahora en dorado']:
                a=ask(msg)
                proof()
                assert a['resume_id']==prev['id'] and a['rounds']==0 and not a['steps']
                prev=a
            assert a['portrait']['tone']=='gold' and not hits
            q('.dem-portrait button').last.click()
            expect(q('#sheetBody img')).to_be_visible()
            q('#close').click()
            with p.expect_download(timeout=14000) as dl:q('.dem-portrait a').last.click()
            target=Path(tmp)/'retrato.png'
            dl.value.save_as(target)
            assert target.read_bytes().startswith(b'\x89PNG') and target.stat().st_size>60000
            for width in (320,768,1440):
                p.set_viewport_size(dict(width=width,height=800))
                proof()
            print('OK',engine,'imagen, reinicio, afirmaciones, variante, ampliación, PNG y tamaños')
            pending=ask('Quiero un ambiente de lectura envolvente','waiting')
            assert pending['need']=='destination' and len(hits)==1
            reply=ask('En este chat')
            assert reply['resume_id']==pending['id'] and hits[-1]['tarea']['puede_editar_studio']
            expect(q('#universe')).to_have_attribute('data-wallpaper','ocean')
            assert web.read_text()=='<h1>Mis datos</h1>' and not errors,errors
            print('OK',engine,'aclaración de destino y ejecución en el chat')
        finally:
            p.close()
            app.terminate()
            app.wait(6)
            srv.shutdown()
            srv.server_close()

if __name__=='__main__':
    with sync_playwright() as pw:
        for name in sys.argv[1:] or ['chromium','firefox','webkit']:
            opts={'executable_path':os.environ['DEM_CHROMIUM']} if name=='chromium' and os.getenv('DEM_CHROMIUM') else {}
            b=getattr(pw,name).launch(**opts)
            test(b,name)
            b.close()
