"""Time to first *comparison* in new Studio processes with the same demand history.
AABB-type bias is avoided by alternating which executable goes first.
No reuse of answers, OS file cache is not flushed, diagnostics are isolated.
"""
import os,sys,tempfile,subprocess,time,json,statistics
from pathlib import Path
import termux41 as m
v40,v41,models=(Path(a).resolve() for a in sys.argv[1:])
def trial(home,version):
    work=home/'work';work.mkdir(exist_ok=True)
    cfg=home/'cfg/dem';cfg.mkdir(exist_ok=True,parents=True)
    (cfg/'config.toml').write_text('[providers]\n')
    env=m.runtime_env()
    env.update(HOME=str(home),XDG_CONFIG_HOME=str(home/'cfg'),DEM_WORKSPACE=str(work),DEM_NX_ASSETS=str(models),
      DEM_LOCAL_ONLY='1',DEM_COST_POLICY='local-only',DEM_HCE='1',DEM_HCE_NX='1',TOKENIZERS_PARALLELISM='false',
      DEM_NX_PROFILE41=str(cfg/'dem41-stages.json'),DEM_NX_LANGUAGE_START='1',DEM_NX_THERMAL='0',
      DEM_NX_AFFINITY='1',DEM_NX_IDLE40='1',DEM_NX_REUSE='0')
    start=time.monotonic()
    p=subprocess.Popen([str(v41 if version==41 else v40),'--serve','-w','0'],env=env,cwd=home,stdin=subprocess.DEVNULL,stdout=subprocess.PIPE)
    try:
        api=m.Studio(p,version)
        r=api.query(m.cases[2])
        ms=round((time.monotonic()-start)*1000,3)
        assert r['ok']
        info=api.counters()
        return dict(version=version,latency=ms,answer=r['output_sha256'],loaded=info['loaded'],first=info.get('first41'),hints=info.get('hints41'))
    finally:
        p.terminate();p.wait(10)
        assert p.returncode==0
with tempfile.TemporaryDirectory() as tmp:
    paths={k:Path(tmp)/str(k) for k in (40,41)}
    for path in paths.values():path.mkdir()
    rows=[]
    for i in range(9):
        rows.append([trial(paths[k],k) for k in ((40,41) if not i%2 else (41,40))])
        print('pair',i+1,file=sys.stderr,flush=True)
    assert len({r['answer'] for row in rows for r in row})==1
    assert all(r['first']=='e5' for row in rows[3:] for r in row if r['version']==41)
    print(json.dumps(dict(training=rows[:3],measured=rows[3:],median={str(v):statistics.median(r['latency'] for row in rows[3:] for r in row if r['version']==v) for v in (40,41)})))
