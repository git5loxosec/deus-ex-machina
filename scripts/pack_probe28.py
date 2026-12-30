"""Build a private offline Termux diagnostic from a trusted, pinned build.
Usage: python3 scripts/pack_probe28.py <V27> <V28> <ARM check> <resources> <output.run>
"""
import hashlib,io,sys,tarfile,tempfile,os,gzip,shutil,json
from pathlib import Path
def sha(f):
 with open(f,'rb') as h:return hashlib.file_digest(h,'sha256').hexdigest()
p=Path(__file__).resolve()
if len(sys.argv) not in (6,7):raise SystemExit("Expected reference, candidate, verifier, assets, output and optional --v29")
v29=len(sys.argv)==7
if v29 and sys.argv[-1]!="--v29":raise SystemExit("Unknown profile")
previous,dem,check,assets,out=map(Path,sys.argv[1:6])
if not __debug__:raise SystemExit('Use Python without optimization')
assert not out.exists()
pins=json.loads((p.parents[1]/'tools/nx-native/src/bilingual.json').read_text())
pins['libonnxruntime.so']='e40f09d07dc53726b8bfbf48a7907673b8f86718a057655a62790a39874a7302'
assert sha(previous)==('8af96c1eb7943b499bec090e8530b5e209c2b6dd773f158177f1e9f296e67c7a' if v29 else '23148bcc540428332df58594f237f8b1c6dce67458cdcac4c16a449478e4f16b')
files={'reference':previous,'dem':dem,'check':check}
for name,h in pins.items():
 f=assets/name
 if name.endswith(".so") and not f.is_file():f=assets.parent/name
 assert sha(f)==h and name==Path(name).name
 files[name if name.endswith('.so') else 'models/'+name]=f.resolve()
for f in [previous,dem,check,files['libonnxruntime.so']]:
 with f.open('rb') as h:b=h.read(20)
 assert b.startswith(b'\x7fELF\x02\x01') and b[18:20]==b'\xb7\x00'
manifest=''.join(sha(f)+'  '+name+'\n' for name,f in files.items()).encode()
with tempfile.TemporaryDirectory() as tmp:
 bundle=Path(tmp)/'payload'
 with bundle.open('wb') as out_file,gzip.GzipFile(filename='',mode='wb',fileobj=out_file,mtime=0,compresslevel=1) as stream,tarfile.open(fileobj=stream,format=tarfile.USTAR_FORMAT,mode='w|') as tar:
  for name,f in files.items():
   meta=tarfile.TarInfo(name)
   meta.size=f.stat().st_size;meta.mode=0o700 if name in ('dem','check','reference') else 0o600
   with f.open('rb') as reader:tar.addfile(meta,reader)
  meta=tarfile.TarInfo("SHA256SUMS");meta.size=len(manifest)
  tar.addfile(meta,io.BytesIO(manifest))
 template=p.with_name('termux_probe29.sh.in' if v29 else 'termux_probe28.sh.in').read_text().replace('@SHA@',sha(bundle))
 offset=1
 while True:
  header=template.replace('@OFFSET@',str(offset)).encode()
  if len(header)+1==offset:break
  offset=len(header)+1
 with out.open('xb') as dst, bundle.open('rb') as src:
  dst.write(header);shutil.copyfileobj(src,dst,1024*1024)
 print(offset,sha(bundle),out.stat().st_size,sha(out))
