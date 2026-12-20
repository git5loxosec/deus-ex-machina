"""Prueba integral sin red externa. Inicia dos servidores de prueba en loopback."""
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.request import Request,urlopen

BIN=os.getenv('DEM_TEST_BIN','target/debug/deus-ex-machina')
seen=[]
class Models(BaseHTTPRequestHandler):
    def log_message(self,*args): pass
    def do_POST(self):
        body=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        if self.path.endswith(':generateContent'):
            family='gemini'
            text=body['contents'][0]['parts'][0]['text']
        elif self.path.endswith('generate'):
            family='local'
            text=body['prompt']
        else:
            family=body['model']
            text=body['messages'][-1]['content']
        seen.append((family,text))
        query=json.loads(text)
        task=query.get('peticion','')
        steps=query.get('resultados_recientes',[])
        plan={'goal':'Prueba de modelo','answer':'Respuesta de prueba','actions':[]}
        if task=='Solo una propuesta de Bash':
            plan.update(actions=[dict(tool='run_shell',command='printf LOCAL_OUTPUT')],more=True)
        if task=='Construye la página turquesa':
            if not steps:
                plan.update(actions=[dict(tool='read_file',path='index.html')])
            elif steps[0]['tool']=='read_file':
                plan.update(actions=[dict(tool='patch_file',path='index.html',find='azul',replace='turquesa')],more=True)
            elif steps[0]['tool']=='patch_file':
                plan.update(actions=[dict(tool='check',path='index.html',contains='turquesa')])
            else:
                plan.update(answer='Color verificado.')
        if task=='Rechazo de prueba':
            plan.update(actions=[dict(tool='write_file',path='unused.txt',content='NUNCA')])
        raw=json.dumps(plan)
        data=json.dumps({'response':raw,'candidates':[{'content':{'parts':[{'text':raw}]}}],
                         'choices':[{'message':{'content':raw}}]}).encode()
        self.send_response(200)
        self.send_header('Content-Type','application/json')
        self.send_header('Content-Length',str(len(data)))
        self.end_headers()
        self.wfile.write(data)

