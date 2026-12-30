"""DEM V33. Read-only sampling of a separate local Studio. No scheduling changes."""
import hashlib, json, os, subprocess, tempfile, time, statistics, math
from pathlib import Path
root=Path.cwd()
syscpu=Path('/sys/devices/system/cpu')
def read(path):
    try: return path.read_text().strip()
    except (OSError,UnicodeError): return ''
def number(p):
    s=read(p)
    return int(s) if s.isdigit() else None
def cpu(c,k): return number(syscpu/f'cpu{c}'/k)
def worker(d):
    if d:
        for t in (d/'task').glob('[0-9]*'):
            if read(t/'comm')=='dem-es': return t
def sample(t):
    row=read(t/'stat').split()
    if len(row)<39: return {}
    c=int(row[38])
    times=read(t/'schedstat').split()
    return dict(core=c,khz=cpu(c,'cpufreq/scaling_cur_freq'),limit_khz=cpu(c,'cpufreq/scaling_max_freq'),
                ticks=int(row[13])+int(row[14]),major_faults=int(row[11]),
                sched_ns=[int(v) for v in times[:2] if v.isdigit()])
import http.client,re,select,threading,signal,shutil
clock=lambda: time.clock_gettime(getattr(time,'CLOCK_BOOTTIME',time.CLOCK_MONOTONIC))
epoch=clock()
def ms(): return round((clock()-epoch)*1000)
def require(ok,reason):
    if not ok: raise RuntimeError(reason)

def monitor(pid,stop,data):
    d=Path('/proc')/str(pid)
    t=None
    while not stop.wait(.8):
        try:
            if not t or not t.exists(): t=worker(d)
            if t:
                row=sample(t)
                if row: data['cpu'].append(dict(ms=ms(),**row))
        except (OSError,ValueError,IndexError):
            data['monitor_limited']=True
cases=[
('bilingüe','Compara «El niño duerme.» y «El niño descansa.»','en español e inglés','tres modelos'),
('traducción','Traduce al inglés: La casa es roja.','red','Traducción local'),
('semántica',':comparar Los científicos presentaron un informe sobre las corrientes marinas. || Mi hermana compró frutas en el mercado local.','No,','E5'),
('literal',':comparar La casa es roja. || La casa es roja.','Sí,','en español')]
class Studio:
    def __init__(self,p):
        end=clock()+45
        m=None
        buf=b''
        while clock()<end and len(buf)<65536:
            if not select.select([p.stdout],[],[],1)[0]: continue
            b=os.read(p.stdout.fileno(),4096)
            if not b: break
            buf+=b
            m=re.search(rb'http://127\.0\.0\.1:(\d+)/#key=(\w{1,256})&project=principal(?:\s|$)',buf)
            if m: break
        else: raise RuntimeError('Tiempo de inicio agotado')
        require(buf and m,'Studio no anunció la sesión')
        self.port=int(m[1])
        self.key=m[2].decode()
        self.est={}
        self.call('info',auth=False)
        info=self.call('info')
        require(info.get('nx_mobile',{}).get('revision')==33,'El motor no es V33')
        require(info.get('nx_bilingual') and info['hce']['local_only'] and info['providers']==[],'Modo local no verificado')
    def call(self,path,q=None,auth=True):
        h=http.client.HTTPConnection('127.0.0.1',self.port,timeout=25)
        try:
            headers={'Content-Type':'application/json'}
            if auth: headers['Authorization']='Bearer '+self.key
            h.request('POST' if q else 'GET','/api/'+path,json.dumps({'query':q},ensure_ascii=False).encode() if q else None,headers)
            r=h.getresponse()
            if not auth:
                require(r.status==401,'Falta autenticación')
                return
            require(r.status==200,'Error HTTP '+str(r.status))
            return json.loads(r.read())
        finally: h.close()
    def query(self,case):
        name,q,answer,evidence=case
        start=ms()
        path='projects/principal/'
        intent=self.call(path+'intent',q)
        require(intent['kind']=='local' and intent['target']=='principal','Ruta incorrecta')
        job=self.call(path+'chat',q)
        require(job['target']=='principal' and job.get('run') is not None,'Proyecto incorrecto')
        time.sleep(min(.65,.00075*self.est.get(name,40)))
        delay=.035
        while ms()-start<90000:
            state=self.call(path+'state')
            r=next((x for x in state['runs'] if x['id']==job['run']),None)
            if r and r['status'] in ('failed','done','stopped','waiting','partial','pending'):
                require(r['provider']=='Local' and r['prompt']==q and r['steps']==[],'Acción inesperada')
                ok=r['status']=='done' and answer in (r.get('reply') or '') and evidence in (r.get('evidence') or '')
                self.est[name]=r.get('elapsed_ms') or 0
                return dict(case=name,start_ms=start,wall_ms=ms()-start,engine_ms=r.get('elapsed_ms'),ok=ok,rss_kb=state.get('info',{}).get('rss_kb'))
            time.sleep(delay)
            delay=min(.16,delay*1.45)
        raise RuntimeError('Tiempo de respuesta agotado')

    def counters(self):
        return self.call('info')['nx_mobile']['counters']

