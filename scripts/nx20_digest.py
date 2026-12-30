from pathlib import Path as P
import hashlib,json,sys
root=P(sys.argv[1])
files=['pair-int8.onnx','tokenizer.json','source.json','vocab.json','encoder_model_quantized.onnx','decoder_model_merged_quantized.onnx']
print(json.dumps({f:hashlib.file_digest((root/f).open('rb'),'sha256').hexdigest() for f in files},indent=2))
