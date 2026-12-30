"""Regresiones de conversaciones, entregables y acciones táctiles en DEM v2.0.0."""
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from playwright.sync_api import sync_playwright, expect

BIN=Path(os.environ.get('DEM_TEST_BIN','target/debug/deus-ex-machina')).resolve()


def env_for(d):
    env={k:v for k,v in os.environ.items() if k in ('PATH','LANG','LD_LIBRARY_PATH','TZ','TERM')}
    env.update(HOME=d,DEM_WORKSPACE=d+'/work',XDG_CONFIG_HOME=d+'/cfg',NO_PROXY='127.0.0.1')
    return env


def last(project):
    with sqlite3.connect('file:'+str(project/'.presence/memory.db')+'?mode=ro',uri=True) as db:
        return json.loads(db.execute('SELECT data FROM runs ORDER BY seq DESC LIMIT 1').fetchone()[0])


def check_browser(browser):
    with tempfile.TemporaryDirectory() as d:
        root=Path(d)/'work/projects/principal'
        app=subprocess.Popen([BIN,'--serve','-w','0'],env=env_for(d),stdout=subprocess.PIPE,text=True)
        page=browser.new_page(viewport={'width':360,'height':740},has_touch=True)
        page.set_default_timeout(10000)
        q=page.locator
        errors=[]
        page.on('pageerror',lambda e:errors.append(str(e)))
        def send(text,status='done'):
            expect(q('#send')).to_have_attribute('aria-label','Enviar tarea')
            prev=q('.run').last.get_attribute('data-task') if q('.run').count() else None
            q('#prompt').fill(text)
            q('#send').tap()
            if not status:
                return
            expect(q('#prompt')).to_have_value('')
            if prev:
                expect(q('.run').last).not_to_have_attribute('data-task',prev)
            # Tras recargar, el primer resultado visible puede pertenecer al turno anterior.
            expect(q('.run').last.locator('.question')).to_have_text(text,timeout=12000)
            expect(q('.run').last.locator('.answer.'+status)).to_be_visible(timeout=12000)
            return last(root)
        try:
            for _ in range(3):
                link=app.stdout.readline().strip()
            page.goto(link)
            send('Hola DEM, ¿puedes cambiar los colores de la UI?','waiting')
            send('Muchas gracias')
            send('¿Qué tengo pendiente?')
            page.reload()
            result=send('Me gustaría que fueran cian y violeta')
            assert result['rounds']==0 and result['ui_focus']=='palette'
            assert page.evaluate('''()=>['#plus','#send','.composer'].every(sel=>
                getComputedStyle(document.querySelector(sel)).transitionDuration==='0s')''')
            send('Solo cambia el secundario a rosa')
            assert page.evaluate('DemPalette.sample()')==['#00E5FF','#FF85AE']
            result=send('Cambia la UI a cian y violeta y pon un fondo de galaxia sin glass')
            assert result['evidence']=='Aplicado en pantalla',result
            assert page.evaluate('DemVision.sample().clear') and page.evaluate('DemVision.sample().wallpaper')=='cosmos'
            page.reload()
            send('Solo cambia el secundario a rosa')
            assert page.evaluate('DemPalette.sample()')==['#00E5FF','#FF85AE']
            assert page.evaluate('DemVision.sample().wallpaper')=='cosmos'
            send('Cambia el fondo a un océano con lluvia')
            send('Baja la intensidad a 20%')
            assert page.evaluate('DemVision.sample().effect')=='rain'
            send('Y quita la lluvia, deja el fondo como está')
            scene=page.evaluate('DemVision.sample()')
            assert scene['wallpaper']=='ocean' and scene['effect']=='none' and not scene['motion_visible'],scene
            send('Agrega estrellas al fondo')
            assert page.evaluate('DemVision.sample().wallpaper')=='ocean'
            block=page.add_style_tag(content='#wallMotion{display:none!important}')
            result=send('Baja la intensidad a 15%','partial')
            assert 'No coincide' in result['reply']
            block.evaluate('e=>e.remove()')
            send('Ajusta la intensidad al 35%')
            send('Pon el botón de enviar azul')
            send('En rojo')
            result=send('Y ahora dorado')
            assert 'send'==result['ui_focus'] and '#FFC35C' in str(result['criteria'])
            assert not (root/'style.css').exists()
            send('Planifica crear el archivo nota.txt con el texto Hola DEM')
            expect(q('.nextTask')).to_have_count(1)
            for width,height in [(320,580),(384,686),(768,1024),(1440,900)]:
                page.set_viewport_size({'width':width,'height':height})
                assert page.evaluate("['body','#stream','.nextTask'].every(s=>{const n=document.querySelector(s);return n.scrollWidth<=n.clientWidth+1})")
                assert q('.nextTask').bounding_box()['height']>=44
            page.set_viewport_size({'width':360,'height':740})
            q('.nextTask').tap()
            expect(q('.nextTask')).to_contain_text('#2')
            q('.nextTask').tap()
            expect(q('.review')).to_be_visible()
            assert not (root/'nota.txt').exists()
            q('.review').get_by_text('Aprobar',exact=True).tap()
            expect(q('.nextTask')).to_contain_text('#3')
            q('.turnFile').tap()
            expect(q('#source')).to_have_value('Hola DEM')
            q('#nav [data-page=presence]').tap()
            q('.nextTask').tap()
            expect(q('.run').last).to_contain_text('Tarea #3')
            q('#prompt').fill('Texto sin enviar de Principal')
            q('#switch').tap()
            q('#sheetBody input').fill('Cielo')
            q('#sheetBody .primary').tap()
            expect(q('#projectName')).to_have_text('Cielo')
            expect(q('#prompt')).to_have_value('')
            send('Retoma el proyecto Principal',None)
            expect(q('.agendaHead')).to_contain_text('3 de 3')
            q('#close').tap()
            expect(q('#prompt')).to_have_value('Texto sin enviar de Principal')
            assert not errors,errors
            print('OK · continuidad, paleta, escena, capa oculta, pasos, archivo y borradores')
        finally:
            page.close()
            app.terminate()
            app.wait(6)


