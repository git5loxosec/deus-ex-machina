"""Offline ES->EN and semantic comparison for DEM. No action provider."""
import json,re,os,sys,hashlib,time
from pathlib import Path
os.environ.update(HF_HUB_OFFLINE="1",TRANSFORMERS_OFFLINE="1",HF_HUB_DISABLE_TELEMETRY="1",DO_NOT_TRACK="1",TOKENIZERS_PARALLELISM="false")
import numpy as np
import onnxruntime as ort
ort.disable_telemetry_events()
import sentencepiece as sp
def session(path):
    opts=ort.SessionOptions()
    opts.intra_op_num_threads=1
    opts.inter_op_num_threads=1
    return ort.InferenceSession(str(path),opts,providers=['CPUExecutionProvider'])
class Translator:
    def __init__(self,assets):
        p=Path(assets)/'mt'
        self.sp=sp.SentencePieceProcessor(model_file=str(p/'source.spm'))
        self.v=json.loads((p/'vocab.json').read_text())
        self.rev={i:k for k,i in self.v.items()}
        self.enc=session(p/'encoder_model_quantized.onnx')
        self.dec=session(p/'decoder_model_merged_quantized.onnx')
    def raw(self,s):
        if not s.strip():return s
        ids=[self.v.get(x,1) for x in self.sp.encode(s,out_type=str)]+[0]
        if len(ids)>480 or 1 in ids:raise ValueError("Traducción fuera de cobertura")
        x=np.array([ids],np.int64)
        m=np.ones_like(x)
        h=self.enc.run(None,{'input_ids':x,'attention_mask':m})[0]
        feed={'encoder_attention_mask':m,'encoder_hidden_states':h}
        for i in self.dec.get_inputs():
            if i.name.startswith('past_key_values'):feed[i.name]=np.empty((1,8,0,64),np.float32)
        y=65000
        out=[]
        for j in range(min(500,32+3*len(ids))):
            feed.update(input_ids=np.array([[y]],np.int64),use_cache_branch=np.array([j>0]))
            z=self.dec.run(None,feed)
            y=int(z[0][0,-1,:65000].argmax())
            if y==0:
                t=''.join(out).replace('▁',' ').strip()
                if not t:raise ValueError('Traducción vacía')
                return t
            if y==1:raise ValueError("Token desconocido")
            out.append(self.rev[y])
            for i,a in zip(self.dec.get_outputs()[1:],z[1:]):
                if j==0 or '.decoder.' in i.name:feed[i.name.replace('present.','past_key_values.')]=a
        raise ValueError('Traducción truncada')
    def translate(self,text,keep=()):
        if len(text)>4000 or not text.strip() or re.search('ZXQ',text,re.I):raise ValueError("Entrada no admitida")
        # Identifiers, technical literals, names supplied by the project and regional glossary.
        rules=[r'```[\s\S]*?```',r'`[^`]*`',r'https?://\S+',r'(?<!\w)(?:[.~]?/|--)[\w./-]+',r'\b\w+\.\w+\b',r'\b[A-Z]{2,}\d*\b']
        keep=sorted(set(x for x in keep if x),key=len,reverse=True)
        if keep:rules.insert(0,r'(?<!\w)(?:'+'|'.join(map(re.escape,keep))+r')(?!\w)')
        pat=re.compile('|'.join(rules))
        values=[]
        def mask(m):
            values.append(m[0])
            return 'ZXQ%dXZ'%(len(values)-1)
        masked=pat.sub(mask,text)
        if len(values)==1 and text==values[0]:return text
        result=self.raw(masked)
        if sorted(re.findall('ZXQ([0-9]+)XZ',result))!=sorted(map(str,range(len(values)))):raise ValueError('Literal alterado')
        return re.sub('ZXQ([0-9]+)XZ',lambda m:values[int(m[1])],result)

class Verifier:
    def __init__(self,assets,kind):
        import torch
        from transformers import BertForSequenceClassification,XLMRobertaForSequenceClassification,BertConfig,XLMRobertaConfig
        from tokenizers import Tokenizer
        torch.set_num_threads(1)
        self.torch=torch
        self.kind=kind
        p=Path(assets)/kind
        self.tok=Tokenizer.from_file(str(p/'tokenizer.json'))
        cls,cfg=(BertForSequenceClassification,BertConfig) if kind=='mb' else (XLMRobertaForSequenceClassification,XLMRobertaConfig)
        config=json.loads((p/'config.json').read_text())
        for k in ['id2label','label2id','architectures']:config.pop(k,None)
        config=cfg.from_dict(config)
        config.num_labels=2
        d=torch.load(p/'pytorch_model.bin',map_location='cpu',weights_only=True)
        d={k.replace('heads.paws-x.','classifier.'):v for k,v in d.items() if not k.endswith('.position_ids')}
        with torch.device('meta'):model=cls(config)
        model.load_state_dict(d,strict=True,assign=True)
        for module in model.modules():
            if hasattr(module,'position_ids') and module.position_ids.is_meta:
                module.position_ids=torch.arange(config.max_position_embeddings)[None,:]
                module.token_type_ids=torch.zeros_like(module.position_ids)
        self.model=model.eval()
    def predict(self,a,b):
        torch=self.torch
        t=self.tok.encode(a,b)
        if len(t.ids)>510:raise ValueError('Par largo')
        ids=torch.tensor([t.ids])
        tt=torch.tensor([t.type_ids]) if self.kind=='mb' else torch.zeros_like(ids)
        with torch.inference_mode():
            logits=self.model(input_ids=ids,attention_mask=torch.ones_like(ids),token_type_ids=tt).logits[0]
        return float(logits[1]-logits[0])

