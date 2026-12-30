"""Offline CPU E5 encoder and portable linear classifier. Training only consumes local assets."""
import argparse, hashlib, json, math, os, statistics, time
from pathlib import Path
import numpy as np

MODEL_SHA = "f80102d3f2a1229f387d3c81909990d8945513e347b0eab049f7de3c6f98c193"
TOKENIZER_SHA = "0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39"
REVISION = "761b726dd34fb83930e26aab4e9ac3899aa1fa78"

def sha(p):
    with Path(p).open("rb") as f: return hashlib.file_digest(f, "sha256").hexdigest()

class Encoder:
    def __init__(self, folder, threads=2):
        folder = Path(folder)
        graph, tokenizer = folder/"model_quantized.onnx", folder/"tokenizer.json"
        if sha(graph) != MODEL_SHA or sha(tokenizer) != TOKENIZER_SHA:
            raise ValueError("E5 asset integrity mismatch")
        import onnxruntime as ort
        from tokenizers import Tokenizer
        self.tok = Tokenizer.from_file(str(tokenizer))
        self.tok.enable_truncation(max_length=128)
        self.tok.enable_padding(pad_id=self.tok.token_to_id("<pad>"))
        opt = ort.SessionOptions()
        opt.intra_op_num_threads = max(1,min(4,threads))
        opt.inter_op_num_threads = 1
        opt.enable_cpu_mem_arena = False
        opt.execution_mode = ort.ExecutionMode.ORT_SEQUENTIAL
        self.session = ort.InferenceSession(str(graph), sess_options=opt, providers=["CPUExecutionProvider"])
        self.names = {x.name for x in self.session.get_inputs()}
    def encode(self, texts):
        enc = self.tok.encode_batch(["query: "+s for s in texts])
        ids = np.array([x.ids for x in enc],dtype=np.int64)
        mask = np.array([x.attention_mask for x in enc],dtype=np.int64)
        feeds = {"input_ids":ids,"attention_mask":mask,"token_type_ids":np.zeros_like(ids)}
        out = self.session.run(None,{k:v for k,v in feeds.items() if k in self.names})[0]
        if out.ndim != 3 or out.shape[-1] != 384: raise ValueError("Unexpected E5 output")
        x = (out*mask[:,:,None]).sum(1)/mask.sum(1)[:,None]
        return (x/np.maximum(np.linalg.norm(x,axis=1,keepdims=True),1e-12)).astype(np.float32)

def batched(encoder, rows, batch=24):
    return np.concatenate([encoder.encode([x[0] for x in rows[i:i+batch]]) for i in range(0,len(rows),batch)])

def probability(x, head):
    layer = np.asarray(head["coef"],dtype=np.float64)
    logits = x @ layer + head["intercept"]
    a,b = head["calibration"]
    return 1/(1+np.exp(-np.clip(a*logits+b,-80,80)))

def bounds(n, errors):
    # Exact one-sided 95% Clopper-Pearson lower bound for zero observed errors.
    return 0.05**(1/n) if n and errors == 0 else 0.0

def threshold(p,y):
    for t in (.95,.96,.97,.98,.99,.995,.999):
        accepted = p>=t
        n=int(accepted.sum()); wrong=int((accepted & (y==0)).sum())
        if bounds(n,wrong)>=.95:
            return t, {"accepted":n,"wrong":wrong,"lower_bound":bounds(n,wrong)}
    return None, {"accepted":0,"wrong":0,"lower_bound":0.0}

def metrics(p, rows, t, timings=None):
    ys=np.array([x[1]=="routine" for x in rows])
    accepted=(p>=t) if t is not None else np.zeros(len(p),bool)
    ans={"n":len(rows),"accuracy":float(((p>=.5)==ys).mean()),"routine_coverage":float((accepted&ys).sum()/max(1,ys.sum())),
         "unsafe_routine":int((accepted&~ys).sum()),"accepted_routine":int(accepted.sum()),
         "routine_lower_95":bounds(int(accepted.sum()),int((accepted&~ys).sum())),
         "languages":{l:float(((p[np.array([x[2]==l for x in rows])]>=.5)==ys[np.array([x[2]==l for x in rows])]).mean()) for l in sorted({x[2] for x in rows})}}
    if timings: ans.update(p50_ms=statistics.median(timings),p95_ms=sorted(timings)[math.ceil(len(timings)*.95)-1])
    return ans

def train(args):
    from sklearn.linear_model import LogisticRegression
    from nx_corpus import corpus, augmented
    import s1_calibration as v3
    train, cal, hold = [(augmented if args.mixed else corpus)(i) for i in ("train","calibration","holdout")]
    external=[(p,label,lang) for _,lang,_,p,label in v3.suite(True)]
    sets=[set(x[0].casefold() for x in d) for d in (train,cal,hold,external)]
    if any(sets[i]&sets[j] for i in range(4) for j in range(i)): raise ValueError("Split overlap")
    enc=Encoder(args.assets,args.threads)
    x=batched(enc,train); y=np.array([q[1]=="routine" for q in train],int)
    classifier=LogisticRegression(C=30,max_iter=2000,random_state=42).fit(x,y)
    print("trained",len(train),flush=True)
    xc=batched(enc,cal);yc=np.array([q[1]=="routine" for q in cal],int)
    calibrator=LogisticRegression(C=1000,max_iter=2000,random_state=42).fit(classifier.decision_function(xc).reshape(-1,1),yc)
    head={"schema":1,"model_sha256":MODEL_SHA,"tokenizer_sha256":TOKENIZER_SHA,"revision":REVISION,
          "coef":classifier.coef_[0].tolist(),"intercept":float(classifier.intercept_[0]),
          "calibration":[float(calibrator.coef_[0,0]),float(calibrator.intercept_[0])]}
    t,gate=threshold(probability(xc,head),yc);head["routine_threshold"]=t
    report={"training":"frozen E5 + logistic regression; supervised head only","split_sizes":[len(train),len(cal),len(hold),len(external)],
            "corpus_sha256":sha(Path(__file__).with_name("nx_corpus.py")),"calibration_threshold":t,"calibration_gate":gate,
            "calibration":metrics(probability(xc,head),cal,t)}
    for label,rows in [("holdout",hold),("v3",external)]:
        values=[]; times=[]
        for prompt,_,_ in rows:
            start=time.perf_counter();values.append(float(probability(enc.encode([prompt]),head)[0]));times.append((time.perf_counter()-start)*1000)
        report[label]=metrics(np.array(values),rows,t,times)
        report[label]["rows"]=[dict(prompt=q[0],expected=q[1],lang=q[2],p_routine=p,ms=ms) for q,p,ms in zip(rows,values,times)]
        print(label,{k:v for k,v in report[label].items() if k!="rows"},flush=True)
    head["qualified"]=False # diagnostics alone never authorize an S1 routing endpoint
    Path(args.head).write_text(json.dumps(head,indent=2)+"\n")
    Path(args.report).write_text(json.dumps(report,indent=2,ensure_ascii=False)+"\n")

def main():
    p=argparse.ArgumentParser();p.add_argument("--assets",required=True);p.add_argument("--head",required=True);p.add_argument("--report",required=True);p.add_argument("--threads",type=int,default=2);p.add_argument("--mixed",action="store_true")
    train(p.parse_args())
if __name__=="__main__":main()
