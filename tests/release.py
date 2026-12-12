"""Prueba optativa de instalación. Crea y reemplaza únicamente el dem de un directorio temporal."""
import hashlib,json,os,shutil,subprocess,tempfile
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request,urlopen

def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()
with tempfile.TemporaryDirectory() as h:
    root=Path(h)
    base=Path(os.environ.get('DEM_TEST_BIN','bin/linux-x86_64/dem')).resolve()
    target=root/'local/bin/dem'
    target.parent.mkdir(parents=True)
    shutil.copy2(base,target)
    target.chmod(0o755)
    if target.stat().st_size>64*1024*1024:subprocess.run(['strip',target],check=True)
    initial=sha(target)
    env=dict(os.environ,DEM_BIN_DIR=str(target.parent),XDG_CONFIG_HOME=h+'/cfg',DEM_WORKSPACE=h+'/work',NO_PROXY='127.0.0.1')
    for family in ['GEMINI','MIMO','DEEPSEEK','OPENAI']:env.pop(family+'_API_KEY',None)
    def cli(text,project='principal'):
        return subprocess.check_output([target,'--project',project,'-q',text],env=env,text=True,timeout=2450)
    cli(':source')
    core=root/'work/projects/dem-core'
    code=core/'src/presence.rs'
    old=code.read_text()
    assert 'Estado de la presencia' in old
    code.write_text(old.replace('Estado de la presencia','Verificación local de la instalación'))
    print('Prueba de compilación temporal iniciada.',flush=True)
    assert '[pending]' in cli(':core release','dem-core')
    pending=cli(':pending','dem-core')
    result=cli(':approve '+pending.split(':approve ')[-1].split()[0],'dem-core')
    assert 'exit=0' in result and 'test result: ok' in result
    assert sha(target)==initial
    print('OK · Suite y compilación optimizada. Se conserva la instalación anterior.',flush=True)
    proc=subprocess.Popen([target,'--serve','-w','0'],env=env,stdout=subprocess.PIPE,text=True)
    try:
        for _ in range(3):link=proc.stdout.readline().strip()
        origin,auth=link.split('/#key=')
        auth=auth.split('&')[0]
        def api(path,body=None):
            req=Request(origin+'/api/'+path,headers={'Authorization':'Bearer '+auth,'Content-Type':'application/json'},data=json.dumps(body).encode() if body else None)
            with urlopen(req,timeout=12) as response:return json.load(response)
        run=api('projects/dem-core/state')['runs'][-1]
        plan=api('core/install',{'run':run['id']})
        assert plan['old']==initial and plan['new']==sha(core/'target/release/deus-ex-machina')
        try:
            api('core/install',{'run':run['id'],'confirm':'erróneo'})
            raise AssertionError('Se aceptó un plan distinto')
        except HTTPError as e:assert e.code==400
        assert sha(target)==initial
        code.write_text(old)
        try:
            api('core/install',{'run':run['id'],'confirm':plan['proof']})
            raise AssertionError('Se aceptó una revisión obsoleta')
        except HTTPError as e:assert e.code==400
        code.write_text(old.replace('Estado de la presencia','Verificación local de la instalación'))
        assert api('core/install',{'run':run['id'],'confirm':plan['proof']})['installed']
        assert api('info')['version'] and sha(Path(plan['backup']))==initial and sha(target)==plan['new']
        print('OK · Comprobación de huellas, activación y respaldo.',flush=True)
    finally:
        proc.terminate()
        proc.wait(timeout=5)
    assert 'Verificación local de la instalación' in cli(':status')
    print('OK · El proceso nuevo usa el código modificado.',flush=True)
