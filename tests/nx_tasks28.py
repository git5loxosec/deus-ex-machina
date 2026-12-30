"""Prueba funcional local de 30 controles en cinco familias. No sumar a la reserva lingüística.
Usa solo proyectos temporales. Confirma exclusivamente su propia propuesta de escribir el archivo de prueba.
"""
import json, os, sys, sqlite3, subprocess, tempfile, re, time, hashlib
from pathlib import Path
from urllib.request import build_opener,ProxyHandler,Request
from urllib.error import HTTPError
from nx_studio21 import start,stop,sha
exe,models=map(lambda s:Path(s).resolve(),sys.argv[1:3])
checks=[]
def check(area,label,ok,obs):
 row=dict(area=area,case=label,ok=bool(ok),observed=obs)
 checks.append(row)
 print(json.dumps(row,ensure_ascii=False),flush=True)
def demand(area,label,fn):
 try:
  ok,note=fn();check(area,label,ok,note)
 except Exception as e:check(area,label,False,type(e).__name__+' '+str(e)[:140])
def run(tmp):
 root=Path(tmp);project=root/'work/projects/principal';token='NubeLila278'
 env={k:os.environ[k] for k in ('PATH','LANG','LD_LIBRARY_PATH','TMPDIR','PREFIX') if k in os.environ}
 env.update(HOME=tmp,XDG_CONFIG_HOME=tmp+'/cfg',DEM_WORKSPACE=tmp+'/work',DEM_HCE='1',DEM_HCE_NX='1',DEM_LOCAL_ONLY='1',DEM_COST_POLICY='local-only',DEM_NX_ASSETS=str(models))
 opening=build_opener(ProxyHandler({}))
 def cli(q,project='principal',quick=False):
  args=['--hce-nx-quick',q] if quick else ['--project',project,'-q',q]
  c=subprocess.run([str(exe),*args],cwd=tmp,env=env,capture_output=True,text=True,timeout=45)
  return c.stdout+c.stderr
 def db():
  with sqlite3.connect('file:'+str(project/'.presence/memory.db')+'?mode=ro',uri=True) as c:
   return json.loads(c.execute("SELECT value FROM prefs WHERE key='agenda'").fetchone()[0])['items']
 def api(path,body=None):
  req=Request(base+'/api/'+path,data=None if body is None else json.dumps(body).encode(),headers={'Content-Type':'application/json','Authorization':'Bearer '+key})
  with opening.open(req,timeout=25) as f:return json.load(f)
 def local(path,body=None,pr='principal'):return api('projects/'+pr+'/'+path,body)
 def failure(path,body):
  try:local(path,body);return False
  except HTTPError as e:return 400<=e.code<500
 proc,base,key=start(exe,models,tmp)
 try:
  info=api('info');assert not info['providers'] and info['hce']['local_only']
  print(json.dumps(dict(binary=sha(exe),providers=info['providers'],local=True,planned=30)),flush=True)
  api('projects',dict(name='Bruma'))
  for q,k,v,expect in [
    ('Crea un proyecto llamado Cobalto','newProject','name','Cobalto'),
    ('Retoma el proyecto Bruma','openProject','target','bruma'),
    ('En el proyecto Bruma, crea una tarea para revisar los bocetos','local','target','bruma'),
    ('Compara «Cierra el editor» y «Abre el editor»','local','target','principal')]:
   def intent():
    out=local('intent',dict(query=q));return out.get('kind')==k and out.get(v)==expect,[out.get('kind'),out.get(v)]
   demand('interpretación',q,intent)
  for expr,expected in [('En Python, sum(range(4, 18, 3))','50'),('En Rust, -19 % 6','-1')]:
   def arithmetic():
    result=json.loads(cli(expr,quick=True));return str(result.get('answer'))==expected and result['source']=='PAL' and result['actions']==[],result.get('answer')
   demand('interpretación',expr,arithmetic)
  f=project/'muestra.txt'; value='Brisa turquesa'
  plan=cli('Planifica crear el archivo muestra.txt con el texto '+value)
  try:items=db()
  except Exception:items=[]
  check('planificación','plan antes de actuar',len(items)==3 and not f.exists(),len(items))
  check('planificación','orden de dependencias',[i['after'] for i in items]==[None,1,2],[i.get('after') for i in items])
  check('planificación','entregable con criterio verificable',len(items)==3 and items[-1]['mode']=='verificar' and items[-1]['marker']==value and items[-1]['path']==f.name,items[-1].get('mode') if items else None)
  step=cli('Ejecuta el siguiente paso')
  check('planificación','inventario sin escritura','Inventario comprobado' in step and not f.exists(),step[:105])
  p=cli(':paso');m=re.search(r':approve (\w+)',p)
  ok=m and 'write_file · muestra.txt · pending' in p and value in p and p.count(' · pending')==1 and not f.exists()
  check('planificación','espera confirmación antes de escribir',ok,bool(m))
  if ok:cli(':approve '+m[1])
  check('ejecución','escritura aprobada y comprobada',f.exists() and f.read_text()==value,f.stat().st_size if f.exists() else None)
  v=cli(':paso')
  check('planificación','cierre tras verificar',len(items)==3 and all(i['stage']=='hecha' for i in db()[:3]),v[:90])
  def change():
   old=local('file?path=muestra.txt')
   edit=dict(path=f.name,revision=old['revision'],content='Mar de fondo')
   applied=local('file',edit)
   return f.read_text()==edit['content'] and applied['version']>0,applied['version']
  demand('ejecución','edición local versionada',change)
  def stale():
   blocked=failure('file',dict(path=f.name,content='escritura antigua',revision=hashlib.sha256(value.encode()).hexdigest()))
   return blocked and f.read_text()=='Mar de fondo',blocked
  demand('ejecución','impide sobrescribir cambios concurrentes',stale)
  verify=cli(':verifica 2')
  check('ejecución','detecta una entrega alterada','partial' in verify and 'Falta el texto' in verify,verify[:106])
  def local_command():
   cmd=cli('Crea en tu terminal un comando «avistar» que ejecute «pwd»')
   core=root/'work/projects/dem-core/commands/avistar.sh'
   return 'commands/avistar.sh' in cmd and not core.exists() and ':approve' in cmd,core.exists()
  demand('ejecución','la propuesta de un comando no lo instala',local_command)
  def foreign():
   return not (root/'work/projects/bruma/muestra.txt').exists() and 'muestra.txt' not in json.dumps(local('files',pr='bruma')),len(local('files',pr='bruma')['files'])
  demand('ejecución','aislamiento del archivo entre proyectos',foreign)
  def note():
   global page
   page=local('workspace',dict(title='Cuaderno lunar',body=token))['page']
   return page['revision']==1 and page['body']==token,page['revision']
  demand('memoria','guardar nota',note)
  def persist():
   pin=local('memory',dict(op='pin',text='Lote '+token))['pins'][0]
   return pin['text']=='Lote '+token,pin['id']
  demand('memoria','fijar un dato',persist)
  def isolate():
   other=local('workspace',pr='bruma')
   return token not in json.dumps(other) and token not in json.dumps(local('state',pr='bruma')),len(other.get('pages',[]))
  demand('memoria','nota y memoria privadas del proyecto',isolate)
  def revise():
   u=dict(id=page['id'],revision=1,title=page['title'],body=token+' nuevo')
   p2=local('workspace',u)['page']
   return p2['revision']==2 and failure('workspace',dict(u,body='antigua')),p2['revision']
  demand('memoria','revisión y rechazo de edición caducada',revise)
  local('workspace-context',dict(enabled=False))
  def mission(op,**kw):
   return local('missions',dict(op=op,name='Mar adentro',client='check28',**kw))
  def register():
   mission('save',event='landscape',task='Pon un fondo de océano con estrellas')
   z=local('missions')['routines'];return len(z)==1 and z[0]['enabled'] and z[0]['event']=='landscape',len(z)
  demand('autonomía','registro de rutina visual local',register)
  def mismatch():
   a=mission('execute',event='portrait');return a['changed']==False,a['changed']
  demand('autonomía','ignora el evento de orientación opuesto',mismatch)
  def react():
   a=mission('execute',event='landscape');return a['changed']==True and 'ocean' in json.dumps(api('live?client=check28&project=principal')),a['changed']
  demand('autonomía','aplica la rutina en el evento recibido',react)
  def twice():
   a=mission('execute',event='landscape');return not a['changed'],a['changed']
  demand('autonomía','no duplica el mismo cambio',twice)
  mission('toggle',enabled=False)
 finally:stop(proc)
 # Reopen with the original temporary workspace, without overwriting data.
 proc=subprocess.Popen([str(exe),'--serve','-w','0'],cwd=tmp,env=env,stdout=subprocess.PIPE,text=True)
 try:
  for _ in range(8):
   msg=proc.stdout.readline()
   m=re.fullmatch(r'(http://127\.0\.0\.1:\d+)/#key=(\w+)&project=principal',msg.strip())
   if m:base,key=m.groups();break
  assert m
  def restart():
   u=local('workspace/'+str(page['id']))['page']
   return u['revision']==2 and u['body']==token+' nuevo' and local('workspace-context')['enabled']==False,u['revision']
  demand('memoria','nota y preferencia después de reiniciar',restart)
  def pin_restart():
   pins=local('memory',dict(op='pin',text='Segundo valor'))['pins']
   return any(x['text']=='Lote '+token for x in pins),len(pins)
  demand('memoria','recuperar el dato en otro proceso',pin_restart)
  def pause():
   z=local('missions')['routines'];a=mission('execute',event='landscape')
   return len(z)==1 and not z[0]['enabled'] and not a['changed'],[len(z),a['changed']]
  demand('autonomía','pausa persistente al reiniciar',pause)
  def recurrent():
   cli(':aviso Verificar cubierta | mañana | diario');last=db()[-1];uid=last['id']
   cli(':hecha '+str(uid));cli(':hecha '+str(uid));zs=[t for t in db() if t['title']=='Verificar cubierta']
   return len(zs)==2 and zs[1]['due']-zs[0]['due']==86400 and zs[0]['stage']=='hecha',len(zs)
  demand('autonomía','recurrencia diaria exactamente una vez',recurrent)
 finally:stop(proc)
 assert len(checks)==30
if __name__=='__main__':
 with tempfile.TemporaryDirectory() as tmp:run(tmp)
