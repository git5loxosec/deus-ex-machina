"""Escenarios de Android en Linux. Clientes simulados, HTTP local y datos desechables."""
import json
import os
import re
import shutil
import sqlite3
import time
import subprocess
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.request import Request, urlopen
from urllib.error import HTTPError

if sys.platform != 'linux' or hasattr(sys,'getandroidapilevel') or 'com.termux' in os.environ.get('PREFIX',''):
    raise SystemExit('Ejecuta la simulación en Linux. Para el teléfono usa ANDROID.html.')

BIN = Path(os.environ.get("DEM_TEST_BIN", "target/debug/deus-ex-machina")).resolve()
FAKE = """#!/usr/bin/env python3
from pathlib import Path
import sys,json,time
p=Path(__file__).parent
name=Path(sys.argv[0]).name.removeprefix('termux-')
args=sys.argv[1:]
with (p/'log').open('a') as out:
    print(json.dumps([name,*args]),file=out)
if (p/('deny-'+name)).exists():
    print('Permission denied',file=sys.stderr)
    sys.exit(1)
if name=='battery-status':
    raw=(p/'state').read_text()
    time.sleep(3 if raw=='timeout' else 0.08)
    print(raw)
if name=='camera-info':
    assert not args
    print(json.dumps([{'id':'0','facing':'back','private_detail':'omitido'}]))
if name=='sensor':
    assert args==['-l']
    print(json.dumps({'sensors':['Accelerometer','Light','Accelerometer']}))
if name=='wallpaper':
    assert args[0]=='-f' and Path(args[1]).read_bytes().startswith(bytes([255,216,255]))
if name=='speech-to-text':
    if (p/'wait').exists(): time.sleep(4)
    print('Escribe')
    print('Escribe mi nota de campo')
if name=='tts-speak':
    assert args[:2]==['-l','es'] and 'campo' not in args[-1]
"""
CLIENTS = ('battery-status','camera-info','sensor','notification','notification-remove','vibrate',
           'speech-to-text','tts-speak','wallpaper')


class Lab:
    def __init__(self, base):
        self.env = {k:v for k,v in os.environ.items() if k in ('PATH','LANG','LD_LIBRARY_PATH','TZ','TERM')}
        self.base = Path(base)
        self.env.update(HOME=base,DEM_WORKSPACE=base+'/work',XDG_CONFIG_HOME=base+'/cfg')
        self.project = self.base/'work/projects/principal'
        self.log = self.base/'log'
        self.log.touch()

    def install(self):
        for client in CLIENTS:
            p=self.base/('termux-'+client)
            p.write_text(FAKE)
            p.chmod(0o700)
        self.env.update(DEM_TEST_ANDROID_BIN=str(self.base), DEM_TEST_SHORT='1')
        self.energy()

    def energy(self, connected=True, state='CHARGING', percent=18):
        (self.base/'state').write_text(json.dumps(dict(percentage=percent, status=state,
            plugged='PLUGGED_USB' if connected else 'UNPLUGGED')))

    def calls(self, name):
        return [a for a in map(json.loads,self.log.read_text().splitlines()) if a[0]==name]

    def run(self, q, success=True, project='principal'):
        call=subprocess.run([BIN,'--project',project,'-q',q],env=self.env,cwd=self.base,
                            text=True,capture_output=True,timeout=15)
        output=call.stdout+call.stderr
        assert (call.returncode==0)==success,(q,output[:400])
        return output

    def start(self, daemon=False):
        self.proc=subprocess.Popen([BIN,'--daemon' if daemon else '--serve','-w','0'],env=self.env,stdout=subprocess.PIPE,text=True)
        assert 'v2.0.0' in self.proc.stdout.readline()
        self.proc.stdout.readline()
        return self.proc.stdout.readline().strip()

    def stop(self):
        self.proc.terminate()
        self.proc.wait(timeout=5)


