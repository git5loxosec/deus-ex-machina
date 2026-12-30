from pathlib import Path
import hashlib,zipfile,sys,shutil
root=Path(__file__).resolve().parents[2]
src=root/'src'
def sha(x):return hashlib.sha256(x).hexdigest()
def put(name,x,exe=False):
 i=zipfile.ZipInfo(name);i.create_system=3;i.external_attr=(0o100755 if exe else 0o100644)<<16
 z.writestr(i,x,zipfile.ZIP_DEFLATED,2)
assets=(root/'base/SHA256SUMS').read_text().splitlines()[6:]
assert len(assets)==13
if sys.argv[1]=='assets':
 with zipfile.ZipFile(root/'assets.zip','w') as z:
  for row in assets:
   h,n=row.split();x=(root/'base'/n).read_bytes();assert sha(x)==h;put(n,x)
 sys.exit()
out=Path(sys.argv[1]);shutil.copyfile(root/'assets.zip',out)
with zipfile.ZipFile(out,'a') as z:
 files={'dem':root/'b/android/dem','eco39':root/'b/android/eco39','evaluar.py':src/'tests/termux41.py','ref38':root/'base/dem'}
 data={n:p.read_bytes() for n,p in files.items()}
 data['protocolo.py']=(src/'tests/test_termux41.py').read_bytes()
 data['abrir.sh']=(src/'scripts/abrir41.sh').read_text().replace('ENGINE_SHA',sha(data['dem'])).replace('ORT_SHA',assets[0].split()[0]).encode()
 manifest=('\n'.join([sha(x)+'  '+n for n,x in data.items()]+assets)+'\n').encode()
 put('SHA256SUMS',manifest)
 for n,x in data.items():put(n,x,True)
 run=(src/'scripts/termux41.sh').read_text().replace('MANIFEST_SHA',sha(manifest)).replace('OPENER_SHA',sha(data['abrir.sh']))
 put('probar.sh',run.encode(),True);put('iniciar.sh',run.replace('set -- --auto','set -- --studio').encode(),True)
 for p in (root/'base/avisos').rglob('*'):
  if p.is_file():put('avisos/'+p.name,p.read_bytes())
 for n in ['LEEME.md','AUDITORIA.md','pruebas.json','PAPERS.md','entrenamiento.json']:put(n,(root/n).read_bytes())
 checks=[]
 for p in sorted(src.rglob('*')):
  if not p.is_file() or p==src/'SHA256SUMS.txt' or set(p.parts)&{'__pycache__','target','.git'}:continue
  n=p.relative_to(src).as_posix();x=p.read_bytes();put('codigo/'+n,x,n.endswith('.sh'));checks.append(sha(x)+'  '+n)
 put('codigo/SHA256SUMS.txt',('\n'.join(checks)+'\n').encode())
 # Only files that differ are duplicated. The old source tree is reconstructible offline.
 base=root/'baseline'
 original=(base/'SHA256SUMS.txt').read_bytes()
 put('referencia40/SHA256SUMS.txt',original)
 for line in original.decode().splitlines():
  h,n=line.split("  ",1)
  if not (src/n).is_file() or sha((src/n).read_bytes())!=h:
   old=(base/n).read_bytes();assert sha(old)==h
   put('referencia40/'+n,old,n.endswith('.sh'))
