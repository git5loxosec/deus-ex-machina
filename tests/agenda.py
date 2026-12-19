"""Agenda de DEM. Flujo táctil, entregables, recuperación y proveedor local simulado."""
import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import threading
from http.server import ThreadingHTTPServer, BaseHTTPRequestHandler
from pathlib import Path
from playwright.sync_api import expect, sync_playwright

BIN = Path(os.environ.get('DEM_TEST_BIN', 'target/debug/deus-ex-machina')).resolve()


def test(browser, engine):
    with tempfile.TemporaryDirectory() as tmp:
        env = {k:v for k,v in os.environ.items() if k in ('PATH','LANG','LD_LIBRARY_PATH','TZ','TERM')}
        env.update(HOME=tmp, DEM_WORKSPACE=tmp+'/work', XDG_CONFIG_HOME=tmp+'/cfg')
        hits = []

        class Model(BaseHTTPRequestHandler):
            def log_message(self,*a):
                pass

            def do_POST(self):
                body=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                hits.append(json.loads(body['prompt']))
                answer={'goal':'Página de inicio','answer':'Revisar la portada\nCrea el archivo portada.txt con el texto Faro => portada.txt :: Faro','actions':[]}
                packet=json.dumps({'response':json.dumps(answer)}).encode()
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
        app=subprocess.Popen([BIN,'--serve','-w','0'],env=env,text=True,stdout=subprocess.PIPE)
        p=browser.new_page(viewport={'width':384,'height':686},has_touch=True)
        p.set_default_timeout(8500)
        errors=[]
        p.on('pageerror',lambda e: errors.append(str(e)))
        q=p.locator

        def send(text,status='done'):
            expect(q('#send')).to_have_attribute('aria-label','Enviar tarea')
            prev=q('.run').last.get_attribute('data-task') if q('.run').count() else None
            q('#prompt').fill(text)
            q('#send').tap()
            expect(q('#prompt')).to_have_value('')
            if status:
                if prev:
                    expect(q('.run').last).not_to_have_attribute('data-task',prev)
                expect(q('.run').last.locator('.review' if status=='pending' else '.answer.'+status)).to_be_visible()

        try:
            for _ in range(3):
                link=app.stdout.readline().strip()
            payloads=[]
            p.on('request', lambda req: payloads.append(req.url.split('current=')[-1]) if '/api/agenda?current=' in req.url else None)
            p.goto(link)
            expect(q('#projectName')).to_have_text('Principal')
            send('Planifica crear el archivo nota.txt con el texto Hola DEM')
            q('.run').last.get_by_text('Ver plan',exact=True).tap()
            expect(q('.agendaCard')).to_have_count(3)
            assert '' in payloads and 'principal' in payloads, payloads
            expect(q('.agendaCard[data-step="2"]')).to_contain_text('Primero completa')
            for w,h in [(320,568),(384,686),(768,1024),(1440,900)]:
                p.set_viewport_size({'width':w,'height':h})
                assert p.evaluate("['body','#sheet','#sheetBody'].every(s=>{const n=document.querySelector(s);return n.scrollWidth<=n.clientWidth+1})"),w
            p.set_viewport_size({'width':384,'height':686})
            if os.getenv('DEM_TEST_SCREEN'):
                p.screenshot(path=os.environ['DEM_TEST_SCREEN'])
            q('.isNext').get_by_text('Ejecutar',exact=True).tap()
            expect(q('.run').last).to_contain_text('Inventario comprobado')
            send('Ejecuta el siguiente paso','pending')
            out=Path(tmp)/'work/projects/principal/nota.txt'
            assert not out.exists()
            q('.review').get_by_text('Aprobar',exact=True).tap()
            expect(q('.run').last).to_contain_text('Texto comprobado')
            assert out.read_text()=='Hola DEM'
            send(':paso')
            send('Recuérdame revisar el plano secreto mañana a las 10:30')
            send('Bloquea la tarea 4 por falta de datos')
            expect(q('#agendaNotice')).to_contain_text('plano secreto')
            send('Crea un proyecto llamado Faro',None)
            expect(q('#projectName')).to_have_text('Faro')
            send('Planifica mejorar mi página de inicio')
            assert len(hits)==1 and 'plano secreto' not in json.dumps(hits)
            expect(q('.run').last).to_contain_text('portada.txt')
            assert not (out.parent.parent/'faro/portada.txt').exists()
            send('mis proyectos',None)
            expect(q('.agendaProject.hasAlert')).to_contain_text('Principal')
            q('#close').tap()
            send('Retoma el proyecto Principal',None)
            expect(q('.agendaHead')).to_contain_text('3 de 4')
            q('#close').tap()
            out.write_text('Contenido diferente')
            send(':verifica 2','partial')
            expect(q('.run').last).to_contain_text('Falta el texto')
            p.reload()
            expect(q('#agendaNotice')).to_contain_text('2 avisos')
            q('#switch').tap()
            q('.agendaCurrent').tap()
            expect(q('.agendaHead')).to_contain_text('1 de 4')
            expect(q('.agendaCard[data-step="3"]')).to_contain_text('Primero completa')
            # Verification is a completion path too; recurrence survives it exactly once.
            q('#close').tap()
            send(':aviso Revisar recurrencia | mañana | diario => nota.txt :: Contenido diferente')
            send(':verifica 5')
            expect(q('.run').last).to_contain_text('Próximo aviso · #6')
            send(':reabrir 5')
            send(':hecha 5')
            expect(q('.run').last).not_to_contain_text('Próximo aviso')
            # Removing the deadline also removes recurrence and survives a reload.
            send(':vence 6 quitar')
            p.reload()
            send(':hecha 6')
            expect(q('.run').last).not_to_contain_text('Próximo aviso')
            with sqlite3.connect(out.parent / '.presence/memory.db') as db:
                items = json.loads(db.execute("SELECT value FROM prefs WHERE key='agenda'").fetchone()[0])['items']
            assert len(items) == 6, items
            assert items[4]['stage'] == items[5]['stage'] == 'hecha', items
            assert items[4].get('repeat_seconds') is None, items
            assert items[5].get('repeat_seconds') is None and items[5]['due'] is None, items
            assert not errors,errors
            print('Agenda OK ·',engine)
        finally:
            p.close()
            app.terminate()
            app.wait(timeout=5)
            srv.shutdown()
            srv.server_close()


if __name__=='__main__':
    with sync_playwright() as pw:
        for name in sys.argv[1:] or ['chromium','firefox','webkit']:
            opts={'executable_path':os.environ['DEM_CHROMIUM']} if name=='chromium' and os.getenv('DEM_CHROMIUM') else {}
            browser=getattr(pw,name).launch(**opts)
            test(browser,name)
            browser.close()
