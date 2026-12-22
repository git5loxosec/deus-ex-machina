"""Mide el servidor local con 4000 turnos sintéticos. No usa el proyecto del usuario."""
from pathlib import Path
import http.client
import json
import os
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import time
from urllib.parse import urlsplit

binary=Path(sys.argv[1] if len(sys.argv)>1 else 'target/release/deus-ex-machina').resolve()
with tempfile.TemporaryDirectory() as work:
    env={k:v for k,v in os.environ.items() if k in ('PATH','LANG','LD_LIBRARY_PATH','TZ','TERM')}
    env.update(HOME=work, XDG_CONFIG_HOME=work+'/cfg', DEM_WORKSPACE=work+'/work')
    subprocess.run([binary,'-q','Hola'],capture_output=True,env=env,check=True)
    path=Path(work)/'work/projects/principal/.presence/memory.db'
    with sqlite3.connect(path) as db:
        db.execute("DELETE FROM prefs WHERE key='journal44'")
        db.execute("DELETE FROM runs")
        for i in range(4000):
            key=f'{i:020x}'
            row=dict(id=key,prompt=f'Tarea {i}',status='done',goal='Resumen',reply='Texto de ejemplo. '*(885 if i>3987 else 7))
            db.execute('INSERT INTO runs(id,data) VALUES(?,?)',(key,json.dumps(row)))
    proc=subprocess.Popen([binary,'--serve','-w','0'],env=env,stdout=subprocess.PIPE,text=True)
    try:
        for _ in range(3):
            url=urlsplit(proc.stdout.readline().strip())
        conn=http.client.HTTPConnection(url.netloc,timeout=25)
        headers={'Authorization':'Bearer '+url.fragment.split('key=')[1].split('&')[0]}
        def get(route):
            conn.request('GET','/api/projects/principal/'+route,headers=headers)
            res=conn.getresponse()
            assert res.status==200
            return res.read()
        main=json.loads(get('state'))
        assert len(main['runs'])==12
        print(f"Historial · 4000 turnos · RSS del proceso tras primera página {main['info']['rss_kb']} KiB")
        for key,route in [('reposo','state?cursor='+main['cursor']),('recientes','state'),('antiguos','state?before='+format(14,'020x')),('pendientes','journal?section=open'),('pagina','journal?section=all&before=15')]:
            raw=get(route)
            obj=json.loads(raw)
            if key=='reposo':assert obj['idle']
            if key=='antiguos':assert obj['runs'][-1]['prompt']=='Tarea 13'
            if key=='pagina':assert obj['items'][0]['seq']==14
            times=[]
            for _ in range(65):
                start=time.perf_counter_ns()
                get(route)
                times.append((time.perf_counter_ns()-start)/1e6)
            print(f'{key} {len(raw)} bytes   mediana {statistics.median(times):.3f} ms   p95 {sorted(times)[61]:.3f} ms')
    finally:
        if proc.poll() is None:
            proc.terminate()
        proc.wait(8)
