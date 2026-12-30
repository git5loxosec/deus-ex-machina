import sys,json,shutil,base64
from pathlib import Path
from sentencepiece import sentencepiece_model_pb2 as pb
from tokenizers import Tokenizer,models,normalizers,pre_tokenizers
p,out=map(Path,sys.argv[1:3])
x=p/'mt'
m=pb.ModelProto()
m.ParseFromString((x/'source.spm').read_bytes())
tok=Tokenizer(models.Unigram([(r.piece,r.score) for r in m.pieces],unk_id=0))
tok.normalizer=normalizers.Precompiled(m.normalizer_spec.precompiled_charsmap)
tok.pre_tokenizer=pre_tokenizers.Metaspace(replacement='▁',prepend_scheme='always',split=False)
tok.save(str(out/'source.json'))
for name in ['vocab.json','encoder_model_quantized.onnx','decoder_model_merged_quantized.onnx']:
 shutil.copyfile(x/name,out/name)
shutil.copyfile(p/'mb/tokenizer.json',out/'tokenizer.json')