def terminal(lab):
    run=lab.run
    assert 'ausente' in run(':android')
    assert 'ausente' in run(':bateria',False)
    assert 'pendiente' in run(':carga Crea el archivo nota.txt con el texto Prueba')
    assert 'espera' in run(':paso 1',False)
    assert not lab.log.stat().st_size
    lab.install()
    assert 'instalado sin comprobar' in run(':android')
    cameras=run(':camaras')
    assert 'capture_enabled' in cameras and 'private_detail' not in cameras
    assert 'Accelerometer' in run(':sensores')
    (lab.base/'deny-camera-info').touch()
    assert 'denegado' in run(':camaras',False)
    (lab.base/'deny-camera-info').unlink()
    for state,expected in [('', 'vacía'),('xxx','desconocido'),('timeout','agotado'),
                           ('{"error":"Permission denied"}','denegado')]:
        (lab.base/'state').write_text(state)
        assert expected in run(':bateria',False)
    lab.energy(False,'DISCHARGING',0)
    assert '0 %' in run('¿Cuánta batería me queda?')
    assert 'Batería baja' in run(':paso 1',False)
    run(':remember Nota que no puede salir')
    run(':android avisos si')
    run(':android vibracion si')
    lab.energy(True,'NOT_CHARGING')
    pending=run(':paso 1')
    ticket=re.search(r':approve (\w+)',pending)[1]
    assert len(lab.calls('notification'))==1
    lab.energy(False,'DISCHARGING')
    assert 'espera' in run(':approve '+ticket,False)
    assert not (lab.project/'nota.txt').exists()
    lab.energy(True,'FULL',100)
    run(':approve '+ticket)
    assert (lab.project/'nota.txt').read_text()=='Prueba'
    assert '1 de 1' in run(':tareas')
    assert len(lab.calls('notification'))==2
    assert len(lab.calls('vibrate'))==2
    assert 'Nota que' not in lab.log.read_text() and 'Prueba' not in lab.log.read_text()
    assert 'no está vigente' in run(':approve '+ticket,False)
    run('Crea un proyecto llamado Faro')
    assert 'Proyecto · faro' in run('En Faro, prepara la compilación cuando conecte el cargador. Avísame cuando termine.')
    assert 'compilación' not in run(':tareas')
    run(':android avisos si',project='faro')
    run(':android vigilar si',project='faro')
    alerts=lab.calls('notification')
    assert 'Condición de carga cumplida' in alerts[-1][-1]
    assert alerts[-1][2]!=alerts[-2][2]
    run(':android vigilar si',project='faro')
    assert lab.calls('notification')==alerts
    run(':android apagar')
    assert lab.calls('notification-remove')[-1][1]==alerts[-2][2]
    run(':android apagar',project='faro')
    assert lab.calls('notification-remove')[-1][1]==alerts[-1][2]
    run('Cuando esté cargando, crea el archivo listo.txt con el texto Bien')
    assert 'espera' in run(':paso 2',False)
    lab.energy()
    p=run(':paso 2')
    run(':reject '+re.search(r':reject (\w+)',p)[1])
    assert not (lab.project/'listo.txt').exists()
    run(':energia 2 quitar')
    assert 'mientras esté cargando' not in run(':tareas')
    run(':aviso entregar mañana | 2000-01-01 00:00')
    badge=lab.base/'deny-notification'
    badge.touch()
    run(':android avisos si')
    assert 'no confirmado' in run(':android')
    badge.unlink()
    n=len(lab.calls('notification'))
    run(':android avisos si')
    assert len(lab.calls('notification'))==n
    print('OK · energía, espera, desconexión antes de aprobar, rechazo, avisos y dos proyectos')


