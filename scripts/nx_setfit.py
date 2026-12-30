"""Local few-shot SetFit contrastive fine-tuning of the final E5 transformer layer."""
import argparse, hashlib, json, os, random, time
from pathlib import Path
import numpy as np
from nx_e5 import sha, threshold, metrics
from nx_corpus import augmented, corpus
from nx_challenge import corpus as challenge
import s1_calibration as v3
BASE_SHA="1a55775f53449dac10a2bcbc312469fac40b96d53198c407081a831f81c98477"

def main():
    p=argparse.ArgumentParser();p.add_argument("--assets",required=True);p.add_argument("--output",required=True);a=p.parse_args()
    base=Path(a.assets);out=Path(a.output);out.mkdir(parents=True,exist_ok=True)
    if sha(base/"model.safetensors")!=BASE_SHA: raise ValueError("Base weights mismatch")
    os.environ.update(HF_HUB_OFFLINE="1",TRANSFORMERS_OFFLINE="1",HF_DATASETS_OFFLINE="1",HF_HUB_DISABLE_TELEMETRY="1",TOKENIZERS_PARALLELISM="false",WANDB_MODE="disabled")
    import torch
    from datasets import Dataset
    from setfit import SetFitModel, Trainer, TrainingArguments
    from sklearn.linear_model import LogisticRegression
    from safetensors.torch import save_file
    torch.set_num_threads(2);torch.manual_seed(42)
    random.seed(42)
    alltrain=augmented("train");train=[]
    for lang in ("en","es"):
        for label in ("routine","deep"):
            train+=random.sample([r for r in alltrain if r[1:]==(label,lang)],24)
    ds=Dataset.from_dict({"text":["query: "+r[0] for r in train],"label":[int(r[1]=="routine") for r in train]})
    model=SetFitModel.from_pretrained(str(base.resolve()),local_files_only=True,device="cpu")
    body=model.model_body;body.max_seq_length=64
    for param in body.parameters():param.requires_grad_(False)
    # Train final transformer block and pooling is parameter-free.
    layer=body[0].auto_model.encoder.layer[-1]
    for param in layer.parameters():param.requires_grad_(True)
    before={k:v.detach().clone() for k,v in layer.state_dict().items()}
    args=TrainingArguments(output_dir=str(out/"trainer"),batch_size=(8,8),num_epochs=(1,1),
                           num_iterations=2,max_steps=24,body_learning_rate=3e-5,
                           save_strategy="no",report_to="none",show_progress_bar=False,seed=42)
    trainer=Trainer(model=model,args=args,train_dataset=ds,metric=lambda p,y:{"accuracy":float(np.mean(np.asarray(p)==np.asarray(y)))})
    trainer.train()
    changes={k:v.detach().cpu().contiguous() for k,v in layer.state_dict().items()}
    delta=max(float((v-before[k]).abs().max()) for k,v in changes.items())
    if delta<=0:raise RuntimeError("No trained changes")
    save_file(changes,str(out/"last_layer.safetensors"))
    cal=augmented("calibration")
    def score(rows):
        # batch score for training/calibration; latency separately per single request
        return np.asarray(model.predict_proba(["query: "+q for q,_,_ in rows],as_numpy=True))[:,list(model.model_head.classes_).index(1)]
    pc=score(cal)
    logits=lambda p: np.log(np.clip(p,1e-7,1-1e-7)/np.clip(1-p,1e-7,1))
    yc=np.array([r[1]=="routine" for r in cal],int)
    calib=LogisticRegression(C=1000,max_iter=2000).fit(logits(pc).reshape(-1,1),yc)
    apply=lambda p:calib.predict_proba(logits(p).reshape(-1,1))[:,1]
    th,gate=threshold(apply(pc),yc)
    report={"training":"actual SetFit 1.1.3 contrastive final E5 layer","max_weight_change":delta,"training_samples":len(train),"calibration":metrics(apply(pc),cal,th),"gate":gate,"threshold":th}
    head={"classes":model.model_head.classes_.tolist(),"coef":model.model_head.coef_.tolist(),"intercept":model.model_head.intercept_.tolist(),"calibration":[float(calib.coef_[0,0]),float(calib.intercept_[0])],"threshold":th,"base_sha256":BASE_SHA,"layer_sha256":sha(out/"last_layer.safetensors"),"qualified":False}
    (out/"head.json").write_text(json.dumps(head,indent=2)+"\n")
    for name,rows in [("holdout",corpus("holdout")),("v3",[(p,y,l) for _,l,_,p,y in v3.suite(True)]),("challenge",challenge())]:
        probs=[];ts=[]
        for row in rows:
            t=time.perf_counter();probs.append(float(apply(score([row]))[0]));ts.append((time.perf_counter()-t)*1000)
        m=metrics(np.array(probs),rows,th,ts);m["rows"]=[dict(prompt=q,expected=y,lang=l,p_routine=p,ms=t) for (q,y,l),p,t in zip(rows,probs,ts)]
        report[name]=m;print(name,{k:v for k,v in m.items() if k!="rows"},flush=True)
    (out/"report.json").write_text(json.dumps(report,indent=2,ensure_ascii=False)+"\n")
if __name__=="__main__":main()