def launch(wake):
    home=root/'isolated'
    (home/'cfg/dem').mkdir(parents=True)
    (home/'cfg/dem/config.toml').write_text('[providers]\n')
    (home/'work').mkdir()
    env={k:os.environ[k] for k in ('PATH','TMPDIR','PREFIX','LANG','ANDROID_ROOT','ANDROID_DATA','TERMUX_VERSION','TERMUX_APK_RELEASE') if k in os.environ}
    env.update(LD_LIBRARY_PATH=str(root),HOME=str(home),XDG_CONFIG_HOME=str(home/'cfg'),
               DEM_WORKSPACE=str(home/'work'),DEM_NX_ASSETS=str(root/'models'),DEM_LOCAL_ONLY='1',
               DEM_COST_POLICY='local-only',DEM_HCE='1',DEM_HCE_NX='1',TOKENIZERS_PARALLELISM='false',
               DEM_NX_THERMAL='1',DEM_NX_WAKE='1' if wake else '0', DEM_NX_AFFINITY='1')
    return subprocess.Popen([str(root/'dem'),'--serve','-w','0'],cwd=home,env=env,
        stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL)

def summarize(rows):
    summary={}
    for name,*_ in cases:
        a=sorted(x['engine_ms'] for x in rows if x['case']==name and isinstance(x['engine_ms'],(int,float)))
        if a:
            summary[name]=dict(count=len(a),median_ms=statistics.median(a),
                p95_ms=a[math.ceil(.95*len(a))-1],max_ms=a[-1],over_1000=sum(x>1000 for x in a))
    return summary

def notify():
    if shutil.which('termux-vibrate'):
        try: subprocess.run(['termux-vibrate','-d','500'],timeout=4,stderr=subprocess.DEVNULL)
        except (OSError,subprocess.TimeoutExpired): pass

def record(api,data,phase):
    c=api.counters()
    phase['last']=c
    if not data['native'] or data['native'][-1]['state']!=c:
        data['native'].append(dict(ms=ms(),state=c))
    if c.get('temperature') is not None:
        require(c['temperature']<43,'Pausa térmica. Deja enfriar el teléfono.')
    elif c['sensor_failures']:
        raise RuntimeError('No llegó la temperatura de Termux:API. Prueba termux-battery-status.')
    return c

