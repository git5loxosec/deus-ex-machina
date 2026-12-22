"""Conversación reproducida con un proveedor centinela y un proyecto de prueba."""
from pathlib import Path
import os,sys,subprocess,sqlite3,tempfile,json,threading
from http.server import ThreadingHTTPServer,BaseHTTPRequestHandler
from playwright.sync_api import sync_playwright,expect
BIN=Path(os.environ.get('DEM_TEST_BIN','target/debug/deus-ex-machina')).resolve()
question='Hola dem, puedes cambiar los colores de la UI?'
reply='Cian y violeta'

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
                result='¿Qué nombre tendrá la sección?' if inp['reanudacion'] is None else 'La sección se llamará Cartografía.'
                plan = dict(actions=[], goal='Definir nombre', answer=result)
                if 'cambia solamente el rojo por violeta' in inp.get('peticion', ''):
                    # Deliberately propose replacing blue when it is the primary.
                    plan = dict(goal='Colores', answer='', actions=[dict(tool='ui_apply', changes=[
                        dict(op='palette', primary='#8B5CF6', secondary='#F04454'),
                    ])])
                packet=json.dumps(dict(response=json.dumps(plan))).encode()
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
        def ask(msg,status='done',local=True):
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
            assert r['prompt']==msg and r['status']==status and (not local or r['rounds']==0) and r['version'] is None,r
            assert files()==src
            return r
        def restart():
            nonlocal app,url
            p.goto('about:blank')
            app.terminate();app.wait(timeout=5)
            app,url=start()
            p.goto(url)
            expect(q('#liveBadge')).to_contain_text('×')
        def proof():
            return p.evaluate("DemPalette.sample()")
        try:
            p.goto(url)
            expect(q('#liveBadge')).to_contain_text('×')
            first=ask(question,'waiting')
            assert first['need']=='palette'
            restart()
            result=ask(reply)
            assert result['evidence']=='Aplicado en pantalla' and result['resume_id']==first['id'],result
            assert proof()==['#00E5FF','#8B5CF6'],proof()
            assert not hits and files()==src
            expect(q('.identity').first).to_contain_text('Respondida')
            print('OK',engine,'pregunta → reinicio → respuesta → colores comprobados',flush=True)
            restart()
            expect(q('#send')).to_have_css('background-color','rgb(0, 229, 255)')
            expect(q('#plus')).to_have_css('background-color','rgb(139, 92, 246)')
            assert proof()==['#00E5FF','#8B5CF6']
            for size in [(320,640),(768,1024),(1440,900),(384,686)]:
                p.set_viewport_size(dict(zip(('width','height'),size)))
                assert proof()==['#00E5FF','#8B5CF6']
                assert p.evaluate('document.documentElement.scrollWidth<=innerWidth+1')
            rev=ask('Al revés')
            assert rev['resume_id']==result['id'] and proof()==['#8B5CF6','#00E5FF']
            p.evaluate("DEM.ui.undo()")
            expect(q('#send')).to_have_css('background-color','rgb(0, 229, 255)')
            expect(q('#plus')).to_have_css('background-color','rgb(139, 92, 246)')
            p.evaluate("DEM.ui.redo()")
            expect(q('#send')).to_have_css('background-color','rgb(139, 92, 246)')
            expect(q('#plus')).to_have_css('background-color','rgb(0, 229, 255)')
            decision=ask('Recuerda que el proyecto se llama Cartografía')
            assert decision['decision'] and 'Cartografía' in ask('¿Dónde nos quedamos?')['reply']
            expect(q('#nav [data-page=memory]')).to_be_visible()
            q('#nav [data-page=memory]').tap()
            q('#journal>summary').tap()
            q('[data-section=decisions]').tap()
            expect(q('#journalRows')).to_contain_text('Cartografía')
            q('[data-section=changes]').tap()
            expect(q('#journalRows .journalEntry')).to_have_count(2)
            q('#journalRows .thread summary').first.tap()
            expect(q('#journalRows .thread').first).to_contain_text(question)
            expect(q('#journalRows .thread').first).to_contain_text('Respondida')
            expect(q('#journalRows .thread').first).not_to_contain_text('Falta tu respuesta')
            expect(q('#journalRows .thread').first).to_contain_text(reply)
            q('[data-section=open]').tap()
            expect(q('#journalRows')).to_contain_text('No tienes tareas pendientes')
            q('#term').fill('cartografia')
            q('#findForm button').tap()
            expect(q('#matches')).to_contain_text('Cartografía')
            q('#matches .thread summary').first.tap()
            expect(q('#matches .thread').first).to_contain_text(decision['reply'])
            q('#nav [data-page=presence]').tap()
            assert 'Cartografía' in ask('¿Qué recuerdas sobre cartografía?')['reply']
            q1=ask('Cambia el color del botón Enviar de este chat','waiting')
            ask(':contexto')
            q('#send').evaluate("(n)=>n.style.transitionDuration='0.55s'")
            single=ask('Rojo')
            q('#send').evaluate("(n)=>n.style.removeProperty('transition-duration')")
            assert single['resume_id']==q1['id']
            expect(q('#send')).to_have_css('background-color','rgb(240, 68, 84)')
            fail=ask('Cambia la paleta de la UI a azul y violeta','partial')
            assert 'No coincide' in fail['reply'] and fail['evidence']=='Resultado parcial'
            ask(question,'waiting')
            ask('cancela')
            assert not hits and files()==src
            print('OK',engine,'memoria, hilos, decisiones, alcance visual, deshacer, discrepancia y cancelación',flush=True)
            pending=ask('Vamos a definir el nombre de una sección','waiting',False)
            assert len(hits)==1 and pending['need']=='details',pending
            restart()
            last=ask('Cartografía','done',False)
            assert last['resume_id']==pending['id']
            assert len(hits)==2 and hits[-1]['reanudacion']['pregunta']==pending['reply']
            assert hits[-1]['reanudacion']['hilo'][-1]['mensaje']==pending['prompt']
            assert pending['prompt'] in hits[-1]['peticion'] and last['prompt'] in hits[-1]['peticion']
            assert hits[-1]['contexto']['continuidad']['decisiones'][0]['title']==decision['prompt']
            assert not hits[-1]['tarea']['puede_editar_studio']
            print('OK',engine,'pregunta del proveedor simulado tras reiniciar + contexto del proyecto',flush=True)
            # A named replacement is about the current color, not slot order.
            blue, red, violet = '#438CFF', '#F04454', '#8B5CF6'
            prompt = 'Ahora cambia solamente el rojo por violeta, pero conserva el azul'
            provider_calls = len(hits)
            # Earlier in the suite the send button was deliberately overridden.
            p.evaluate("DEM.ui.style('send', {'background-color':''})")
            p.evaluate("DEM.ui.style('prompt', {'font-weight':'600'})")

            def check_pair(pair):
                def rgb(hex_color):
                    return 'rgb({}, {}, {})'.format(*(int(hex_color[i:i+2], 16) for i in (1, 3, 5)))
                for selector, prop, color in [
                    ('#send', 'background-color', pair[0]), ('#brand svg', 'color', pair[0]),
                    ('#plus', 'background-color', pair[1]), ('.composer', 'border-top-color', pair[1])
                ]:
                    expect(q(selector)).to_have_css(prop, rgb(color))
                assert proof() == list(pair)
                saved = state()['look']['colors']
                assert [saved['accent'], saved['secondary']] == list(pair), saved

            for start_pair, expected_pair in [((blue, red), (blue, violet)), ((red, blue), (violet, blue))]:
                names = 'azul y rojo' if start_pair[0] == blue else 'rojo y azul'
                ask('Cambia la paleta de la UI a ' + names)
                check_pair(start_pair)
                stable = state()['look']
                change = ask(prompt)
                assert change['evidence'] == 'Aplicado en pantalla', change
                check_pair(expected_pair)
                after_look = state()['look']
                assert {k: v for k, v in after_look.items() if k != 'colors'} == {k: v for k, v in stable.items() if k != 'colors'}
                assert state()['look']['colors'] == dict(stable['colors'], accent=expected_pair[0], secondary=expected_pair[1])
                assert len(hits) == provider_calls, hits
                ask('Al revés')
                check_pair(expected_pair[::-1])
            ask('Cambia la paleta de la UI a rojo y rojo')
            check_pair((red, red))
            held = state()
            blocked = ask(prompt, 'partial')
            assert blocked['evidence'] != 'Aplicado en pantalla'
            assert state() == held and len(hits) == provider_calls
            print('OK', engine, 'sustitución por color en ambos órdenes, inversión y ambigüedad', flush=True)
            assert not errors,errors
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
