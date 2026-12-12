"""Compara los bytes del estado completo y los de una consulta sin cambios, en loopback."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from urllib.parse import urlencode
from urllib.request import Request, urlopen

binary = Path(sys.argv[1] if len(sys.argv)>1 else 'bin/linux-x86_64/dem').resolve()
with tempfile.TemporaryDirectory() as home:
    env=dict(os.environ,HOME=home,DEM_WORKSPACE=home+'/work',XDG_CONFIG_HOME=home+'/cfg')
    for family in ['GEMINI','MIMO','DEEPSEEK','OPENAI']:
        env.pop(family+'_API_KEY',None)
    def cli(text):
        subprocess.run([binary,'-q',text],env=env,check=True,timeout=10,capture_output=True)
    for _ in range(12):
        cli(':status')
    proc=subprocess.Popen([binary,'--serve','-w','0'],env=env,stdout=subprocess.PIPE,text=True)
    try:
        for _ in range(3):
            link=proc.stdout.readline().strip()
        origin,token=link.split('/#key=')
        assert origin.startswith('http://127.0.0.1:')
        def state(cursor=None):
            url=origin+'/api/projects/principal/state'
            if cursor:
                url+='?'+urlencode({'cursor':cursor})
            with urlopen(Request(url,headers={'Authorization':'Bearer '+token.split('&')[0]}),timeout=5) as response:
                raw=response.read()
                return json.loads(raw),len(raw)
        first,full=state()
        idle,small=state(first['cursor'])
        assert len(first['runs'])==12 and idle.get('idle') and 'runs' not in idle and small<full
        cli(':remember La obra es de color naranja')
        updated,_=state(first['cursor'])
        assert updated['cursor']!=first['cursor'] and 'naranja' in updated['pins'][0]['text']
        print(f'12 tareas · estado completo {full} bytes · sin cambios {small} bytes · reducción {(1-small/full)*100:.1f}%')
        print('OK · una nota en la terminal invalida el estado anterior')
    finally:
        proc.terminate()
        proc.wait(timeout=5)
