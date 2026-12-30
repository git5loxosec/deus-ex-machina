"""Behavioural guard tests. Synthetic, excluded from accuracy measurements."""
import json,sys,tempfile,time,urllib.request
from pathlib import Path
from nx_studio21 import start,stop
cases=[
 ('role','Sofía ayudó a Martín.','Martín ayudó a Sofía.','No,'),
 ('change_city','El festival se celebra en Caguas.','El festival se celebra en Carolina.','No,'),
 ('change_unit','La estación recibió 200 informes este mes.','La estación recibió 201 informes este mes.','No,'),
 ('literal','Abre el archivo `ventas.csv`.','Abre el archivo `ventas.xls`.','No,'),
 ('negation','Esta tarea es automática.','Esta tarea no es automática.','No,'),
 ('neg_scope','Viaja sin permiso.','Tiene permiso para viajar.','Detecté'),
 ('score','El resultado del partido fue 6-4.','El resultado del partido fue 6 -- 4.','Sí,'),
 ('clock','La clase empieza a las 09:30.','La clase empieza a las 9:30.','Sí,'),
 ('accent','El autor del informe se llama José Martínez.','El autor del informe se llama Jose Martinez.','Sí,'),
 ('alias','El equipo del instituto colaboró con la Universidad de Harvard.','El equipo del instituto colaboró con la University de Harvard.','Sí,'),
 ('n_tilde','El informe está firmado por Carlos Pena.','El informe está firmado por Carlos Peña.','!Sí,'),
 ('contrast','El evento se celebró ayer.','El evento se celebró hoy.','No,'),
 ('format','Ejecuta `tool --a`.','Ejecuta `tool --b`.','!Sí,'),
 ('scale','La distancia fue de 2,5 kilómetros.','La distancia fue de 25 kilómetros.','!Sí,'),
]
def main():
 exe,assets=(Path(x).resolve() for x in sys.argv[1:3])
 opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
 failed=[]
 with tempfile.TemporaryDirectory() as d:
  proc,base,key=start(exe,assets,d)
  def api(path,body=None):
   req=urllib.request.Request(base+'/api/projects/principal/'+path,data=json.dumps(body,ensure_ascii=False).encode() if body else None,headers={'Content-Type':'application/json','Authorization':'Bearer '+key})
   with opener.open(req,timeout=35) as f:return json.load(f)
  try:
   for label,a,b,expected in cases:
    q=':comparar '+a+' || '+b
    j=api('chat',dict(query=q));t=time.monotonic()
    while time.monotonic()-t<150:
     r=next((r for r in api('state')['runs'] if r['id']==j['run']),None)
     if r and r['status'] in ('done','failed','stopped'):break
     time.sleep(.12)
    else:raise TimeoutError(label)
    assert r['prompt']==q and not r['steps'] and r['provider']=='Local'
    ok=(not r['reply'].startswith(expected[1:]) if expected.startswith('!') else r['reply'].startswith(expected)) and r['status']=='done'
    if not ok:failed.append(label)
    print(json.dumps(dict(label=label,expected=expected,ok=ok,reply=r['reply'],actions=len(r['steps'])),ensure_ascii=False),flush=True)
  finally:stop(proc)
 assert not failed,failed
if __name__=='__main__':main()
