"""Recalculate private V29 results offline from saved rows. No inference or network."""
import collections, hashlib, json, math, sys
from pathlib import Path
from nx_score22 import times
from nx_score24 import score
from nx_score25 import paired
from nx_score28 import tasks
from nx_report29 import CASES, EXTRA, BLOCK, PIN29

VERSIONS=("v28","v29")
HERE=Path(__file__).parent

def sha(path):
    return hashlib.sha256((HERE/path).read_bytes()).hexdigest()

def spec(path,digest):
    assert sha(path)==digest
    return json.loads((HERE/path).read_text())

def sign(r):
    return [r["set"],r["i"],r["sha"]]

def local(r):
    assert r["provider"]=="Local" and r["actions"]==0
    t=r["reply"] if r["status"]=="done" else ""
    assert r["verdict"]==(1 if t.startswith("Sí, ") else 0 if t.startswith("No, ") else None)

def contrast(a,b):
    result=paired(a,b)
    for k,v in zip(("V24","V25"),VERSIONS):
        s=result.pop(k)
        s["recall_pct"]=round(100*s["true_positives"]/s["positives"],2)
        s["always_negative_correct"]=s["negatives"]
        result[v]=s
    result["early_exit"]=sum("BETO y ALBETO en ambos órdenes" in r["evidence"] for r in b)
    result["verdict_changes"]=[dict(group=x["set"],i=x["i"],gold=x["gold"],old=x["verdict"],new=y["verdict"])
                               for x,y in zip(a,b) if x["verdict"]!=y["verdict"]]
    return result

def series(data):
    selection=spec("nx_selection29.json","835cd1e133377121db1b12624e9c46003e4ac2a080cab51683843f7471a0dd26")
    assert selection["threshold"]==3 and selection["max_score"]==4
    frozen=dict(external="921b265963d35a7f879a28f971b565af4cc44276b1b328ed0a7dcffe76df6deb",
                history28="ce8bde594437e76bf77834f149c4fadf42ae79a740ba69402e8b2c832c9ef66d",
                history27="9e59c3050bbe4229714233dcc190a19ca4e56f58fd55845cf9d3b082b88ff0fd")
    used=set()
    out={}
    assert set(data)=={"external","history28","history27"}
    for name,k,n in [("external",29,120),("history28",28,120),("history27",27,300)]:
        groups=data[name]
        out[name]={}
        combined={v:[] for v in VERSIONS}
        names=("wikipedia","newswire") if k==29 else ("paws","stsb")
        assert set(groups)==set(names)
        for ds in names:
            pair=groups[ds]
            for v in VERSIONS:
                rows=pair[v]
                assert len(rows)==n and all(r["set"]==ds for r in rows)
                if k==29:
                    assert [[r["i"],r["sha"]] for r in rows]==selection["groups"][ds]["selected"]
                else:
                    prior=json.loads((HERE/f"nx_selection{k}.json").read_text())
                    assert [r["i"] for r in rows]==prior["sets"][ds]["ids"]
                if ds!="paws":
                    limit=3 if k==29 else 4
                    assert all(0<=r["target_score"]<=limit+1 and r["gold"]==int(r["target_score"]>=limit) for r in rows)
                if k==29 or v=="v29":
                    for r in rows:local(r)
                combined[v].extend(rows)
            out[name][ds]=contrast(pair["v28"],pair["v29"])
        for rows in combined.values():
            labels=sorted([*sign(r),r["gold"],r.get("target_score")] for r in rows)
            assert hashlib.sha256(json.dumps(labels,separators=(",",":")).encode()).hexdigest()==frozen[name]
        hashes={r["sha"] for r in combined["v29"]}
        assert len(hashes)==2*n and not used&hashes
        used|=hashes
        out[name]["total"]=contrast(combined["v28"],combined["v29"])
    return out,used

