"""Check the *self-reported* V24 phone results. Does not attest the hardware."""
import hashlib, json, math, statistics, sys
from pathlib import Path
PIN = '4c05a95c5b7d817628c8a468117d7268240abcc93a952c99d57866a10f752694'
CASES = 'igual cifras archivo agente lugar negación alcance inerte incompleta marcador variantes semántica'.split() + ['bilingüe','traducción','caliente']*3
def require(x,why):
    if not x:
        raise ValueError(why)
def num(x):
    return type(x) in (int,float) and math.isfinite(x) and x>=0
def validate(d):
    require(d['version']==24 and d['dem_sha256']==PIN,'versión o binario desconocido')
    scope=d['scope']
    require(scope.get('physical_checks') is True and scope.get('physical') is not False
            and scope.get('scope')=='Termux local, autoinforme sin atestación','no es un autoinforme de Termux')
    require(scope['abi']=='arm64-v8a' and type(scope['sdk']) is int and scope['sdk']>=24 and scope['nonroot'] is True,'plataforma incorrecta')
    st=d['studio']
    require(st['authenticated'] is True and all(type(st[k]) is int and st[k]==0 for k in ['providers','actions']),'aislamiento no confirmado')
    rows=st['cases']
    require([r['case'] for r in rows]==CASES and st['total']==len(CASES),'secuencia incompleta')
    require(all(type(r['ok']) is bool and num(r['engine_ms']) and num(r['wall_ms']) and (r['rss_kb'] is None or num(r['rss_kb'])) for r in rows),'métrica inválida')
    passed=sum(r['ok'] for r in rows)
    ok=passed==len(CASES)
    require(st['passed']==passed and st['ok'] is ok,'resumen inconsistente')
    for k in ('before','after'):
        sample=d[k]
        if sample is None:continue
        pct=sample['percent']
        require(pct is None or num(pct) and pct<=100,'porcentaje inválido')
        temp=sample['temperature_c']
        require(temp is None or type(temp) in (int,float) and math.isfinite(temp),'temperatura inválida')
    return dict(source='autoinforme, sin atestación de hardware',ok=ok,passed=passed,total=len(CASES),
                failed=[r['case'] for r in rows if not r['ok']],sdk=scope['sdk'],first_wall_ms=rows[0]['wall_ms'],
                max_sampled_rss_kb=max((r['rss_kb'] for r in rows if r['rss_kb'] is not None),default=None),
                p50_engine_ms_by_case={k:statistics.median(r['engine_ms'] for r in rows if r['case']==k) for k in dict.fromkeys(CASES)},
                before=d['before'],after=d['after'])
if __name__=='__main__':
    raw=Path(sys.argv[1]).read_bytes()
    if len(raw)>65536:raise SystemExit('Informe demasiado grande')
    try: result=validate(json.loads(raw))
    except (KeyError,TypeError,ValueError,AttributeError,OverflowError) as e:raise SystemExit('Informe no válido: '+str(e))
    result['report_sha256']=hashlib.sha256(raw).hexdigest()
    print(json.dumps(result,ensure_ascii=False,indent=2))
    sys.exit(0 if result['ok'] else 1)