def background(lab):
    """No browser or model: periodic events, single delivery, recovery and native reply."""
    lab.install()
    lab.run(':aviso Revisar equipo | en 1 hora')
    lab.run(':new Auxiliar')
    db_path = lab.project/'.presence/memory.db'
    with sqlite3.connect(db_path) as db:
        seq, raw = next((seq, raw) for seq, raw in db.execute('SELECT seq,data FROM runs')
                        if json.loads(raw)['prompt'].startswith(':aviso'))
        run = json.loads(raw)
        run['reply'] = 'Texto comprobado ``` código interno ``` https://example.invalid En pantalla'
        db.execute('UPDATE runs SET data=? WHERE seq=?', (json.dumps(run), seq))

    def open_daemon():
        url = lab.start(daemon=True)
        base, auth = url.split('/#key=')
        def call(path, body=None, expected=200):
            req = Request(base+'/api/'+path, headers={'Authorization': 'Bearer '+auth.split('&')[0],
                                                       'Content-Type': 'application/json'},
                          data=None if body is None else json.dumps(body).encode())
            try:
                with urlopen(req, timeout=8) as response:
                    assert response.status == expected
                    return json.load(response)
            except HTTPError as err:
                assert err.code == expected, (err.code, err.read())
                return json.loads(err.read()) if expected == 200 else {}
        return call

    def until(predicate):
        expires=time.monotonic()+8
        while time.monotonic()<expires:
            if predicate():
                return
            time.sleep(.05)
        raise AssertionError('No se observó el evento de segundo plano')

    def update_due(due, interrupted=False):
        with sqlite3.connect(db_path) as db:
            board=json.loads(db.execute("SELECT value FROM prefs WHERE key='agenda'").fetchone()[0])
            board['items'][0]['due']=due
            db.execute("UPDATE prefs SET value=? WHERE key='agenda'",(json.dumps(board),))
            if interrupted:
                ledger=json.loads(db.execute("SELECT value FROM prefs WHERE key='android.events'").fetchone()[0])
                ledger['1']['state']='retirando'
                db.execute("UPDATE prefs SET value=? WHERE key='android.events'",(json.dumps(ledger),))

    android='projects/principal/android'
    events='gateway/v1/projects/principal/events'
    # The local inbox works even when device delivery has not been enabled.
    update_due(int(time.time())-1)
    call=open_daemon()
    try:
        assert call(events)['items'][0]['delivery']=='solo local'
        assert not lab.calls('notification')
    finally:
        lab.stop()
    update_due(int(time.time())+3600)
    lab.run(':android avisos si')
    call=open_daemon()
    try:
        assert call(events)['total']==0 and not lab.calls('notification')
        text=call(android,{'op':'reply_text','run':run['id']})['text']
        assert 'Texto comprobado' in text and 'código interno' not in text and 'https://' not in text
        call(android,{'op':'speak_reply','key':'test-voice','run':run['id']})
        assert lab.calls('tts-speak')[-1][-1]==text
        call('projects/auxiliar/android',{'op':'speak_reply','key':'test-voice','run':run['id']},400)
        assert len(lab.calls('tts-speak'))==1
        update_due(int(time.time())-1)
        assert call(events)['items'][0]['kind']=='Aviso vencido'
        until(lambda:len(lab.calls('notification'))==1)
        until(lambda:call(events)['items'][0]['delivery']=='aceptado por el cliente')
    finally:
        lab.stop()
    call=open_daemon()
    try:
        assert call(events)['items'][0]['delivery']=='aceptado por el cliente'
        time.sleep(1.25)
        assert len(lab.calls('notification'))==1
    finally:
        lab.stop()
    update_due(int(time.time())+3600, interrupted=True)
    call=open_daemon()
    try:
        until(lambda:len(lab.calls('notification-remove'))==1)
        assert lab.calls('notification-remove')[0][1]==lab.calls('notification')[0][2]
        assert call(events)['total']==0
        # Retire authority during a native dictation, never return the result.
        (lab.base/'wait').touch()
        result=[]
        def dictate():
            call(android,{'op':'dictate','key':'cancel-test'},423)
            result.append('contained')
        worker=threading.Thread(target=dictate,daemon=True)
        worker.start()
        until(lambda:len(lab.calls('speech-to-text'))==1)
        call('defense/pause',{},423)
        worker.join(2)
        assert result==['contained']
        call(android,{'op':'speak_reply','key':'after-pause','run':run['id']},423)
        assert len(lab.calls('tts-speak'))==1
    finally:
        lab.stop()
    print('OK · Daemon inactivo, aviso vencido, reinicio sin duplicados, retirada recuperada y voz contenida')


