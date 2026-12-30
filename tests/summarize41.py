"""Aggregate independent host invocations of nx_batch41.py. Run in the results directory."""
import json,math,statistics as stats,sys
from pathlib import Path
def load(x):
 return json.loads((Path(sys.argv[1])/(x+'.json')).read_text())
def measure(x):
 x=sorted(x)
 return dict(n=len(x),median_ms=round(stats.median(x),4),p95_ms=x[math.ceil(.95*len(x))-1],max_ms=max(x),under500=sum(v<500 for v in x))
def summary(d):
 return dict(wall=measure([r['wall_ms'] for r in d]), engine=measure([r['engine_ms'] for r in d]))
trials=[load('ab'+str(i)) for i in range(1,4)]
ss=[s for d in trials for s in d['sessions']]
def results(v):
 sessions=[s for s in ss if s['version']==v]
 blocks=[s["phases"][1]["cases"] for s in sessions]
 rec=[r for b in blocks for r in b]
 assert len(rec)==180 and len({r['query_sha256'] for r in rec})==30
 for r in rec:assert r['hits']==0 and r['ok']
 return dict(fresh=summary(rec),no_load=summary([r for b in blocks[::2] for r in b]),load=summary([r for b in blocks[1::2] for r in b]),
   launch_to_first=measure([s["launch_to_first_ms"] for s in sessions]),
   by_type={k:summary([r for r in rec if r['case']==k]) for k in sorted({r['case'] for r in rec})},
   rss_max_reported_kib=max((r.get('rss_kb') or 0 for r in rec)),
   missed=[dict(session=n+1,position=j+1,category=r["case"],wall_ms=r["wall_ms"],engine_ms=r["engine_ms"]) for n,b in enumerate(blocks) for j,r in enumerate(b) if max(r['wall_ms'],r['engine_ms'])>=500])
for d in trials:
 c=d['comparison']
 assert d['order']==[41,40,40,41] and d['complete'] and d['passed'] and c['controls_ok'] and c['three_cpus'] and c['no_reuse_on_fresh'] and c['competition_verified']
 assert c['equal_outputs']==60 and c['equivalent_answers']==60 and not c['goal_met']
 assert len(d["sessions"][-1]["semantic41"])==6 and all(z["ok"] for z in d["sessions"][-1]["semantic41"])
aggregate={str(v):results(v) for v in (40,41)}

for v,row in aggregate.items():
    print("V"+v)
    for k in ["no_load","load","fresh","launch_to_first"]:
        group=row[k].get("wall",row[k])
        print(k,"mediana %.1f ms · p95 %.1f ms · <500 ms %d/%d" %
              (group["median_ms"], group["p95_ms"], group["under500"], group["n"]))
(Path(sys.argv[1])/"resumen.json").write_text(json.dumps(aggregate,allow_nan=False,indent=2)+"\n")
