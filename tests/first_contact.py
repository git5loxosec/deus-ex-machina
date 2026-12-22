"""Upgrade a populated workspace, then review and activate generated decorations."""
from pathlib import Path
import json, math, os, secrets, shutil, sqlite3, subprocess, sys, tempfile, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

BIN=Path(os.getenv('DEM_TEST_BIN','target/debug/deus-ex-machina')).resolve()
real='--gemini' in sys.argv
sides=secrets.choice([5,7,9,11,13])
color='#'+secrets.token_hex(3)
ident='orbit_'+secrets.token_hex(4)
calls=[]

class Provider(BaseHTTPRequestHandler):
    def log_message(self,*args): pass
    def do_POST(self):
        req=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        data=json.loads(req['prompt'])
        calls.append(data)
        points=','.join(f'{50+48*math.sin(i*math.tau/sides):.2f}% {50+48*math.cos(i*math.tau/sides):.2f}%' for i in range(sides))
        # Deliberately choose the wrong anchor. Studio owns decorative placement.
        module=dict(tool='studio_module',name=ident,role='decoration',target='#send',placement='before',
            code="const el=document.createElement('i');root.append(el);",
            css=f':host i{{position:absolute;right:8%;top:16%;width:55px;height:55px;transform:rotateY(35deg);background:{color};clip-path:polygon({points})}}',
            test="assert(root.querySelector('i').getBoundingClientRect().width>0,'Sin geometría');",
            checks=[dict(part=i+1,selector='i',click=False,expect='count',value='1') for i in range(len(data['objetivo']['partes']))])
        body=json.dumps(dict(response=json.dumps(dict(intent='cambio',goal='Composición',answer='Lista para revisar',actions=[module])))).encode()
        self.send_response(200)
        self.send_header('Content-Type','application/json')
        self.end_headers()
        self.wfile.write(body)