def notification_counts(lab):
    """Retired and historical events stay in the inbox without pending delivery."""
    lab.install()
    lab.run(':tarea Anterior a los avisos')
    lab.run(':hecha 1')
    lab.run(':aviso Revisar mañana | 2000-01-01 09:00')
    lab.run(':android avisos si')
    (lab.base/'deny-notification').touch()
    lab.run(':aviso Entrega fallida | 2000-01-01 10:00')
    base, auth = lab.start(daemon=True).split('/#key=')
    try:
        def call(path, body=None):
            req = Request(base+'/api/'+path, headers={'Authorization':'Bearer '+auth.split('&')[0],
                                                      'Content-Type':'application/json'},
                          data=None if body is None else json.dumps(body).encode())
            with urlopen(req, timeout=8) as response:
                return json.load(response)

        route = 'gateway/v1/projects/principal/capabilities'
        android = 'projects/principal/android'
        before = call(route)['android']
        assert before['notification_receipts'] == 1, before
        assert before['pending_or_unconfirmed'] == 1, before
        call(android, {'op':'dismiss', 'task':2})
        after = call(route)
        assert after['android']['notification_receipts'] == 0, after
        assert after['android']['pending_or_unconfirmed'] == 1, after
        rows = after['proactivity']['items']
        assert {v['id']:v['delivery'] for v in rows} == {
            1:'anterior', 2:'retirado', 3:'no confirmado'}, rows
        assert call(android, {'op':'status'})['inbox']['items'] == rows
        call(android, {'op':'dismiss', 'task':3})
        assert call(route)['android']['pending_or_unconfirmed'] == 0
        assert len(lab.calls('notification')) == 2
    finally:
        lab.stop()
    print('OK · Los avisos retirados o anteriores no cuentan como entregas pendientes')


def compilation(lab):
    # Compilación real de una caja mínima sin dependencias de red.
    cargo=shutil.which('cargo')
    if not cargo:
        print('PENDIENTE · falta Cargo para crear la caja temporal')
        return
    if shutil.which('rustup'):
        cargo=subprocess.check_output(['rustup','which','cargo'],text=True).strip()
    lab.env['PATH']=str(Path(cargo).parent)+os.pathsep+lab.env['PATH']
    lab.install()
    lab.energy(False,'DISCHARGING')
    lab.run('Cuando conecte el cargador, prepara la compilación')
    p=lab.project
    (p/'Cargo.toml').write_text('[package]\nname="faro"\nversion="1.0.0"\nedition="2021"\n')
    (p/'src').mkdir(exist_ok=True)
    (p/'src/main.rs').write_text('fn main(){println!("Prueba local");}')
    subprocess.run([cargo,'generate-lockfile','--offline'],cwd=p,env=lab.env,check=True)
    assert 'espera' in lab.run(':paso 1',False)
    lab.energy()
    review=lab.run(':paso 1')
    assert 'cargo build --release --locked -j 1' in review, review[:280]
    ticket=re.search(r':approve (\w+)',review)[1]
    assert not (p/'target').exists()
    lab.energy(False,'DISCHARGING')
    assert 'espera' in lab.run(':approve '+ticket,False) and not (p/'target').exists()
    lab.energy()
    result=lab.run(':approve '+ticket)
    assert (p/'target/release/faro').is_file() and '1 de 1' in lab.run(':tareas'),result[:300]
    print('OK · Compilación Rust real, condicionada y aprobada una sola vez')


