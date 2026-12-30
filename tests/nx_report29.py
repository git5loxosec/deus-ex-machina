"""Validate paired V28 / V29 self-reports without any network or hardware attestation."""
from pathlib import Path
import hashlib, json, math, sys
from nx_report28 import CASES, BLOCK, PINS, require, validate_version

PIN29 = "6c57e4505ecd91e5d9601904558673f32e0fe9a2d78c9aadc87ceb7957664610"
EXTRA = "origen reparto límite estado unidad pasiva orden referencia".split()

def verify(d):
    require(d["schema"]=="DEM-Android-V29","formato")
    ref=validate_version(d["v28"],28,PINS[28],CASES,False)
    current=validate_version(d["v29"],29,PIN29,CASES+EXTRA,True)
    require(ref["sdk"]==current["sdk"],"versiones distintas de Android")
    for key, summary in (("v28",ref),("v29",current)):
        run=d[key]["studio"]
        rows=run["cases"]
        require(all(row["engine_ms"]<=row["wall_ms"]+2 for row in rows),"reloj inconsistente")
        summary["engine_p95_ms"]={}
        for label in summary["engine_p50_ms"]:
            values=sorted(r["engine_ms"] for r in rows if r["case"]==label)
            if len(values)>=20:
                summary["engine_p95_ms"][label]=values[math.ceil(.95*len(values))-1]
        summary["failed"]=[r["case"] for r in rows if not r["ok"]]
        summary["before"]=d[key]["before"]
        summary["after"]=d[key]["after"]
        summary["cycles"]=run["load"]["cycles"]
    work=d["v29"]["studio"]
    load=work["load"]
    repeated=work["cases"][len(CASES)+len(EXTRA):]
    require(sum(r["wall_ms"] for r in repeated)<=load["elapsed_ms"]+2,"duración menor que la carga")
    samples=load["samples"]
    temperatures=[z["battery"]["temperature_c"] for z in samples if z["battery"] and z["battery"]["temperature_c"] is not None]
    current["peak_sampled_battery_c"]=max(temperatures,default=None)
    if load["stop"]=="thermal_stop":
        require(all(not z["battery"] or (z["battery"]["temperature_c"] or 0)<43 for z in samples[:-1]),"carga posterior al límite térmico")
    complete=all((ref["checks_ok"],current["checks_ok"],ref["full_telemetry"],
                  current["full_telemetry"],current["sustained_completed"]))
    return dict(v28=ref,v29=current,complete=complete)

def unique(pairs):
    d=dict(pairs)
    require(len(d)==len(pairs),"clave duplicada")
    return d

def load_file(path):
    with path.open("rb") as f:
        raw=f.read(512001)
    require(len(raw)<=512000,"tamaño")
    report=verify(json.loads(raw,object_pairs_hook=unique))
    report["report_sha256"]=hashlib.sha256(raw).hexdigest()
    return report

if __name__=="__main__":
    try:
        result=load_file(Path(sys.argv[1]))
    except (OSError,KeyError,TypeError,IndexError,AttributeError,ValueError,OverflowError,RecursionError) as exc:
        raise SystemExit("Informe inválido. "+str(exc))
    print(json.dumps(result,ensure_ascii=False,indent=2))
    sys.exit(0 if result["complete"] else 1)