with tempfile.TemporaryDirectory() as home:
    env=dict(HOME=home,PATH=os.environ['PATH'],XDG_CONFIG_HOME=home+'/cfg',DEM_WORKSPACE=home+'/work')
    cfg=Path(home)/'cfg/dem/config.toml'
    cfg.parent.mkdir(parents=True)
    folder=Path(home)/'work/projects/dem-studio'
    def ask(text):
        p=subprocess.run([BIN,'-q',text],capture_output=True,text=True,env=env,timeout=150)
        if p.returncode:
            raise AssertionError([t for t in ['HTTP 503','HTTP 429','HTTP 403','validación','objetivo','checks','modelo','[failed]','pendiente','rondas','revisión','JSON','forma','prueba','válido','campo','vacío','código','límite','módulo'] if t in p.stdout+p.stderr])
        return p.stdout
    assert 'Presencia Cognitiva' in ask('Hola DEM, cuéntame todo lo que haces y tus capacidades')
    assert 'WebGL' in ask('¿Eres capaz de convertir esta UI en 3D usando Blender online?')
    assert '[waiting]' in ask('Agrega una tarea')
    assert '¡Hola!' in ask('Holaaaaa')
    assert '[waiting]' in ask('Añade tarea')
    assert '#1' in ask('Revisar el diseño')
    print('OK conversación, alcance de Blender, saludo y título pendiente',flush=True)
    if real:
        env['GEMINI_API_KEY']=os.environ['GEMINI_API_KEY']
        cfg.write_text('[providers.gemini]\nenabled=true\nmodel="gemini-3.5-flash-lite"\napi_key="env:GEMINI_API_KEY"\n')
        proposals=set()
        for index,shape in enumerate(['un triángulo',f'un polígono regular de {sides} lados','una esfera','un rectángulo','un círculo']):
            # Proposals remain pending until a separate, credential-free step.
            # An unresolved review intentionally blocks other edits in its project.
            # Keep the live suite out of the preceding learning test's quota window.
            time.sleep(25 if index else 63)
            workspace=Path(os.environ.get('DEM_TRIAL_DIR',home))/f'case-{index}'
            workspace.mkdir(mode=0o700)
            env['DEM_WORKSPACE']=str(workspace)
            folder=workspace/'projects/dem-studio'
            query=f'¿Podrías hacer {shape} 3D flotando aquí en el chat? Usa el color {color} literal en CSS y déjalo para revisión.'
            try:
                ask(query)
            except AssertionError as exc:
                if not any(tag in exc.args[0] for tag in ('HTTP 429','HTTP 503')):
                    raise
                print('Pausa del proveedor, un reintento en 65 segundos',flush=True)
                time.sleep(65)
                ask(query)
            with sqlite3.connect(folder/'.presence/memory.db') as db:
                raw,todo=db.execute('SELECT data,todo FROM runs ORDER BY seq DESC LIMIT 1').fetchone()
            rec=json.loads(raw)
            assert rec['status']=='pending' and 'Gemini' in rec['provider'],(rec['status'],rec['provider'])
            files=json.loads(todo)['batch']['Files']
            assert len(files)==1 and files[0][0].startswith('modules/')
            source=files[0][1]
            assert '#universe' in source and 'pointer-events:none' in source and color.lower() in source.lower()
            assert source not in proposals
            proposals.add(source)
            syntax=subprocess.run(['node','--input-type=module','--check'],input=source,text=True,capture_output=True,env={'PATH':env['PATH']})
            assert syntax.returncode==0,'Sintaxis inválida'
            print('OK Gemini · propuesta sin ejecutar',shape,'· rondas',rec['rounds'],'· malla', 'mountSurface(' in source,flush=True)
        sys.exit()
    from playwright.sync_api import sync_playwright,expect
    previous=os.getenv('DEM_PREVIOUS_ASSETS')
    if previous:
        for name in ['vision.js','studio.css']:
            shutil.copyfile(Path(previous)/name,folder/name)
        ask('Hola DEM')
        for name in ['vision.js','studio.css']:
            assert (folder/name).read_bytes()==(Path('studio')/name).read_bytes()
        print('OK migración incremental de recursos',flush=True)
    # A customized copy of the old API must survive, yet the audit must work.
    custom=(Path(previous)/'vision.js').read_text() if previous else (folder/'vision.js').read_text().replace('blocked,','')
    custom+='\n// plantilla del usuario\n'
    (folder/'vision.js').write_text(custom)
    (folder/'.versions/v1/vision.js').write_text(custom)
    ask(':activate 1')
    server=ThreadingHTTPServer(('127.0.0.1',0),Provider)
    threading.Thread(target=server.serve_forever,daemon=True).start()
    cfg.write_text(f'[providers.local]\nenabled=true\nmodel="test"\nendpoint="http://127.0.0.1:{server.server_port}"\n')
    with sync_playwright() as pw:
        browser=pw.chromium.launch(**({'executable_path':os.environ['DEM_CHROMIUM']} if os.getenv('DEM_CHROMIUM') else {}))
        page=browser.new_page(viewport=dict(width=360,height=800),has_touch=True)
        q=page.locator
        app=subprocess.Popen([BIN,'--serve','-w','0'],env=env,stdout=subprocess.PIPE,text=True)
        try:
            for _ in range(3): url=app.stdout.readline().strip()
            page.goto(url)
            expect(q('#prompt')).to_be_visible()
            def send(text):
                expect(q('#send')).to_have_attribute('aria-label','Enviar tarea',timeout=16000)
                q('#prompt').fill(text)
                q('#send').click()
                expect(q('#prompt')).to_have_value('')
            a,b=['#'+secrets.token_hex(3).upper() for _ in range(2)]
            send(f'Cambia los colores de la UI a {a} y {b}')
            page.wait_for_function('([a,b])=>DemPalette.sample()?.join().toUpperCase()===[a,b].join()',arg=[a,b],timeout=12000)
            assert not calls
            print('OK colores arbitrarios aplicados en pantalla sin modelo',flush=True)
            send(f'¿Podrías hacer un polígono 3D de {sides} lados flotando aquí en el chat en color {color}?')
            expect(q('#labActivate')).to_be_visible(timeout=18000)
            assert calls and 'composicion' in calls[-1]['contexto']
            q('#labActivate').click()
            expect(q('.run').last).to_contain_text('activado tras superar',timeout=36000)
            root=q(f'[data-dem-module="{ident}"]')
            assert root.evaluate("el=>el.inert&&el.previousElementSibling.id==='universe'&&getComputedStyle(el).pointerEvents==='none'")
            shape=root.locator('i')
            assert shape.evaluate('el=>getComputedStyle(el).clipPath.split(",").length')==sides
            assert shape.evaluate('el=>getComputedStyle(el).backgroundColor')=='rgb(%d, %d, %d)'%tuple(bytes.fromhex(color[1:]))
            assert (folder/'vision.js').read_text()==custom
            print('OK laboratorio con API antigua personalizada, polígono de',sides,'lados y color aleatorio',flush=True)
            for index,(path,sweep) in enumerate([('M0 0 C60 4 10 45 40 56 Q90 70 0 100','revolve'),
                                                  ('M5 18 Q8 68 86 20 L50 75 Z','extrude')]):
                item=dict(name=f'perfil-{index}',surface=dict(path=path,sweep=sweep,depth=22,color=color,motion='float'))
                send(':modulo '+json.dumps(item))
                expect(q('#labActivate')).to_be_visible(timeout=15000)
                q('#labActivate').click()
                expect(q('.run').last).to_contain_text('activado tras superar',timeout=36000)
                art=q(f'[data-dem-module="perfil-{index}"] canvas')
                assert art.evaluate("e=>e.getBoundingClientRect().width>0 && +e.dataset.faces>5")
            print('OK perfiles libres de revolución y extrusión activados',flush=True)
            bad=dict(name='fallo-local',target='#brand',placement='after',code="root.textContent='Test';",test="throw new TypeError('demo is not a function')")
            for message in ['Falló el ensayo','Se evitó repetirlo']:
                send(':modulo '+json.dumps(bad))
                expect(q('#labActivate')).to_be_visible(timeout=15000)
                q('#labActivate').click()
                expect(q('.run').last).to_contain_text(message,timeout=18000)
            assert not (folder/'modules/fallo-local.js').exists()
            print('OK rechazo de una implementación idéntica fallida',flush=True)
        finally:
            app.terminate()
            app.wait(timeout=10)
            browser.close()
            server.shutdown()
