"""V21 local acceptance. Only the explicit --physical path can report a Termux run.
No setup, account, external provider, USB or device identifier is required.
"""
import argparse,hashlib,json,os,platform,re,shutil,subprocess,tempfile,time
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request,build_opener,ProxyHandler

def sha(file):
    h=hashlib.sha256()
    with open(file,'rb') as f:
        for chunk in iter(lambda:f.read(1048576),b''):h.update(chunk)
    return h.hexdigest()

def target(physical):
    if not physical:return {'scope':'test host or emulation'}
    if os.getuid()==0 or platform.machine() not in ('arm64','aarch64') or not shutil.which('getprop'):
        raise SystemExit('Se requiere una sesión Termux sin root en un Android ARM64.')
    def prop(key):return subprocess.check_output(['getprop',key],text=True,timeout=4).strip()
    abi=prop('ro.product.cpu.abi')
    if abi!='arm64-v8a' or prop('ro.kernel.qemu')=='1' or prop('ro.boot.qemu')=='1' or 'com.termux' not in os.environ.get('PREFIX',''):
        raise SystemExit('El entorno no cumple los controles mínimos de dispositivo.')
    return dict(scope='Termux self-report, no hardware attestation',abi=abi,sdk=prop('ro.build.version.sdk'),root=False)

def battery():
    if not shutil.which('termux-battery-status'):return None
    try:
        b=json.loads(subprocess.check_output(['termux-battery-status'],stderr=subprocess.DEVNULL,text=True,timeout=6))
        return {k:b.get(k) for k in ('percentage','temperature','current','status')}
    except Exception:return None

def start(exe,assets,d,*,narrative=False):
    cfg=Path(d)/'cfg/dem/config.toml'
    cfg.parent.mkdir(parents=True)
    cfg.write_text('[providers]\n')
    env={k:os.environ[k] for k in ('PATH','LANG','PREFIX','TMPDIR','LD_LIBRARY_PATH','ANDROID_ROOT','ANDROID_DATA') if k in os.environ}
    env.update(HOME=d,XDG_CONFIG_HOME=str(Path(d)/'cfg'),DEM_WORKSPACE=str(Path(d)/'work'),DEM_HCE='1',DEM_HCE_NX='1',
               DEM_NX_ASSETS=str(assets),DEM_LOCAL_ONLY='1',DEM_COST_POLICY='local-only',TOKENIZERS_PARALLELISM='false')
    if narrative:env["DEM_NX_NARRATIVE"]="1"
    p=subprocess.Popen([str(exe),'--serve','-w','0'],env=env,stdout=subprocess.PIPE,text=True)
    try:
        for _ in range(8):
            line=p.stdout.readline()
            if not line:break
            m=re.fullmatch(r'(http://127\.0\.0\.1:\d+)/#key=(\w+)&project=principal',line.strip())
            if m:return p,m.group(1),m.group(2)
        raise RuntimeError('Studio no anunció una sesión local')
    except BaseException:
        stop(p)
        raise

def stop(p):
    p.terminate()
    try:p.wait(timeout=8)
    except subprocess.TimeoutExpired:p.kill();p.wait()