def providers(lab):
    requests=[]
    class Model(BaseHTTPRequestHandler):
        def log_message(self,*args):
            pass

        def do_POST(self):
            self.rfile.read(int(self.headers['Content-Length']))
            requests.append(self.path)
            self.send_response(self.server.status)
            if self.server.status==200:
                self.send_header('Content-Length','256')
            self.end_headers()
            if self.server.status==200:
                self.wfile.write(b'{')
    srv=ThreadingHTTPServer(('127.0.0.1',0),Model)
    threading.Thread(target=srv.serve_forever,daemon=True).start()
    cfg=lab.base/'cfg/dem/config.toml'
    cfg.parent.mkdir(parents=True,exist_ok=True)
    cfg.write_text(f'[providers.local]\nenabled=true\nendpoint="http://127.0.0.1:{srv.server_port}"\nmodel="ensayo"\n')
    try:
        for code,msg in [(401,'Autorización'),(429,'cuota'),(504,'espera'),(200,'interrumpida')]:
            srv.status=code
            before=len(requests)
            reply=lab.run('Describe el alcance de la biblioteca Faro en tres párrafos',False)
            assert msg in reply,reply[:320]
            after_inference = len(requests)
            # Gateway timeouts use the router's single bounded retry. An agenda
            # write stays local regardless of the provider's last response.
            assert after_inference - before == (2 if code == 504 else 1)
            lab.run(':tarea Verificar la respuesta pendiente')
            assert len(requests) == after_inference
    finally:
        srv.shutdown()
        srv.server_close()
    assert 'No hubo conexión' in lab.run('Describe el alcance de la biblioteca Faro en tres párrafos',False)
    assert 'Verificar' in lab.run(':tareas')
    print('OK · rechazo, cuota, demora, interrupción y trabajo local sin duplicar solicitudes')


if __name__=='__main__':
    for flow in (terminal,background,notification_counts,compilation,providers):
        with tempfile.TemporaryDirectory() as folder:
            flow(Lab(folder))


def field_report(browser, name):
    page = browser.new_page(viewport={'width':320,'height':568})
    try:
        page.set_default_timeout(6000)
        page.goto((Path(__file__).resolve().parents[1]/'qa/ANDROID.html').as_uri())
        assert page.locator('article').count() == 12
        page.locator('#device input').last.fill('abc1234')
        row = page.locator('article').first
        row.locator('select').select_option('Pasó')
        row.locator('input').fill('  ')
        assert '1 sin evidencia' in page.locator('#summary').inner_text()
        assert page.locator('progress').evaluate('p=>p.value') == 0
        assert page.evaluate('document.documentElement.scrollWidth<=innerWidth+1')
        row.locator('input').fill('Observación de prueba')
        assert page.locator('progress').evaluate('p=>p.value') == 1
        with page.expect_download() as download:
            page.locator('#export').click()
        data = json.loads(download.value.path().read_text(encoding='utf-8'))
        assert data['revision'] == 'abc1234' and len(data['casos']) == 12
        assert data['casos'][0]['evidencia'] == 'Observación de prueba'
        assert data['casos'][1]['estado'] == 'Pendiente'
        print('OK ·',name,'informe Android parcial con revisión y evidencia')
    finally:
        page.close()