def main():
    wake=False
    if shutil.which('termux-wake-lock') and shutil.which('termux-wake-unlock'):
        print('El bloqueo temporal puede aumentar el consumo. Si ya usas Wake Lock, pulsa solo Enter.')
        wake=input('Para que DEM lo solicite durante el trabajo escribe s y pulsa Enter: ').strip().lower()=='s'
    path=Path('/sdcard/Download')
    if not os.access(path,os.W_OK): path=Path.home()
    with tempfile.NamedTemporaryFile(dir=path,prefix='DEM-Android-V33-',suffix='.json',delete=False) as f: dest=Path(f.name)
    data=dict(schema='DEM-Android-V33',engine=33,dem_sha256=hashlib.sha256((root/'dem').read_bytes()).hexdigest(),
        cpu=[],native=[],phases=[],complete=False,labels='manual',wake_requested=wake)
    def save():
        with tempfile.NamedTemporaryFile(dir=path,mode='w',encoding='utf8',delete=False) as f:
            json.dump(data,f,ensure_ascii=False)
        Path(f.name).replace(dest)
    print('Informe',dest)
    save()
    p=launch(wake)
    stop=threading.Event()
    th=threading.Thread(target=monitor,args=(p.pid,stop,data),daemon=True)
    th.start()
    warned=False
    try:
        api=Studio(p)
        data['transitions']=[]
        steps=[('inicio',0,''), ('frente',45,''),
               ('fondo',45,'pulsa Inicio en Android y deja la pantalla encendida. Regresa en 70 segundos'),
               ('apagada',180,'apaga la pantalla con el botón lateral. Regresa en 3 minutos y 30 segundos'),
               ('recuperación',45,'mantén Termux visible hasta el final')]
        print('Mantén Termux visible para el inicio y la primera fase.')
        for label,duration,msg in steps:
            if msg:
                print('Siguiente fase:',label)
                print('Cuando veas AHORA, '+msg+'.')
                input('Pulsa Enter y espera el aviso AHORA. Sin límite para responder. ')
                if wake and label!='recuperación':
                    # Use a separate control while still visible, so a long prompt
                    # pause doesn't defer the wake request until after screen off.
                    print('Preparando la sesión…')
                    prep=api.query(cases[3])
                    row=dict(next_phase=label,control=prep)
                    data['transitions'].append(row)
                    c=record(api,data,row)
                    require(prep['ok'],'Control de transición fallido')
                    if not c['wake_ok']: print('Android no confirmó la solicitud de Wake Lock.')
                    save()
                print('AHORA '+msg+'.')
                time.sleep(8)
            phase=dict(label=label,start_ms=ms(),seconds=duration,cases=[])
            data['phases'].append(phase)
            print('Fase',label)
            order=[cases[i] for i in (1,0,2,3)] if label=='inicio' else cases
            while True:
                for case in order:
                    result=api.query(case)
                    phase['cases'].append(result)
                    if not result['ok']:
                        record(api,data,phase)
                        raise RuntimeError('Control fallido: '+case[0])
                    if label=='inicio' and len(phase['cases'])==1:
                        c=record(api,data,phase)
                        require(c['loaded']==['marian'],'Se cargaron modelos innecesarios al traducir')
                c=record(api,data,phase)
                if wake and c['wake_failures'] and not warned:
                    print('No se confirmó la solicitud de Wake Lock. Se registrará en el informe.')
                    warned=True
                save()
                if ms()-phase['start_ms']>=duration*1000: break
            phase['end_ms']=ms()
            phase['summary']=summarize(phase['cases'])
            print('Controles correctos',len(phase['cases']),'· bilingüe (mediana)',phase['summary']['bilingüe']['median_ms'],'ms')
            save()
            if label in ('fondo','apagada'): notify()
        data['complete']=True
    except (KeyboardInterrupt,EOFError):
        data['stop']='interrupción'
        print('Prueba interrumpida.')
    except Exception as error:
        data['stop']=str(error)[:200] if isinstance(error,RuntimeError) else type(error).__name__
        print('Se detuvo la prueba.',data['stop'])
    finally:
        stop.set()
        th.join(2)
        if p.poll() is None: p.terminate()
        try: p.wait(9)
        except subprocess.TimeoutExpired: p.kill();p.wait()
        data['exit_code']=p.returncode
        if p.returncode!=0 and wake:
            print('Cierre inesperado. Comprueba el Wake Lock en la notificación de Termux.')
        save()
        print('Informe guardado en',dest)
    return 0 if data['complete'] else 1

if __name__=='__main__':
    signal.signal(signal.SIGTERM,lambda *_:exit(143))
    raise SystemExit(main())