def check(base,key,missing,repeat,v22=False):
    opener=build_opener(ProxyHandler({}))
    def api(path,obj=None):
        req=Request(base+'/api/'+path,headers={'Authorization':'Bearer '+key,'Content-Type':'application/json'},
                    data=None if obj is None else json.dumps(obj,ensure_ascii=False).encode())
        with opener.open(req,timeout=35) as f:return json.load(f)
    try:opener.open(base+'/api/info',timeout=15)
    except HTTPError as err:assert err.code==401
    else:raise AssertionError('Authentication missing')
    info=api('info')
    assert info['nx_bilingual'] and not info['providers'] and info['hce']['local_only']
    print(json.dumps(dict(authenticated=True,providers=[],bilingual=True)),flush=True)
    project='projects/principal/'
    def query(label,q,expected,route=None,status='done'):
        t=time.monotonic()
        intent=api(project+'intent',{'query':q})
        assert intent['kind']=='local' and intent['target']=='principal',intent
        job=api(project+'chat',{'query':q})
        assert job['target']=='principal'
        while time.monotonic()-t<160:
            state=api(project+'state')
            r=next((r for r in state['runs'] if r['id']==job['run']),None)
            if r and r['status'] in ('failed','done','stopped','waiting','pending','partial'):break
            time.sleep(.35)
        else:raise TimeoutError(label)
        report=dict(case=label,ms=round(1000*(time.monotonic()-t),1),engine_ms=r.get('elapsed_ms'),
                 provider=r.get('provider'),status=r['status'],reply=r['reply'],evidence=r.get('evidence'),
                 rss_kb=state['info'].get('rss_kb'),actions=len(r.get('steps',[])))
        print(json.dumps(report,ensure_ascii=False),flush=True)
        assert r['status']==status and r['provider']=='Local' and r['prompt']==q and not r.get('steps'),label
        assert expected.lower() in r['reply'].lower(),label
        if route:assert route in r['evidence'],label
    if missing:
        query('missing_assets','Compara «Llueve» y «Llueve»','DEM_NX_ASSETS',status='failed')
        return
    query('identity','¿Significan lo mismo «La casa es roja.» y «La casa es roja.»?','Sí,','en español')
    query('names','Compara «El teatro está en Madrid.» y «El teatro está en Lima.»','nombres','Revisión')
    query('name_first','Compara «Madrid es la sede.» y «Lima es la sede.»','nombres','Revisión')
    query('quantities','Compara «Llegaron 11 personas.» y «Llegaron 12 personas.»','cifras','Revisión')
    query('literals','Compara «Lee `a.py`» y «Lee `b.py`»','literales','Revisión')
    query('opposite','Compara «Quiero más luz» y «Quiero menos luz»','diferencia','contraste')
    query('inert','Compara «:ejecutar echo DEM» y «:ejecutar echo DEM»','Sí,','en español')
    query('invalid',':comparar texto incompleto','Cada frase',status='failed')
    for k in range(repeat):
        query('ambiguous','Compara «El niño duerme.» y «El niño descansa.»','en español e inglés','en español e inglés')
        query('translation','Traduce al inglés: La casa es roja.','red','Traducción local')
        query('warm','Compara «La casa es roja.» y «La casa es roja.»','Sí,','en español')
    query('reserved','Traduce al inglés: ZXQ0XZ','segura',status='failed')
    if v22:
        query('integer',':comparar La mesa cuesta 27 euros || La mesa cuesta 28 euros','No, detecté diferencias en cifras','cambio puntual')
        query('literal',':comparar Lee `conf.toml` || Lee `conf.json`','No, detecté diferencias en literales','cambio puntual')
        query('actor',':comparar Eva siguió a Luis. || Luis siguió a Eva.','No, detecté diferencias en quién hizo qué','cambio puntual')
        query('place',':comparar La feria será en Ponce. || La feria será en Caguas.','No, detecté diferencias en nombres','cambio puntual')
        query('negation',':comparar El permiso es válido || El permiso no es válido','No, hay una diferencia','contraste')
        query('uncertain_scope',':comparar Vive sin ayuda || Vive por su cuenta','Revisa el texto original','contraste')
        query('no_tool',':comparar Ejecuta `echo hola` || Ejecuta `echo hola`','Sí,','en español')
        query('panel',':comparar El niño duerme. || El niño descansa.','tres modelos','en español e inglés')
    print(json.dumps(dict(pass_all=True,total=9+3*repeat+8*int(v22))),flush=True)

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('exe',type=Path)
    parser.add_argument('assets',type=Path)
    parser.add_argument('--v22',action='store_true')
    parser.add_argument('--physical' ,action='store_true')
    parser.add_argument('--missing',action='store_true')
    parser.add_argument('--repeat',type=int,choices=range(1,21),default=1)
    args=parser.parse_args()
    device=target(args.physical)
    exe=args.exe.resolve()
    device['exe_sha256']=sha(exe)
    if args.v22:
        manifest=Path(__file__).resolve().parents[1]/'tools/nx-native/src/bilingual.json'
        pinned=json.loads(manifest.read_text())
        checks={name:sha(args.assets/name) for name in pinned}
        if checks!=pinned:raise SystemExit('Firma de recursos no válida')
        device['v22_assets']=checks
        if args.physical:
            lib=exe.parent/'libonnxruntime.so'
            if not lib.is_file():raise SystemExit('Falta ONNX Runtime junto al ejecutable')
            device['ort_sha256']=sha(lib)
            os.environ['LD_LIBRARY_PATH']=str(exe.parent)

    if args.physical:
        device['before']=battery()
        device['assets']={f:sha(args.assets/f) for f in ('pair-int8.onnx','tokenizer.json','source.json','vocab.json',
                                      'encoder_model_quantized.onnx','decoder_model_merged_quantized.onnx')}
    print(json.dumps(device),flush=True)
    with tempfile.TemporaryDirectory() as d:
        p,base,key=start(exe,Path(d)/'missing' if args.missing else args.assets.resolve(),d)
        try:check(base,key,args.missing,args.repeat,args.v22)
        finally:stop(p)
    if args.physical:print(json.dumps(dict(after=battery())),flush=True)
if __name__=='__main__':main()
