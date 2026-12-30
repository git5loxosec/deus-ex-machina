"""Validate a paired *self-report* from Termux, not an attestation. Never accepts --lab as physical."""
import collections,hashlib,json,math,statistics,sys
from pathlib import Path
from nx_report24 import CASES,require,num
PINS={27:'23148bcc540428332df58594f237f8b1c6dce67458cdcac4c16a449478e4f16b',28:'8af96c1eb7943b499bec090e8530b5e209c2b6dd773f158177f1e9f296e67c7a'}
BLOCK=['carga-semántica','carga-bilingüe','carga-traducción','carga-caliente']
def telemetry(s):
    if s is None:return False
    for field,key,low,high in [('temperature_c','temperature_source',-30,85),('percent','percent_source',0,100)]:
        x=s[field];method=s[key]
        if x is None:require(method=='unavailable','inconsistent sensor')
        else:require(type(x) in (float,int) and math.isfinite(x) and low<=x<=high and method in ('termux-api','sysfs'),'invalid sensor')
    return s['temperature_c'] is not None and s['percent'] is not None
def check(d,v):
    return validate_version(d,v,PINS[v],CASES,v==28)

def validate_version(d,v,pin,cases,stress,duration_ms=120000):
    require(type(d['version']) is int and d['version']==v and d['dem_sha256']==pin,'wrong version or binary')
    sc=d['scope']
    require(sc.get('scope')=='Termux local, autoinforme sin atestación' and sc.get('physical_checks') is True and sc.get('physical') is not False and sc['abi']=='arm64-v8a' and type(sc['sdk']) is int and sc['sdk']>=24 and sc['nonroot'] is True,'wrong platform')
    s=d['studio'];r=s['cases'];load=s['load'];n=load['cycles']
    require(s['authenticated'] is True and all(type(s[k]) is int and s[k]==0 for k in ('providers','actions')),'isolation')
    require(type(n) is int and 0<=n<=200 and type(s['smoke_count']) is int and s['smoke_count']==len(cases) and load['requested'] is stress,'mode')
    require(type(s['total']) is int and type(s['passed']) is int and s['total']==len(r) and [x['case'] for x in r]==cases+n*BLOCK,'incomplete cases')
    require(all(type(x['ok']) is bool and num(x['engine_ms']) and num(x['wall_ms']) and (x['rss_kb'] is None or num(x['rss_kb'])) for x in r),'case values')
    passed=sum(x['ok'] for x in r)
    require(s['passed']==passed and s['ok'] is (passed==len(r)),'inconsistent result')
    elapsed=load['elapsed_ms'];require(num(elapsed),'duration')
    samples=load['samples']
    if not stress:require(not n and not samples and not elapsed and load['stop']=='not_requested','unexpected load')
    else:
        require(samples and samples[0]['elapsed_ms']<10000 and load['stop'] in ('thermal_stop','iteration_cap','duration_reached'),'load missing')
        stamps=[x['elapsed_ms'] for x in samples]
        require(all(num(x) and x<=elapsed for x in stamps) and stamps==sorted(set(stamps)),'sampling')
        if load['stop']=='duration_reached':require(elapsed>=duration_ms and n>0,'short run')
        if load['stop']=='iteration_cap':require(n==200,'loop count')
    sensors=[d['before']]+[t['battery'] for t in samples]+[d['after']]
    sensor_ok=[telemetry(x) for x in sensors]
    if stress:
        # The runner measures just before load, then about every 30 s at cycle boundaries.
        hot=any(x is not None and x['temperature_c'] is not None and x['temperature_c']>=43 for x in sensors[:-1])
        require((load['stop']=='thermal_stop')==hot,'temperature / stop mismatch')
    resources=[x['rss_kb'] for x in r if x['rss_kb'] is not None]
    repeated={k:statistics.median(z['engine_ms'] for z in r if z['case']==k) for k in dict.fromkeys(x['case'] for x in r)}
    load_ok=(not stress or load['stop']=='duration_reached')
    return dict(source='Termux self-report only',version=v,sdk=sc['sdk'],smoke=sum(x['ok'] for x in r[:len(cases)]),passed=passed,total=len(r),checks_ok=s['ok'],sustained_completed=load_ok if stress else None,full_telemetry=all(sensor_ok) and len(resources)==len(r) and all(x>0 for x in resources) and (not stress or len(samples)>=2),max_rss_kb=max(resources,default=None),engine_p50_ms=repeated,elapsed_ms=elapsed,stop=load['stop'])
def verify(d):
    require(d['schema']=='DEM-Android-V28','schema')
    a=check(d['v27'],27);b=check(d['v28'],28)
    require(a['sdk']==b['sdk'],'different SDK')
    return dict(v27=a,v28=b,complete=a['full_telemetry'] and a['checks_ok'] and b['checks_ok'] and b['sustained_completed'] and b['full_telemetry'])
if __name__=='__main__':
    try:
        p=Path(sys.argv[1]);require(p.stat().st_size<=512000,'too large')
        raw=p.read_bytes();z=verify(json.loads(raw));z['report_sha256']=hashlib.sha256(raw).hexdigest()
    except (KeyError,TypeError,IndexError,AttributeError,ValueError,OverflowError) as e:raise SystemExit('Informe inválido. '+str(e))
    print(json.dumps(z,ensure_ascii=False,indent=2));sys.exit(0 if z['complete'] else 1)
