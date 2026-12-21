"""Exercise the actual PNG command. The optional CI bridge accepts only the synthetic crop."""
import base64, http.client, json, os, subprocess, sys, tempfile, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

binary=Path(os.getenv('DEM_TEST_BIN','target/debug/deus-ex-machina')).resolve()
live='--gemini' in sys.argv
crop=Path(sys.argv[1]).read_bytes()
assert crop.startswith(b'\x89PNG\r\n\x1a\n') and len(crop)<160000
encoded=base64.b64encode(crop).decode()
seen=[]
flags=dict(clipped=False,obstructed=False,low_contrast=False)

def evaluate(prompt):
    schema={'type':'object','properties':{key:{'type':'boolean'} for key in flags},'required':list(flags)}
    body={'contents':[{'parts':[{'text':prompt},{'inline_data':{'mime_type':'image/png','data':encoded}}]}],
          'generationConfig':{'responseMimeType':'application/json','responseJsonSchema':schema}}
    for attempt in range(3):
        c=http.client.HTTPSConnection('generativelanguage.googleapis.com',timeout=12)
        try:
            c.request('POST','/v1beta/models/gemini-3.5-flash-lite:generateContent',json.dumps(body),
                      {'Content-Type':'application/json','x-goog-api-key':os.environ['GEMINI_API_KEY']})
            res=c.getresponse()
            raw=res.read(65536)
            if res.status in (429,500,502,503,504) and attempt<2:
                time.sleep(attempt+1)
                continue
            assert res.status==200,res.status
            data=json.loads(raw)['candidates'][0]['content']['parts']
            return json.loads(''.join(p.get('text','') for p in data if not p.get('thought')))
        finally:
            c.close()

class Bridge(BaseHTTPRequestHandler):
    def log_message(self,*args): pass
    def do_POST(self):
        assert self.path=='/v1/chat/completions'
        body=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        prompt,image=body['messages'][0]['content']
        assert image['image_url']['url']=='data:image/png;base64,'+encoded
        assert prompt['text'].startswith('Inspect this UI screenshot')
        report=evaluate(prompt['text']) if live else flags
        seen.append(report)
        data=json.dumps({'choices':[{'message':{'content':json.dumps(report)}}]}).encode()
        self.send_response(200)
        self.send_header('Content-Length',str(len(data)))
        self.end_headers()
        self.wfile.write(data)

with tempfile.TemporaryDirectory() as tmp, ThreadingHTTPServer(('127.0.0.1',0),Bridge) as server:
    threading.Thread(target=server.serve_forever,daemon=True).start()
    env=dict(HOME=tmp,XDG_CONFIG_HOME=tmp+'/cfg',DEM_WORKSPACE=tmp+'/work',PATH=os.environ['PATH'],
             DEM_VISION_PORT=str(server.server_port),DEM_LOCAL_ONLY='1')
    def run(arg):
        return subprocess.run([binary,'-q',':vision '+arg],env=env,capture_output=True,text=True,timeout=55)
    assert run('').returncode==0
    folder=Path(tmp)/'work/projects/principal'
    (folder/'fake.png').write_bytes(b'not an image')
    assert run('imagen fake.png').returncode!=0 and not seen
    (folder/'theme.png').write_bytes(crop)
    assert run('imagen ../theme.png').returncode!=0 and not seen
    result=run('imagen theme.png')
    assert result.returncode==0,result.stderr[:230]
    info=json.loads(result.stdout)
    assert info['advisory'] and info['source']=='local_visual_model' and seen==[info['flags']]
    assert all(isinstance(info['flags'][key],bool) for key in flags)
    print('OK', 'Gemini' if live else 'fixture', 'PNG sintético de Studio',info['flags'])