def controlled(test):
    with tempfile.TemporaryDirectory() as d:
        env=env_for(d)
        project=Path(d)/'work/projects/principal'
        seen=[]
        class Model(BaseHTTPRequestHandler):
            def log_message(self,*args):
                pass

            def do_POST(self):
                body=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                query=json.loads(body['prompt'])
                seen.append(query)
                n=len(seen)
                actions=[]
                answer='He terminado.'
                if test=='consulta':
                    actions=[dict(tool='write_file',path='cambio.txt',content='cambio')]
                elif n==1:
                    actions=[dict(tool='list_dir',path='.')]
                elif n==2:
                    actions=[dict(tool='list_dir',path=''),dict(tool='read_file',path='titulo.txt',start=1)]
                elif n==3:
                    actions=[dict(tool='patch_file',path='titulo.txt',find='Original',replace='Nuevo'),
                             dict(tool='write_file',path='pie.txt',content='Pie nuevo')]
                elif n==4:
                    actions=[dict(tool='check',path='titulo.txt',contains='Nuevo'),
                             dict(tool='check',path='otro.txt' if test=='ajeno' else 'pie.txt',contains='Pie nuevo')]
                elif n==5 and test=='carrera':
                    (project/'titulo.txt').write_text('Otra versión')
                response=json.dumps(dict(response=json.dumps(dict(goal='Actualizar título y pie',answer=answer,actions=actions)))).encode()
                self.send_response(200)
                self.send_header('Content-Type','application/json')
                self.send_header('Content-Length',str(len(response)))
                self.end_headers()
                self.wfile.write(response)
        server=ThreadingHTTPServer(('127.0.0.1',0),Model)
        threading.Thread(target=server.serve_forever,daemon=True).start()
        cfg=Path(d)/'cfg/dem/config.toml'
        cfg.parent.mkdir(parents=True)
        cfg.write_text(f'[providers.local]\nenabled=true\nendpoint="http://127.0.0.1:{server.server_port}"\nmodel="test"\n')
        def call(msg):
            subprocess.run([BIN,'-m','agent','-q',msg],env=env,text=True,capture_output=True,timeout=25)
            return last(project)
        try:
            call(':status')
            (project/'titulo.txt').write_text('Original')
            (project/'otro.txt').write_text('Pie nuevo')
            if test=='consulta':
                turn=call('Solo analiza mi proyecto y dime qué conviene mejorar')
                assert turn['status']=='failed' and not turn['ticket']
                assert not (project/'cambio.txt').exists()
                assert all(p['tarea']['solo_lectura'] for p in seen)
                print('OK · una consulta no crea archivos')
                return
            first=call('Modifica titulo.txt y crea el archivo pie.txt en mi proyecto')
            assert first['status']=='pending',first
            assert [s['tool'] for s in first['steps']]==['list_dir','read_file','patch_file','write_file']
            assert not (project/'pie.txt').exists()
            turn=call(':approve '+first['ticket'])
            assert seen[3]['tarea']['pruebas_pendientes']==['pie.txt','titulo.txt']
            if test=='ajeno':
                assert turn['status']=='failed' and 'pie.txt' in turn['reply'],turn
                assert turn['recovery']['paused'] and len(turn['recovery']['failures'])==2,turn
                assert len(seen)==6 and not turn['ticket'],turn
                assert seen[-1]['tarea']['pruebas_pendientes']==['pie.txt']
            elif test=='carrera':
                assert turn['status']=='partial' and 'titulo.txt' in turn['reply'],turn
                assert (project/'titulo.txt').read_text()=='Otra versión'
            else:
                assert turn['status']=='done' and turn['evidence']=='Prueba del proyecto realizada',turn
                assert (project/'titulo.txt').read_text()=='Nuevo'
            print('OK ·',test,'·',len(seen),'rondas')
        finally:
            server.shutdown()
            server.server_close()


if __name__=='__main__':
    for case in ['consulta','ajeno','carrera','correcto']:
        controlled(case)
    with sync_playwright() as pw:
        for name in sys.argv[1:] or ['chromium','firefox','webkit']:
            opts={'executable_path':os.environ['DEM_CHROMIUM']} if name=='chromium' and os.getenv('DEM_CHROMIUM') else {}
            browser=getattr(pw,name).launch(**opts)
            check_browser(browser)
            browser.close()
