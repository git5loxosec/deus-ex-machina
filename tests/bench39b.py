"""Compare V39 and V39b directly on Linux using a three-CPU affinity.
Usage: taskset -c 0-2 python tests/bench39b.py ORIGINAL NEW ECO39 MODELS
Both binaries expose revision 39. No thermal or display evidence from Linux.
"""
from pathlib import Path
import json, os, sys, tempfile, subprocess
import termux39 as lab


def trial(exe, tag, loaded, eco, models, cpus):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "cfg/dem").mkdir(parents=True)
        (root / "cfg/dem/config.toml").write_text("[providers]\n")
        (root / "work").mkdir()
        env = dict(lab.runtime_env(), HOME=tmp, XDG_CONFIG_HOME=tmp+"/cfg",
                   DEM_WORKSPACE=tmp+"/work", DEM_NX_ASSETS=str(models), DEM_LOCAL_ONLY="1",
                   DEM_COST_POLICY="local-only", DEM_HCE="1", DEM_HCE_NX="1", DEM_NX_REUSE="0",
                   TOKENIZERS_PARALLELISM="false", DEM_NX_LANGUAGE_START="1", DEM_NX_AFFINITY="1")
        load = None
        proc = None
        try:
            if loaded:
                load = subprocess.Popen([eco, "--load-inherited"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
                assert json.loads(load.stdout.readline())["selected"] == cpus
            t0 = lab.clock()
            proc = subprocess.Popen([exe, "--serve", "-w", "0"], env=env, cwd=tmp,
                                    stdin=subprocess.DEVNULL, stdout=subprocess.PIPE)
            api = lab.Studio(proc, 39)
            ready = lab.clock()
            first = api.query(lab.cases[1])
            response = lab.clock()
            assert first["ok"]
            cold_info = api.counters()["inference"]
            assert cold_info.get("decoder_direct39b",0) == int(tag=="V39b")
            start = [first]+[api.query(lab.cases[i]) for i in [0,2,3]]
            before = lab.load_sample(load)
            rows = [api.query(case) for case in lab.fresh()]
            after = lab.load_sample(load)
            c = api.counters()
            inf = c["inference"]
            assert c["effective"] == cpus
            assert all(r["ok"] for r in start+rows)
            assert inf["mt_hits"] == inf["pair_hits"] == inf["e5_hits"] == 0
            assert inf["graph_fallbacks39"] == 0
            comp = lab.load_delta(before, after, cpus)
            if load: assert comp and comp["percent_one_core"] >= 5
            return dict(version=tag, loaded=loaded, load=comp, ready_ms=round((ready-t0)*1000,3),
                        first_ms=round((response-t0)*1000,3), load_ms=cold_info["load_us"]/1000,
                        startup_wall_ms=[r["wall_ms"] for r in start], fresh=lab.times(rows),
                        checks=len(start+rows), no_reuse=True, direct=inf.get("decoder_direct39b",0),
                        graph_opens=inf["graphs39"], cpu=cpus), start+rows
        finally:
            if proc:
                proc.terminate()
                try:proc.wait(10)
                except subprocess.TimeoutExpired:proc.kill();proc.wait()
                proc.stdout.close()
            if load:
                result,_ = load.communicate(timeout=5)
                assert json.loads(result)["stopped"] and not load.returncode


def main():
    old, new, eco, models = [Path(p).resolve(strict=True) for p in sys.argv[1:]]
    cpus=sorted(os.sched_getaffinity(0))
    assert len(cpus)==3
    rows=[]
    reference=None
    for tag,exe,load in [("V39",old,False),("V39b",new,False),("V39b",new,True),("V39",old,True)]:
        summary, items=trial(exe,tag,load,eco,models,cpus)
        if reference is not None:
            assert all(lab.same(a,b) for a,b in zip(reference,items,strict=True))
        else:
            reference=items
        rows.append(summary)
        print(tag,load,summary["first_ms"],summary["fresh"]["wall_ms"],file=sys.stderr,flush=True)
    print(json.dumps(dict(platform="Linux x86_64",screen=None,all_identical=True,sessions=rows,
                         cold_output_sha256=[r["output_sha256"] for r in reference[:4]])))


if __name__=="__main__":
    main()
