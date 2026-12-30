"""Streaming local companion. Input contains only the pair and its language."""
import sys,json,subprocess,hashlib,time
from pathlib import Path
import pyarrow.parquet as pq
binary,assets,data=sys.argv[1:]
pin=Path(__file__).with_name('nx_selection20.json')
assert hashlib.sha256(pin.read_bytes()).hexdigest()=='6580d7ccfa8457d7dfcbe76a1bfca189db7df96e593c0ebb0a94f9020a4debfd'
fixed=json.loads(pin.read_text())
assert hashlib.sha256(Path(data).read_bytes()).hexdigest()==fixed['sha']['es.parquet']
test=pq.read_table(data).to_pylist()
start=time.monotonic()
with subprocess.Popen([binary,'bilingual',assets],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,encoding='utf8') as p:
 def call(a,b):
    p.stdin.write(json.dumps(dict(language='es',a=a,b=b),ensure_ascii=False)+'\n');p.stdin.flush()
    return json.loads(p.stdout.readline())
 warm=call('La casa es roja.','La casa es roja.')
 assert warm.get('answer')=='Sí',warm
 print(json.dumps(dict(first_s=time.monotonic()-start,warm=warm)),flush=True)
 for i in fixed['ids']:
    r=test[i];a,b=r['sentence1'],r['sentence2']
    ans=call(a,b)
    print(json.dumps(dict(i=i,sha=hashlib.sha256((a+'\n'+b).encode()).hexdigest(),gold=r['label'],**ans)),flush=True)
 p.stdin.close()
 assert p.wait(timeout=30)==0
