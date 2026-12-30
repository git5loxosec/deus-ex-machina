import sys
from pathlib import Path
root=Path(sys.argv[1]).resolve()
sys.path.insert(0,str(root/'scripts'))
from nx_bilingual import Verifier,verify_assets
import torch,json,shutil,onnxruntime as ort
p=Path(sys.argv[2])
out=Path(sys.argv[3])
cfg=json.loads((root/'scripts/nx_bilingual.json').read_text())
verify_assets(p,cfg['sha256'])
v=Verifier(p,'mb')
v.model.set_attn_implementation('eager')
class Pair(torch.nn.Module):
 def __init__(self):
    super().__init__()
    self.net=v.model
 def forward(self,ids,types):
    return self.net(input_ids=ids,attention_mask=torch.ones_like(ids),token_type_ids=types).logits
m=Pair().eval()
a=torch.tensor([[101,102,102,103]])
torch.onnx.export(m,(a,torch.zeros_like(a)),str(out/'pair.onnx'),input_names=['ids','types'],output_names=['logits'],opset_version=17,dynamic_axes={'ids':{1:'n'},'types':{1:'n'}},dynamo=False)
print('exported',flush=True)
