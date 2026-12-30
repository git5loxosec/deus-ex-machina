from pathlib import Path
import sys,os,tempfile,json,time,statistics

from nx_studio21 import start,stop
from nx_bench29 import Client
old,new,models=[Path(x).resolve() for x in sys.argv[1:]]
if not __debug__:raise SystemExit('Activa las comprobaciones de Python')
for version in ('30','33','33','30','33','30','30','33'):
 with tempfile.TemporaryDirectory() as temp:
  p,url,key=start(old if version=='30' else new,models,temp)
  try:
   c=Client(url,key)
   q='Traduce al inglés: La casa es roja.'
   path='projects/principal/'
   j=c.api(path+'chat',{'query':q})
   for _ in range(600):
    state=c.api(path+'state')
    r=next((v for v in state['runs'] if v['id']==j['run']),None)
    if r and r['status']=='done':break
    time.sleep(.045)
   assert 'red' in r['reply'] and r['steps']==[] and r['provider']=='Local'
   print(json.dumps(dict(version=version,ms=r['elapsed_ms'],rss_kb=state['info']['rss_kb'])),flush=True)
  finally:stop(p)
