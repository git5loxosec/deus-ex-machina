"""Paired local Spanish evaluation. 'freeze' and 'run' never read the SemEval keys.
Inputs: see docs/HCE-NX-V29.md. Run each group in a separate temporary workspace.
"""
import gzip, hashlib, json, random, sys, tempfile, time, unicodedata, urllib.request, zipfile
from pathlib import Path
from nx_studio21 import start, stop, sha

PIN = Path(__file__).with_name("nx_selection29.json")
ARCHIVE = "80eb74941c9d333b3c91a5770443634c2560181f474f3373530b0cee9637f43c"
GROUPS = ("wikipedia", "newswire")

def digest(a, b):
    return hashlib.sha256((a + "\n" + b).encode()).hexdigest()

def norm(s):
    return "".join(c for c in unicodedata.normalize("NFD", s.casefold()) if c.isalnum())

def pairs(root, group):
    if group in GROUPS:
        path = root / "es15.zip"
        assert sha(path) == ARCHIVE
        with zipfile.ZipFile(path) as z:
            data = z.read(f"STS.input.{group}.txt").decode("utf-8-sig")
        return [tuple(s.split("\t")) for s in data.splitlines()]
    if group == "s17":
        with gzip.open(root / "s17.gz") as f:
            return [(r["sentence1"], r["sentence2"]) for r in map(json.loads, f)]
    if group == "sushi":
        return [tuple(x.split("\t")[:2]) for x in (root / "sushi.txt").read_text(encoding="utf-8-sig").splitlines()]
    import pyarrow.parquet as pq
    t = pq.read_table(root / (group + ".parquet"), columns=["sentence1","sentence2"])
    return list(zip(*[c.to_pylist() for c in t.columns]))

def freeze(root):
    used = set()
    files = {}
    for ds in ["paws-test", "paws-validation", "sts-test", "sts-train", "sts-dev", "s17", "sushi"]:
        for pair in pairs(root, ds):
            used.update(map(norm, pair))
        p = next(root.glob(ds + ".*"))
        files[p.name] = sha(p)
    old = used.copy()
    spec = dict(version=29, source="https://alt.qcri.org/semeval2015/task2/data/uploads/sts2015-es-test.zip",
                sha256=ARCHIVE, threshold=3, max_score=4, comparison=">= threshold",
                prior_sources=files, prior_forms=len(old), groups={},
                protocol="Two groups of 120, one pass per binary. Reviews and failures count against accuracy. No fitting on either group. No overall cognition score.")
    for group in GROUPS:
        rows = pairs(root, group)
        seed = "DEM-20261228-sts15-" + group
        selected = []
        for i in random.Random(seed).sample(range(len(rows)),len(rows)):
            a,b = rows[i]
            left,right = norm(a),norm(b)
            if not left or not right or left == right or {left,right} & used or "||" in a+b:
                continue
            used.update([left,right])
            selected.append([i,digest(a,b)])
            if len(selected)==120:
                break
        assert len(selected)==120
        spec["groups"][group] = dict(size=len(rows), seed=seed, selected=selected)
    assert len(used-old) == 480
    if PIN.exists():
        assert spec==json.loads(PIN.read_text())
    else:
        PIN.write_text(json.dumps(spec, ensure_ascii=False, indent=1)+"\n")
    print(sha(PIN), len(old), len(used-old))

class Client:
    def __init__(self, base, key):
        self.base, self.key = base, key
        self.opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        info=self.api("info")
        assert not info["providers"] and info["hce"]["local_only"] and info["nx_bilingual"]

    def api(self,path,body=None):
        req=urllib.request.Request(self.base+"/api/"+path,
            data=None if body is None else json.dumps(body,ensure_ascii=False).encode(),
            headers={"Content-Type":"application/json","Authorization":"Bearer "+self.key})
        with self.opener.open(req,timeout=35) as f:
            return json.load(f)

    def answer(self,a,b,project="principal"):
        start_time=time.monotonic()
        text=(":comparar "+a+" || "+b).strip()
        path="projects/"+project+"/"
        intent=self.api(path+"intent",dict(query=text))
        assert intent["kind"]=="local" and intent["target"]==project
        job=self.api(path+"chat",dict(query=text))
        assert job["target"]==project
        cursor=""
        while time.monotonic()-start_time < 150:
            state=self.api(path+"state"+("?cursor="+cursor if cursor else ""))
            if not state.get("idle"):
                cursor=state["cursor"]
                r=next((x for x in state["runs"] if x["id"]==job["run"]),None)
                if r and r["status"] not in ("planning","executing","verifying","running"):
                    assert r["provider"]=="Local" and r["prompt"]==text and not r.get("steps")
                    reply=r["reply"]
                    verdict=None
                    if r["status"]=="done":
                        verdict=1 if reply.startswith("Sí, ") else 0 if reply.startswith("No, ") else None
                    return dict(sha=digest(a,b),status=r["status"],verdict=verdict,reply=reply,
                        evidence=r["evidence"],ms=r.get("elapsed_ms"),actions=0,provider="Local",
                        wall_ms=round(1000*(time.monotonic()-start_time),3),rss_kb=state["info"].get("rss_kb"))
            time.sleep(.03)
        raise TimeoutError("Studio")

def evaluate(root, group, exe, assets):
    spec=json.loads(PIN.read_text())
    if group in GROUPS:
        rows=pairs(root,group)
        todo=spec["groups"][group]["selected"]
    else:
        ds, v=group.split("-")
        assert ds in ("paws","stsb") and v in ("27","28")
        name="paws-validation" if ds=="paws" else "sts-test"
        assert sha(root/(name+".parquet"))==spec["prior_sources"][name+".parquet"]
        rows=pairs(root,name)
        plan=json.loads(PIN.with_name(f"nx_selection{v}.json").read_text())
        todo=[(i,digest(*rows[i])) for i in plan["sets"][ds]["ids"]]
    with tempfile.TemporaryDirectory() as d:
        p,base,key=start(exe,assets,d)
        try:
            c=Client(base,key)
            warm=c.answer("La casa es roja.","La casa es roja.")
            assert warm["verdict"]==1
            print(json.dumps(dict(exe=sha(exe),selection=sha(PIN),warm=warm)),flush=True)
            for i,h in todo:
                a,b=rows[i]
                assert h==digest(a,b)
                print(json.dumps(dict(set=group,i=i,**c.answer(a,b)),ensure_ascii=False),flush=True)
        finally:
            stop(p)

if __name__=="__main__":
    if not __debug__:raise RuntimeError("Assertions required")
    mode, root=sys.argv[1:3]
    if mode=="freeze":
        freeze(Path(root))
    elif mode=="run":
        evaluate(Path(root), sys.argv[3], *(Path(t).resolve() for t in sys.argv[4:6]))
    else:
        raise ValueError("freeze | run")
