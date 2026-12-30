"""Isolated negative checks. The original model folder remains read-only."""
import json,sys,tempfile
from pathlib import Path
from nx_bench29 import Client
from nx_studio21 import start,stop,sha
from nx_report30 import HERE

def test(exe,models):
    pins=json.loads((HERE.parent/'tools/nx-native/src/bilingual.json').read_text())
    for asset in ('pair-int8.onnx','tokenizer.json'):
        with tempfile.TemporaryDirectory() as tmp:
            copies=Path(tmp)/'assets';copies.mkdir()
            for name in pins:
                if name==asset:(copies/name).write_bytes(b'bad model\n')
                else:(copies/name).symlink_to(models/name)
            p,base,key=start(exe,copies,tmp)
            try:
                c=Client(base,key)
                r=c.answer('Llueve','Llueve')
                assert r['status']=='failed' and r['verdict'] is None and 'DEM_NX_ASSETS' in r['reply']
                print(json.dumps(dict(asset=asset,rejected=True,actions=r['actions'])),flush=True)
            finally:stop(p)
    assert all(sha(models/name)==h for name,h in pins.items())
if __name__=='__main__':
    if not __debug__:raise RuntimeError('Assertions required')
    test(*[Path(x).resolve() for x in sys.argv[1:]])
