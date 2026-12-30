"""Compare native C ORT embedding with the independently executed Python ONNX path."""
import json,os,sys,time,subprocess
from pathlib import Path
import numpy as np
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
from nx_e5 import Encoder
assets=Path(os.environ['NX_E5_ASSETS']);exe=os.environ['NX_ORT_PROBE'];enc=Encoder(assets)
result=[]
for prompt in ('What is the capital of Japan?','¿Qué significa la palabra casa?','Edita el Studio y ejecuta pruebas','Please inspect and repair the server.'):
    ids=enc.tok.encode('query: '+prompt).ids
    t=time.perf_counter()
    v=np.array(json.loads(subprocess.check_output([exe,str(assets/'model_quantized.onnx'),*map(str,ids)],timeout=30)),dtype=np.float64)
    ms=(time.perf_counter()-t)*1000
    ref=enc.encode([prompt])[0].astype(np.float64)
    cos=float(np.dot(ref,v)/(np.linalg.norm(ref)*np.linalg.norm(v)))
    error=float(np.max(np.abs(ref-v)))
    assert cos>.99999 and error<1e-4,(cos,error)
    result.append(dict(prompt=prompt,cosine=cos,max_abs_error=error,cold_ms=ms))
print(json.dumps(result,ensure_ascii=False))