def tests(d):
    result={}
    for v in VERSIONS:
        logs=d["functional"][v]
        basic=logs["tasks"]
        h=d["build"]["linux"][v]
        assert basic[0]["binary"]==h
        result[v]=dict(tasks=tasks(basic))
        for kind,n,file in [("missions",13,"nx_missions29.py"),("variants",36,"nx_variants29.py"),("relations",50,"nx_relations29.py")]:
            meta,*rows=logs[kind]
            assert len(rows)==n and meta["exe"]==h and meta["protocol"]==sha(file)
            row=dict(n=n,passed=sum(x["ok"] for x in rows))
            assert all(type(x["ok"]) is bool for x in rows)
            if kind=="relations":
                assert len({x["case"] for x in rows})==25
                for a,b in zip(rows[::2],rows[1::2]):
                    assert a["case"]==b["case"] and a["gold"]==b["gold"]
                    assert not a["flipped"] and b["flipped"]
                for x in rows:
                    local(x)
                    assert x["ok"]==(x["verdict"]==x["gold"])
                row.update(both=sum(a["ok"] and b["ok"] for a,b in zip(rows[::2],rows[1::2])))
            else:
                assert meta["count"]==n and len({x["name"] for x in rows})==n
                if kind=="variants":
                    assert meta["checks"]==sha("nx_missions29.py")
                    assert collections.Counter(x["mode"] for x in rows)==dict(finish=9,reject=9,tamper=9,conflict=9)
                row.update(unexpected=sum(len(x["unexpected"]) for x in rows),
                           failures=[x["name"] for x in rows if not x["ok"]])
            result[v][kind]=row
    for k,keys in [("tasks",["area","case"]),("missions",["name"]),("variants",["name","mode"]),("relations",["case","sha","gold","flipped"])]:
        a,b=([tuple(x[j] for j in keys) for x in d["functional"][v][k][1:]] for v in VERSIONS)
        assert a==b
    return result

def binary(rows):
    n=len(rows)
    assert all(r["verdict"] in (0,1,None) and r["gold"] in (0,1) for r in rows)
    positives=sum(r["gold"] for r in rows)
    tp=sum(x["gold"]==x["verdict"]==1 for x in rows)
    tn=sum(x["gold"]==x["verdict"]==0 for x in rows)
    fp=sum(x["gold"]==0 and x["verdict"]==1 for x in rows)
    fn=sum(x["gold"]==1 and x["verdict"]==0 for x in rows)
    return dict(n=n,correct=tp+tn,positive=positives,negative=n-positives,tp=tp,tn=tn,fp=fp,fn=fn,
                abstain_or_error=n-tp-tn-fp-fn,accuracy_pct=round(100*(tp+tn)/n,2),
                fpr_pct=round(100*fp/(n-positives),2),recall_pct=round(100*tp/positives,2),
                balanced_pct=round(50*(tp/positives+tn/(n-positives)),2))

def shadow(d,used):
    data=d["shadow"]
    fit=data["fit"]
    pin="d4a1697be7892f4c704fb339d97ef834c63f0019c9206492aac59159ec9ad2de"
    locked=spec("nx_shadow29.json",pin)
    assert fit["plan"]==data["ref_header"]["selection"]==pin
    assert data["ref_header"]["exe"]==d["build"]["linux"]["v29"]
    assert data["fit_hash"]=="e63201fdfcd6f48648ed0c759bc675709f8601c8d6eb89a416a06cf763529a41"
    prior,alt,train=data["v29"],data["shadow"],fit["training"]
    assert list(map(sign,prior))==list(map(sign,alt))==locked["test"]
    assert list(map(sign,train))==locked["train"] and len(train)==626 and len(alt)==240
    assert set(r["fold"] for r in train)==set(range(5))
    assert len({r["sha"] for r in train+alt}-used)==866
    for a,b in zip(prior,alt):
        local(a)
        assert a["gold"]==b["gold"]==int(a["target_score"]>=3)
        assert 0<=a["target_score"]==b["target_score"]<=4
    score(prior)
    positive=[r["p"] for r in train if r["gold"]]
    negative=[r["p"] for r in train if not r["gold"]]
    assert len(positive)==169 and all(0<=r["p"]<=1 for r in train)
    cut=max((sum(q>=t for q in positive),-sum(q>=t for q in negative),t)
            for t in positive+negative+[1.] if sum(q>=t for q in negative)<=.075*len(negative))[2]
    params=fit["parameters"]
    assert params["cut"]==cut
    for x in alt+data["audit"]:
        z=params["bias"]+sum((n-m)/s*w for n,m,s,w in zip(x["x"],params["mean"],params["scale"],params["weights"],strict=True))
        assert abs(1/(1+math.exp(-z))-x["p"])<1e-9 and x["verdict"]==int(x["p"]>=cut)
    audit={}
    assert len(data["audit"])==265
    for name in ("diagnostic","paws","stsb"):
        rows=[x for x in data["audit"] if x["set"]==name]
        base=(d["functional"]["v29"]["relations"][1::2] if name=="diagnostic" else d["rows"]["history28"][name]["v29"])
        assert [(x["sha"],x["gold"]) for x in rows]==[(x["sha"],x["gold"]) for x in base]
        audit[name]=binary(rows)
    both={}
    for group in ("wikipedia","newswire","total"):
        both[group]={v:binary([x for x in rows if group=="total" or x["set"]==group]) for v,rows in [("v29",prior),("shadow",alt)]}
    pairs=[(a["verdict"]==a["gold"],b["verdict"]==b["gold"]) for a,b in zip(prior,alt)]
    return dict(train_oof=binary([dict(r,verdict=int(r["p"]>=cut)) for r in train]),cut=cut,
                test=both,wins=pairs.count((False,True)),losses=pairs.count((True,False)),audit=audit)