def verify_assets(root,lock):
    for name,digest in lock.items():
        with (Path(root)/name).open('rb') as f:
            if hashlib.file_digest(f,'sha256').hexdigest()!=digest:
                raise ValueError('SHA-256 distinto para '+name)

class Bilingual:
    def __init__(self,assets,config,mode='hybrid'):
        from py3langid import classify
        self.classify=classify
        self.mode=mode
        self.cfg=config
        verify_assets(assets,{n:h for n,h in config['sha256'].items() if not (mode=='direct' and n.startswith('mt/')) and not (mode=='translate' and not n.startswith('mt/'))})
        self.tr=Translator(assets) if mode!='direct' else None
        self.verifiers={k:Verifier(assets,k) for k in config['models']} if mode!='translate' else {}
    def compare(self,a,b,lang='auto',keep=(),reverse_order=False):
        start=time.perf_counter_ns()
        if not all(isinstance(x,str) and 0<len(x.strip())<=4000 for x in [a,b]):raise ValueError('Par no válido')
        if lang=='auto':lang=self.classify(a+' '+b)[0]
        if lang not in ('es','en'):raise ValueError('Especifique es o en')
        pre=(time.perf_counter_ns()-start)/1e6
        result={'language':lang,'actions':[],'diagnostic_only':True}
        routes=['direct','translated'] if self.mode in ('hybrid','selective') else [self.mode]
        if lang=='en':routes=['direct']
        if self.mode=='selective' and reverse_order:raise ValueError('Spanish first')
        for name in (routes[::-1] if reverse_order else routes):
            if name=='translated' and self.mode=='selective':
                margin=result['direct'].get('margin')
                if margin is None or abs(margin)>=2.5:break
            t=time.perf_counter_ns()
            try:
                x,y=(a,b) if name=='direct' else (self.tr.translate(a,keep),self.tr.translate(b,keep))
                scores=[v.predict(x,y) for v in self.verifiers.values()]
                margin=sum(scores)/len(scores)
                if not np.isfinite(margin):raise ValueError('Sin puntuación')
                result[name]={'equivalent':margin>=0,'margin':margin,'scores':scores}
            except ValueError as exc:
                result[name]={'equivalent':None,'error':str(exc)}
            result[name]['ms']=round(pre+(time.perf_counter_ns()-t)/1e6,4)
        if self.mode=='selective' and 'translated' not in result:routes=['direct']
        if len(routes)>1:
            d=result['direct'].get('margin')
            e=result['translated'].get('margin')
            w=self.cfg['direct_weight']
            mixed=d if e is None else (None if d is None else w*d+(1-w)*e)
            result['hybrid']={'equivalent':None if mixed is None else mixed>=0,
                              'margin':mixed,'fallback':e is None,
                              'ms':round((time.perf_counter_ns()-start)/1e6,4)}
        answer=result['hybrid' if len(routes)>1 else routes[0]]['equivalent']
        result['answer']=None if answer is None else (('Sí' if answer else 'No') if lang=='es' else ('Yes' if answer else 'No'))
        if self.mode=='selective':
            result['selective']=dict(result.get('hybrid',result['direct']))
            result['selective'].update(attempted='translated' in result,ms=round((time.perf_counter_ns()-start)/1e6,4))
        return result

def serve(root,mode,review_facts=False):
    cfg=json.loads(Path(__file__).with_name('nx_bilingual.json').read_text())
    engine=Bilingual(root,cfg,mode)
    for line in sys.stdin:
        try:
            obj=json.loads(line)
            if not isinstance(obj,dict) or len(line)>20000:raise ValueError()
            keep=obj.get('keep',[])
            if not isinstance(keep,list) or len(keep)>64 or not all(isinstance(v,str) and len(v)<=128 for v in keep):raise ValueError()
            lang=obj.get('language','auto')
            if mode=='translate':
                a=obj['text']
                if not isinstance(a,str) or not a.strip() or len(a)>4000:raise ValueError()
                if lang=='auto':lang=engine.classify(a)[0]
                if lang not in ('es','en'):raise ValueError()
                result={'language':lang,'english':engine.tr.translate(a,keep) if lang=='es' else a,'actions':[],'diagnostic_only':True}
            else:
                result=engine.compare(obj['a'],obj['b'],lang,keep)
                if review_facts:
                    from nx_fact_guard import review
                    result=review(obj['a'],obj['b'],keep,result)
        except (ValueError,KeyError,TypeError,RecursionError):
            result={'answer':None,'error':'No se pudo validar la entrada o traducción','actions':[]}
        print(json.dumps(result,ensure_ascii=False),flush=True)
