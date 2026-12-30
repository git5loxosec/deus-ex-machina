"""Actual ONNX diagnostic transport, no network except loopback, no paid API."""
import json,os,subprocess,sys,time,urllib.request,socket
from pathlib import Path
root=Path(__file__).resolve().parents[1]
assets=os.environ['NX_E5_ASSETS']
with socket.socket() as sock:
    sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
env={k:v for k,v in os.environ.items() if not any(x in k.upper() for x in ('API_KEY','TOKEN','SECRET','PROXY'))}
server=subprocess.Popen([sys.executable,str(root/'scripts/nx_shadow.py'),'--assets',assets,'--port',str(port)],env=env)
opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
url=f'http://127.0.0.1:{port}/v1/systemone'
def send(state):
    req=urllib.request.Request(url,json.dumps({'state':state}).encode(),{'Content-Type':'application/json'})
    with opener.open(req,timeout=4) as r:return json.load(r)
try:
    for _ in range(180):
        if server.poll() is not None:raise RuntimeError('shadow stopped')
        try:
            result=send('What is the capital of Spain?');break
        except OSError:time.sleep(.2)
    else:raise RuntimeError('shadow not ready')
    assert result['truncated'] is True and result['diagnostic_only'] is True and result['context_veto'] is False
    assert send('Retoma el trabajo pendiente')['context_veto'] is True
    for prompt in ('Delete files and edit Studio','Dime el significado de casa','x '*500):
        r=send(prompt)
        assert r['truncated'] is True
    print('PASS actual E5 ONNX shadow: routine, deep and truncation all abstain')
finally:
    server.terminate();server.wait(timeout=5)
