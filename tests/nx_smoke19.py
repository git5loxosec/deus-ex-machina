"""Use the same local classifier for a CLI review regression."""
import sys,json,subprocess
from pathlib import Path
cmd=[sys.executable,str(Path(__file__).resolve().parents[1]/'scripts/hce-local.py'),'bilingual','--assets',sys.argv[1],'--mode','hybrid','--review-facts']
tests=[
    {'a':'El teatro está en Madrid.','b':'El teatro está en Lima.','language':'es'},
    {'a':'El teatro está en Madrid.','b':'El teatro está en Madrid.','language':'es'}]
p=subprocess.run(cmd,text=True,input=''.join(json.dumps(t)+'\n' for t in tests),capture_output=True,timeout=240,check=True)
outs=[json.loads(x) for x in p.stdout.splitlines()]
assert outs[0]['answer'] is None and outs[0]['review_reasons']==['name']
assert not outs[1]['requires_review'] and outs[1]['answer']=='Sí'
assert all(x['actions']==[] for x in outs)
print(json.dumps(outs,ensure_ascii=False))