with tempfile.TemporaryDirectory() as h:
    root=Path(h)
    env={**os.environ,'HOME':h,'XDG_CONFIG_HOME':h+'/.config','DEM_WORKSPACE':h+'/workspace','NO_PROXY':'127.0.0.1'}
    for family in ['GEMINI','MIMO','DEEPSEEK','OPENAI']:env.pop(family+'_API_KEY',None)
    mock=ThreadingHTTPServer(('127.0.0.1',0),Models)
    threading.Thread(target=mock.serve_forever,daemon=True).start()
    cfg=root/'.config/dem/config.toml'
    cfg.parent.mkdir(parents=True)
    placeholder="test-only"
    def configure(names):
        cfg.write_text('[agent]\nmode="fallback"\n'+''.join(
            f'[providers.{name}]\nenabled=true\napi_key="{placeholder}"\nmodel="{name}"\nendpoint="http://127.0.0.1:{mock.server_port}"\n'
            for name in names))
    def cli(query,*args,ok=True):
        p=subprocess.run([BIN,*args,'-q',query],env=env,capture_output=True,text=True,timeout=12)
        assert (p.returncode==0)==ok,(query,p.stdout,p.stderr)
        return p.stdout
    configure(['local'])
    cli(':remember Máximo dos colores')
    cli('Mi proyecto se llama Faro')
    cli(':run pwd')
    ticket=re.search(r':approve (\w+)',cli(':pending'))[1]
    cli(':approve '+ticket)
    cli(':approve '+ticket,ok=False)
    assert len(seen)==1
    def start():
        global proc,base,auth
        proc=subprocess.Popen([BIN,'--serve','-w','0'],env=env,text=True,stdout=subprocess.PIPE)
        for _ in range(3):
            link=proc.stdout.readline().strip()
        base,auth=re.search(r'(http://127.0.0.1:\d+)/#key=(\w+)',link).groups()
    def stop():
        proc.terminate()
        proc.wait(timeout=5)
    def api(path,body=None):
        req=Request(base+'/api/projects/principal/'+path,data=json.dumps(body).encode() if body is not None else None,
                    headers={'Authorization':'Bearer '+auth,'Content-Type':'application/json'})
        with urlopen(req,timeout=5) as r:return json.load(r)
    def latest(status):
        for _ in range(120):
            r=api('state')['runs'][-1]
            if r['status']==status:return r
            if r['status']=='failed':break
            time.sleep(.04)
        raise AssertionError(r)
    start()
    try:
        api('file',{'path':'index.html','revision':'new','content':'<p>azul</p>'})
        api('chat',{'query':'Construye la página turquesa'})
        r=latest('pending')
        assert r['steps'][0]['tool']=='read_file' and 'turquesa' in r['steps'][-1]['output']
        assert 'Faro' in seen[-1][1] and 'Máximo dos colores' in seen[-1][1]
        assert api('file?path=index.html')['content']=='<p>azul</p>'
        stop()
        start()
        assert latest('pending')['id']==r['id']
        api('decision',dict(yes=True,ticket=r['ticket']))
        r=latest('done')
        assert r['rounds']==4 and r['version']==2 and r['reply']=='Color verificado.',r
        print(f"Plan simulado · {r['rounds']} rondas · {r['context_chars']} caracteres de contexto · {r['elapsed_ms']} ms")
        assert api('file?path=index.html')['content']=='<p>turquesa</p>'
        assert api('file?path=index.html&version=1')['content']=='<p>azul</p>'
        # Compare two actual, verified agent runs, not injected history rows.
        baseline=json.loads(cli(':evolucion base'))
        assert baseline['verified']>=1,baseline
        current=api('file?path=index.html')
        api('file',{'path':'index.html','revision':current['revision'],'content':'<p>azul</p>'})
        api('chat',{'query':'Construye la página turquesa'})
        repeated=latest('pending')
        assert repeated['id']!=r['id'],repeated
        api('decision',dict(yes=True,ticket=repeated['ticket']))
        repeated=latest('done')
        assert repeated['reply']=='Color verificado.'
        assert api('file?path=index.html')['content']=='<p>turquesa</p>'
        comparison=json.loads(cli(':evolucion comparar'))
        assert comparison['status']=='no_regression_observed',comparison
        assert (comparison['matched'],comparison['unchanged'],comparison['performance_pairs'])==(1,1,1),comparison
        assert comparison['rounds']=={'baseline':4,'candidate':4},comparison
        print('OK · Evolution: dos ejecuciones reales del agente con modelo simulado, comprobación y métricas comparables')
        api('chat',dict(query='Rechazo de prueba'))
        r=latest('pending')
        cli(':reject '+r['ticket'])
        latest('rejected')
        assert not (root/'workspace/projects/principal/unused.txt').exists()
        api('chat',dict(query='Solo una propuesta de Bash'))
        r=latest('pending')
        api('decision',dict(yes=True,share=False,ticket=r['ticket']))
        assert 'LOCAL_OUTPUT' in latest('done')['steps'][-1]['output']
        cli('Otra consulta')
        assert 'LOCAL_OUTPUT' not in seen[-1][1]
        api('chat',dict(query=':run sleep 8'))
        r=latest('pending')
        api('decision',dict(yes=True,ticket=r['ticket']))
        latest('running')
        api('stop',{})
        latest('stopped')
        cli(':studio')
        studio=root/'workspace/projects/dem-studio/studio.css'
        studio.write_text('body{color:red}')
        cli(':activate 1','--project','dem-studio')
        assert 'color-scheme' in urlopen(base+'/studio.css').read().decode()
        cli(':reset-ui')
        print('OK · contexto, rechazo, cuatro rondas, persistencia, versiones, parada y salida privada')
    finally:
        stop()
    names=['gemini','deepseek','mimo','openai','local']
    for name in names:
        configure([name])
        assert 'Respuesta de prueba' in cli('Comprueba el adaptador')
        assert seen[-1][0]==name
    configure(names)
    n=len(seen)
    assert 'Respuesta de prueba' in cli('Prueba de consenso','-m','ensemble')
    assert len(seen)-n==6
    mock.shutdown()
    print('OK · cinco adaptadores y síntesis del conjunto mediante servidor simulado')
