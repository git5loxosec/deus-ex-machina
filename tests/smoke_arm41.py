"""Usage: python smoke_arm41.py /path/to/android-qemu-wrapper /path/to/dem /path/to/models"""
import os,sys,tempfile,subprocess,json
from pathlib import Path
import termux41 as m
wrapper,dem,models=[str(Path(x).resolve()) for x in sys.argv[1:]]
with tempfile.TemporaryDirectory() as tmp:
 d=Path(tmp);(d/'cfg/dem').mkdir(parents=True);(d/'cfg/dem/config.toml').write_text('[providers]\n');(d/'work').mkdir()
 env=dict(PATH=os.environ['PATH'],HOME=tmp,XDG_CONFIG_HOME=tmp+'/cfg', DEM_WORKSPACE=tmp+'/work', DEM_NX_ASSETS=models, DEM_LOCAL_ONLY='1', DEM_COST_POLICY='local-only',DEM_HCE='1', DEM_HCE_NX='1', TOKENIZERS_PARALLELISM='false', DEM_NX_LANGUAGE_START='1', DEM_NX_THERMAL='0', DEM_NX_AFFINITY='1', DEM_NX_REUSE='1')
 p=subprocess.Popen([wrapper,dem,'--serve','-w','0'],stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,env=env,cwd=tmp)
 try:
  api=m.Studio(p,41)
  for i in [1,1,0,2,3,1]:
   r=api.query(m.cases[i]);print(i,r['ok'],r['answer_sha256'],flush=True);assert r['ok']
  assert api.counters()['inference']['mt_hits']>0
  print('PASS ARM64')
 finally:
  p.terminate();p.wait(10)
