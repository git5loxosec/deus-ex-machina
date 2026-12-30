"""Conversación reproducida con un proveedor centinela y un proyecto de prueba."""
from pathlib import Path
import os,sys,subprocess,sqlite3,tempfile,json,threading
from http.server import ThreadingHTTPServer,BaseHTTPRequestHandler
from playwright.sync_api import sync_playwright,expect
BIN=Path(os.environ.get('DEM_TEST_BIN','target/debug/deus-ex-machina')).resolve()
wall='Puedes agregar un wallpaper al fondo?'
glass='Por favor remueve el efecto glass que cubre el wallpaper'
detail='Necesito que quites el efecto glass del chat, esta cubriendo el wallpaper'
context='Necesito que entiendas que tu tienes el control absoluto de tu entorno, cada pieza de codigo, cada elemento'

def run(browser,engine):
    with tempfile.TemporaryDirectory() as tmp:
        env={k:v for k,v in os.environ.items() if k in ('PATH','LANG','LD_LIBRARY_PATH','TZ','TERM')}
        env.update(HOME=tmp,DEM_WORKSPACE=tmp+'/work',XDG_CONFIG_HOME=tmp+'/cfg')
        hits=[]
        class Model(BaseHTTPRequestHandler):
            def log_message(self,*args):pass
            def do_POST(self):
                data=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                inp=json.loads(data['prompt'])
                hits.append(inp)
                if 'mi página' not in inp['peticion']:
                    self.send_error(503)
                    return
                if 'Explica' in inp['peticion'] or inp['tarea']['ronda']>=4:
                    action=dict(tool='patch_file',path='style.css',find='color:teal',replace='color:teal;background:navy')
                elif inp['tarea']['ronda']==3:action=dict(tool='search',text='color:teal')
                else:action=dict(tool='read_file',path='style.css')
                packet=json.dumps(dict(response=json.dumps(dict(actions=[action],goal='Comprobar página',answer='Revisar cambio')))).encode()
                self.send_response(200)
                self.send_header('Content-Type','application/json')
                self.send_header('Content-Length',str(len(packet)))
                self.end_headers()
                self.wfile.write(packet)
        srv=ThreadingHTTPServer(('127.0.0.1',0),Model)
        threading.Thread(target=srv.serve_forever,daemon=True).start()
        file=Path(tmp)/'cfg/dem/config.toml'
        file.parent.mkdir(parents=True)
        file.write_text(f'[providers.local]\nenabled=true\nendpoint="http://127.0.0.1:{srv.server_port}"\nmodel="test"\n')
        def start():
            server=subprocess.Popen([BIN,'--serve','-w','0'],env=env,text=True,stdout=subprocess.PIPE)
            for _ in range(3):link=server.stdout.readline().strip()
            return server,link
        app,url=start()
        pro=Path(tmp)/'work/projects/principal'
        (pro/'index.html').write_text('<main>Mi página</main>')
        (pro/'style.css').write_text('body{color:teal}')
        def files():return {f.name:f.read_bytes() for f in pro.iterdir() if f.suffix in ['.css','.html','.js']}
        def latest():
            with sqlite3.connect('file:'+str(pro/'.presence/memory.db')+'?mode=ro',uri=True) as db:
                return json.loads(db.execute('SELECT data FROM runs ORDER BY seq DESC LIMIT 1').fetchone()[0])
        def state():return json.loads((pro.parent/'.studio-state.json').read_text())
        src=files()
        p=browser.new_page(viewport={'width':384,'height':686},has_touch=True)
        p.set_default_timeout(8500)
        q=p.locator
        errors=[]
        p.on('pageerror',lambda err:errors.append(str(err)))
        def ask(msg,status='done'):
            expect(q('#send')).to_have_attribute('aria-label','Enviar tarea')
            prev=q('.run').last.get_attribute('data-task') if q('.run').count() else None
            q('#prompt').fill(msg)
            q('#send').tap()
            expect(q('#prompt')).to_have_value('')
            if prev:expect(q('.run').last).not_to_have_attribute('data-task',prev)
            expect(q('#send')).to_have_attribute('aria-label','Enviar tarea')
            expect(q('.run').last.locator('.answer.'+status)).to_be_visible(timeout=9000)
            r=latest()
            assert r['id']==q('.run').last.get_attribute('data-task') and r['id']!=prev
            assert r['prompt']==msg and r['status']==status and r['rounds']==0 and r['version'] is None,r
            assert not hits and files()==src,(hits,files())
            return r
        def prove(clear=True):
            expect(q('#universe')).to_have_attribute('data-wallpaper','cosmos')
            expect(q('#wallArt')).to_be_visible()
            p.wait_for_function("() => DemVision.sample().visible", timeout=10000)
            result=p.evaluate('DemVision.sample()')
            assert result['timeline'] and result['visible'] and result['clear']==clear and result['blurred']!=clear,result
            assert p.evaluate("wallArt.getContext('2d').getImageData(12,12,1,1).data[3]===255")
            assert p.evaluate("document.documentElement.scrollWidth<=innerWidth+1")
        try:
            p.goto(url)
            expect(q('#liveBadge')).to_contain_text('×')
            assert ask('Hola')['status']=='done'
            for count in range(4):
                result=ask(wall)
                assert result['evidence']=='Aplicado en pantalla',result
                prove(False)
            assert len(state()['undo'])==1
            old=state()
            for msg in ['Y el wallpaper?','???','Hablo de este chat']:
                r=ask(msg)
                assert 'Galaxia' in r['reply'] and 'cristal' in r['reply'],r
                assert state()==old
            print('OK',engine,'saludo y seguimiento en 384 × 686 sin edición del proyecto',flush=True)
            for msg in [glass,glass,context,detail]:
                result=ask(msg)
                if msg!=context:assert result['evidence']=='Aplicado en pantalla',result
                prove()
                assert state()['look']['scene']==old['look']['scene']
            assert len(state()['undo'])==2
            assert 'sin desenfoque' in ask('¿Y el wallpaper?')['reply']
            print('OK',engine,'cristal separado y cero llamadas al modelo',flush=True)
            p.reload()
            expect(q('#timeline')).to_be_visible()
            prove()
            ask(':ui deshacer');prove(False)
            ask(':ui rehacer');prove()
            ask('Vuelve a poner el efecto glass del chat');prove(False)
            ask('Quítalo');prove()
            changed=state()
            ask('No quites el fondo');prove()
            assert state()==changed
            # Un estilo de usuario que gana en la cascada debe impedir un falso positivo.
            blocker=p.add_style_tag(content='#timeline{backdrop-filter:blur(8px)!important;-webkit-backdrop-filter:blur(8px)!important;background:#131323cc!important}')
            report=ask(detail,'partial')
            assert 'No coincide' in report['reply'],report
            blocker.evaluate('e=>e.remove()')
            ask(detail);prove()
            app.terminate();app.wait(timeout=5)
            app,url=start()
            p.goto(url)
            expect(q('#timeline')).to_be_visible()
            for w,h in [(320,580),(384,686),(768,1024),(1366,768)]:
                p.set_viewport_size({'width':w,'height':h})
                expect(q('#wallArt')).to_have_attribute('data-viewport',f'{w}x{h}',timeout=10000)
                prove()
            assert not errors and not hits and files()==src,(errors,hits)
            print('OK',engine,'reinicio, deshacer, CSS conflictivo y cuatro tamaños',flush=True)
            # Una consulta explícita no concede edición. Un cambio explícito sí puede proponer un parche.
            before=state()
            def cli(msg):
                return subprocess.run([BIN,'--project','principal','-q',msg],env=env,capture_output=True,text=True,timeout=18)
            rejected=cli('Explica cómo poner un wallpaper en mi página')
            assert rejected.returncode and latest()['status']=='failed' and not latest()['ticket']
            hits.clear()
            result=cli('Cambia el fondo de mi página a azul marino')
            r=latest()
            assert r['status']=='pending',(result.stdout,result.stderr,r)
            assert [s['tool'] for s in r['steps']]==['read_file','search','patch_file'],r
            assert len(hits)==4 and 'Ya tienes el resultado' in hits[2]['ajuste']
            assert state()==before and files()==src
            print('OK',engine,'consulta protegida, destino del proyecto y lectura repetida evitada',flush=True)
        except Exception:
            print(p.locator('body').inner_text()[-620:],hits,errors,flush=True)
            raise
        finally:
            p.close();app.terminate();app.wait(timeout=5);srv.shutdown();srv.server_close()
if __name__=='__main__':
    with sync_playwright() as pw:
        for engine in sys.argv[1:] or ['chromium','firefox','webkit']:
            opts={'executable_path':os.environ['DEM_CHROMIUM']} if engine=='chromium' and os.getenv('DEM_CHROMIUM') else {}
            browser=getattr(pw,engine).launch(**opts)
            run(browser,engine)
            browser.close()
