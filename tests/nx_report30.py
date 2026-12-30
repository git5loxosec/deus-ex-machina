"""Private Android ABBA report. A local self-report is not hardware attestation."""
from pathlib import Path
import hashlib,json,math,sys,statistics
from nx_report29 import unique,CASES,EXTRA,BLOCK,PIN29
from nx_report28 import require,validate_version,telemetry,num

PIN30="215219e8f573c2c7ca5b00d93800b44ba49e196ea6af5b67e9ad3415f3770305"
CASES30=CASES[:10]+["primera-traducción"]+CASES[10:]+EXTRA
ORDER=(29,30,30,29)
HERE=Path(__file__).resolve().parent

def sensor(x):
    if x is None:return False
    full=telemetry(x)
    require(num(x['read_ms']) and x['api_status'] in ('timeout','exit_error','launch_error','missing',
        'invalid_utf8','invalid_json','incomplete','ok'),'sensor operation')
    require(x['plugged'] in (None,'UNPLUGGED','PLUGGED_AC','PLUGGED_USB','PLUGGED_WIRELESS','PLUGGED_DOCK'),'plugged')
    counter=x['charge_counter']
    require(counter is None or type(counter) is int and counter>0,'counter')
    if x['api_status']=='ok':require(full and x['percent_source']==x['temperature_source']=='termux-api','api readings')
    return full

def validate_profile(rows,version):
    require(type(rows)==list and len(rows)<=100,'profile')
    if version==29:require(not rows,'profile for prior version')
    models=json.loads((HERE.parent/'tools/nx-native/src/bilingual.json').read_text())
    keys=[]
    for r in rows:
        require(r['asset'] in models and type(r['us']) is int and r['us']>=0 and type(r['ok']) is bool,'profile fields')
        expected=('session' if r['asset'].endswith('.onnx') else 'vocabulary' if r['asset']=='vocab.json' else 'tokenizer')
        require(r['stage'] in ('digest',expected),'profile stage')
        if r['ok']:keys.append((r['asset'],r['stage']))
    return version==29 or len(keys)==len(set(keys))==len(models)*2

def verify(data):
    require(data['schema']=='DEM-Android-V30','schema')
    runs=data['runs']
    require(type(runs)==list and 1<=len(runs)<=4,'run count')
    ok=True
    out=[]
    sdk=None
    for j,d in enumerate(runs):
        v=ORDER[j]
        pin=PIN29 if v==29 else PIN30
        require(d['version']==v and d['dem_sha256']==pin,'wrong order or binary')
        sc=d['scope']
        require(sc.get('scope')=='Termux local, autoinforme sin atestación' and sc.get('physical_checks') is True
                and sc.get('physical') is not False and sc['nonroot'] is True and sc['abi']=='arm64-v8a'
                and type(sc['sdk']) is int and sc['sdk']>=24,'scope')
        if sdk is None:sdk=sc['sdk']
        require(sdk==sc['sdk'],'android version')
        if d.get('stop')=='thermal_stop':
            require(j==len(runs)-1 and sensor(d['before']) and d['before']['temperature_c']>=43 and 'studio' not in d,'thermal preflight')
            out.append(dict(version=v,stop='thermal_stop'));ok=False;break
        s=validate_version(d,v,pin,CASES30,True,duration_ms=60000)
        require(num(d['startup_ms']),'startup')
        prof=validate_profile(d['profile'],v)
        rows=d['studio']['cases']
        require(all(t['engine_ms']<=t['wall_ms']+2 for t in rows),'inconsistent clocks')
        load=d['studio']['load']
        samples=load['samples']
        sensors=[d['before']]+[q['battery'] for q in samples]+[d['after']]
        complete=all([sensor(x) for x in sensors])
        hot=any(x and (x.get('temperature_c') or 0)>=43 for x in sensors)
        if hot:require(j==len(runs)-1,'run after thermal limit')
        if load['stop']=='thermal_stop':
            require(all(not x or (x['temperature_c'] or 0)<43 for x in sensors[:-2]),'work after thermal limit')
        for a,b in zip(samples,samples[1:]):
            require(b['elapsed_ms'] >= (a['elapsed_ms']//1000+15)*1000,'sample interval')
        tail=rows[len(CASES30):]
        wall=sum(x['wall_ms'] for x in tail)
        polls=sum(x['battery']['read_ms'] for x in samples if x['battery'])
        require(wall+polls<=load['elapsed_ms']+2,'load timing')
        z=[x['temperature_c'] for x in sensors if x and x['temperature_c'] is not None]
        counters=all(x and x['plugged']=='UNPLUGGED' and x['charge_counter'] for x in sensors)
        cycle_ms=[sum(x['engine_ms'] for x in tail[k:k+4]) for k in range(0,len(tail),4)]
        s.update(startup_ms=d['startup_ms'],cycles=load['cycles'],profile_complete=prof,
           battery_peak_c=max(z,default=None),poll_ms=polls,load_wall_ms=wall,
           counter_delta_raw=sensors[0]['charge_counter']-sensors[-1]['charge_counter'] if counters else None,
           cycle_p50_ms=statistics.median(cycle_ms) if cycle_ms else None,
           first_translation_and_rejection_ms=rows[9]['engine_ms']+rows[10]['engine_ms'])
        out.append(s)
        ok=ok and all((s['full_telemetry'],s['checks_ok'],s['sustained_completed'],prof,complete,
                    len(samples)>=3,not hot))
    return dict(complete=bool(ok and len(runs)==4),runs=out)

def load_file(path):
    with path.open('rb') as f:raw=f.read(1024001)
    require(len(raw)<=1024000,'size')
    data=json.loads(raw,object_pairs_hook=unique)
    result=verify(data)
    result['report_sha256']=hashlib.sha256(raw).hexdigest()
    return result

if __name__=='__main__':
    try:r=load_file(Path(sys.argv[1]))
    except (OSError,KeyError,TypeError,IndexError,AttributeError,ValueError,OverflowError,RecursionError) as e:
        raise SystemExit('Informe inválido. '+str(e))
    print(json.dumps(r,ensure_ascii=False,indent=2))
    sys.exit(0 if r['complete'] else 1)