def studio(browser, lab, name):
    from playwright.sync_api import expect
    lab.install()
    link=lab.start()
    page=browser.new_page(viewport={'width':384,'height':686},has_touch=True)
    page.set_default_timeout(9000)
    errors=[]
    page.on('pageerror',lambda error:errors.append(str(error)))
    loc=page.locator
    def press(label):
        loc('#sheetBody').get_by_role('button',name=label,exact=True).tap()
    def panel(op):
        page.evaluate('op=>DemAndroid.open(op)',op)
    def clear():
        loc('#close').tap()
        expect(loc('#sheet')).not_to_be_visible()
    def fits():
        assert page.evaluate('''()=>[document.documentElement,$('sheet'),document.querySelector('.devicePanel')]
                .every(e=>e.scrollWidth<=e.clientWidth+1)''')
    try:
        page.goto(link)
        expect(loc('#welcome .kicker')).to_be_visible()
        for w,h in [(320,568),(384,686),(768,1024),(1440,900),(820,390)]:
            page.set_viewport_size({'width':w,'height':h})
            loc('#plus').tap()
            loc('#sheetBody .item').filter(has_text='Android y archivos').tap()
            expect(loc('.deviceIntro')).to_contain_text('9 clientes')
            fits()
            clear()
        assert not lab.log.stat().st_size
        page.set_viewport_size({'width':320,'height':590})
        loc('#prompt').fill(':camaras')
        loc('#send').tap()
        expect(loc('#sheetTitle')).to_have_text('Cámaras disponibles')
        assert not lab.calls('camera-info')
        press('Consultar cámaras')
        expect(loc('.devicePanel')).to_contain_text('Cámara 0 · trasera')
        fits()
        clear()
        panel('sensor_info')
        press('Consultar sensores')
        expect(loc('.devicePanel')).to_contain_text('Accelerometer')
        expect(loc('.deviceState')).to_have_text('2 sensores detectados')
        fits()
        clear()
        assert page.evaluate('''async()=> (await Promise.all(Array.from({length:6},
               ()=>api(P('/android'),{op:'battery'})))).every(x=>x.battery.percent===18)''')
        assert len(lab.calls('battery-status'))==1
        loc('#prompt').fill('¿Cuánta batería me queda?')
        loc('#send').tap()
        expect(loc('.deviceReading')).to_have_text('18 %')
        fits()
        assert len(lab.calls('battery-status'))==1
        (lab.base/'state').write_text('xxx')
        press('Actualizar lectura')
        expect(loc('.deviceState')).to_contain_text('desconocido')
        expect(loc('.deviceReading')).to_have_text('')
        lab.energy()
        clear()
        panel('settings')
        loc('.deviceOption').nth(0).tap()
        loc('.deviceOption').nth(2).tap()
        press('Guardar preferencias')
        expect(loc('.devicePanel')).to_contain_text('Activos')
        clear()
        panel('settings')
        press('Probar vibración')
        expect(loc('#toast')).to_contain_text('solicitada')
        clear()
        loc('#prompt').fill('Previo')
        panel('dictate')
        press('Empezar dictado')
        expect(loc('#prompt')).to_have_value('Previo Escribe mi nota de campo')
        assert not loc('.run').count()
        page.evaluate("async()=>{const t=await api('/api/projects',{name:'Faro'});await switchTo(t.project.id)}")
        expect(loc('#prompt')).to_have_value('')
        page.evaluate("()=>switchTo('principal')")
        expect(loc('#prompt')).to_have_value('Previo Escribe mi nota de campo')
        (lab.base/'wait').touch()
        panel('dictate')
        press('Empezar dictado')
        expect(loc('.deviceState')).to_contain_text('Escuchando')
        press('Detener')
        page.wait_for_timeout(750)
        expect(loc('#prompt')).to_have_value('Previo Escribe mi nota de campo')
        assert not loc('.run').count()
        (lab.base/'wait').unlink()
        page.evaluate("()=>api(P('/android'),{op:'speak',key:'ensayo'})")
        assert lab.calls('tts-speak')
        data='Registro local con acentos y <script> sin ejecutar.\n'
        def import_note(text):
            panel('import')
            loc('.devicePanel input[type=file]').set_input_files(
                dict(name='nota.txt',mimeType='text/plain',buffer=text.encode()))
            loc('.devicePanel input[aria-label="Ruta en el proyecto"]').fill('docs/nota.txt')
            press('Revisar destino')
            expect(loc('#sheetTitle')).to_have_text('Confirmar importación')
            fits()
        import_note(data)
        press('Guardar copia')
        expect(loc('#sheetTitle')).to_have_text('Copia verificada')
        clear()
        dest=lab.project/'docs/nota.txt'
        assert dest.read_text()==data
        import_note('otra versión')
        press('Cancelar')
        assert dest.read_text()==data
        panel('export')
        loc('.devicePanel select').select_option('docs/nota.txt')
        press('Revisar archivo')
        with page.expect_download() as download:
            page.get_by_role('link', name='Guardar copia').click()
        assert download.value.path().read_bytes()==data.encode()
        clear()
        # Imagen de prueba local, sin información de cámara ni archivos del usuario.
        import base64
        image=page.evaluate("""()=>{const c=document.createElement('canvas');c.width=c.height=96;
            c.getContext('2d').fillRect(0,0,96,96);return c.toDataURL('image/jpeg').split(',')[1]}""")
        photo=dict(name='prueba.jpg',mimeType='image/jpeg',buffer=base64.b64decode(image))
        panel('photo')
        loc('.devicePanel input[type=file]').set_input_files(photo)
        press('Revisar destino')
        press('Guardar copia')
        expect(loc('#sheetTitle')).to_have_text('Copia verificada')
        assert 'data:image/jpeg' in (lab.project/'informes/foto.html').read_text()
        clear()
        loc('#prompt').fill('Usa esta foto como fondo del teléfono')
        loc('#send').tap()
        loc('.devicePanel input[type=file]').set_input_files(photo)
        expect(loc('.devicePanel img')).to_be_visible()
        fits()
        press('Cancelar')
        assert not lab.calls('wallpaper')
        panel('wallpaper')
        loc('.devicePanel input[type=file]').set_input_files(photo)
        expect(loc('.devicePanel img')).to_be_visible()
        assert page.evaluate("""async()=>{const jpeg=document.querySelector('.devicePanel img').src;
            try{await api(P('/android'),{op:'wallpaper',jpeg,confirmation:'invalido'});return false}
            catch{return true}}""")
        press('Aplicar al teléfono')
        expect(loc('#sheetTitle')).to_have_text('Fondo solicitado')
        assert len(lab.calls('wallpaper'))==1
        assert not list((lab.project/'.presence').glob('fondo-*.jpg'))
        clear()
        loc('#prompt').fill('En Faro, prepara la compilación cuando conecte el cargador. Avísame cuando termine.')
        loc('#send').tap()
        expect(loc('.run').last).to_contain_text('con el cargador conectado')
        assert page.evaluate('id')=='faro'
        assert 'compilación' not in lab.run(':tareas')
        # Comprobar el registro de envío tras volver a iniciar Studio.
        page.evaluate("()=>switchTo('principal')")
        page.evaluate("""()=>submit(':aviso Próxima reunión | 2000-01-01 09:00')""")
        expect(loc('.run').last).to_contain_text('Próxima reunión')
        loc('.run').last.get_by_role('button',name='Escuchar',exact=True).tap()
        expect(loc('#sheetTitle')).to_have_text('Escuchar respuesta')
        if loc('.devicePanel select').count():
            loc('.devicePanel select').select_option('native')
        press('Escuchar respuesta')
        expect(loc('.deviceState')).to_contain_text('aceptada')
        clear()
        def accepted():
            return page.evaluate("""async()=> (await api(P('/android'),{op:'status'})).events
                .some(e=>e.state==='aceptado por el cliente')""")
        for _ in range(30):
            if accepted():
                break
            page.wait_for_timeout(100)
        assert accepted()
        before=lab.calls('notification')
        assert before and 'reunión' not in str(before)
        page.goto('about:blank')
        lab.stop()
        page.goto(lab.start())
        expect(loc('.run').last).to_contain_text('Próxima reunión')
        panel('status')
        expect(loc('.deviceEvent')).to_contain_text('Aviso vencido')
        loc('.devicePanel button[aria-label="Retirar aviso 1"]').tap()
        expect(loc('.deviceEvent')).to_have_count(0)
        assert len(lab.calls('notification-remove'))==1
        assert before==lab.calls('notification')
        assert not errors,errors
        print('OK ·',name,'5 tamaños, caché, avisos, dictado, cancelación, copia, foto, fondo y destino')
    finally:
        page.close()
        lab.stop()


if __name__=='__main__' and '--cli' not in sys.argv:
    from playwright.sync_api import sync_playwright
    with sync_playwright() as pw:
        for engine in sys.argv[1:] or ['chromium','firefox','webkit']:
            opts={'executable_path':os.environ['DEM_CHROMIUM']} if engine=='chromium' and os.getenv('DEM_CHROMIUM') else {}
            browser=getattr(pw,engine).launch(**opts)
            try:
                with tempfile.TemporaryDirectory() as folder:
                    studio(browser,Lab(folder),engine)
                field_report(browser,engine)
            finally:
                browser.close()