def latency(d,reverse=False):
    info,*rows=d["timing_reverse" if reverse else "timing"]
    assert len(rows)==len(set(x["i"] for x in rows))==48
    out={}
    for v in VERSIONS:
        assert info[v]==d["build"]["linux"][v]
        for x in rows:
            local(x[v])
            assert x[v]["status"]=="done" and x["v28"]["sha"]==x["v29"]["sha"]
        out[v]={unit:times(x[v][unit] for x in rows) for unit in ("ms","wall_ms")}
    if reverse:
        assert [(x["i"],x["query_hash"],x["v28"]["sha"]) for x in rows]==[(x["i"],x["query_hash"],x["v28"]["sha"]) for x in d["timing"][1:]]
    out["faster_engine"]=sum(x["v29"]["ms"]<x["v28"]["ms"] for x in rows)
    out["same_verdict"]=sum(x["v29"]["verdict"]==x["v28"]["verdict"] for x in rows)
    return out

def lab(d):
    assert d["build"]["android"]["v29"]==PIN29
    results={}
    for key in ("qemu_arm_dem","qemu_arm_checker","linux_load"):
        report=d["laboratory"][key]
        assert report["scope"]==dict(physical=False,scope="laboratory") and report["version"]==29
        s=report["studio"]
        assert s["authenticated"] and not s["providers"] and not s["actions"]
        cases=s["cases"];load=s["load"]
        assert s["smoke_count"]==29 and [x["case"] for x in cases]==CASES+EXTRA+BLOCK*load["cycles"]
        assert len(cases)==s["total"] and sum(x["ok"] for x in cases)==s["passed"]
        assert s["ok"]==(len(cases)==s["passed"])
        result=dict(passed=s["passed"],n=len(cases),cycles=load["cycles"],elapsed_ms=load["elapsed_ms"])
        if key=="linux_load":
            assert report["dem_sha256"]==d["build"]["linux"]["v29"]
            assert load["requested"] and load["elapsed_ms"]>=120000 and load["stop"]=="duration_reached"
            sizes=[r["rss_kb"] for r in cases[29:] if r["rss_kb"]]
            result.update(first_rss_kb=sizes[0],last_rss_kb=sizes[-1],peak_rss_kb=max(sizes))
        else:
            assert not load["requested"] and not load["cycles"]
            assert report["dem_sha256"]==d["build"]["wrappers"][key]
        results[key]=result
    return results

def calculate(d):
    if not __debug__:raise RuntimeError("Assertions required")
    series_result,used=series(d["rows"])
    return dict(series=series_result,functional=tests(d),shadow=shadow(d,used),timing=latency(d),timing_reverse=latency(d,True),lab=lab(d))

if __name__=="__main__":
    doc=json.loads(Path(sys.argv[1]).read_text())
    summary=calculate(doc)
    assert summary==doc["summary"]
    for k,d in summary["series"].items():
        print(k,*(d["total"][v]["correct"] for v in VERSIONS),"of",d["total"]["v29"]["n"])
    for k in ("functional","shadow","timing","timing_reverse","lab"):
        print(k,json.dumps(summary[k],ensure_ascii=False))
