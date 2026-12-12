"""Mide el flujo local. Sin credenciales ni servicios de IA, directorio temporal."""
import os,statistics,subprocess,tempfile,time,sys
exe=sys.argv[1] if len(sys.argv)>1 else 'dem'
with tempfile.TemporaryDirectory() as root:
    env={**os.environ, 'HOME':root,'DEM_WORKSPACE':root+'/workspace','XDG_CONFIG_HOME':root+'/.config'}
    for p in ['GEMINI','MIMO','DEEPSEEK','OPENAI']:env.pop(p+'_API_KEY',None)
    def run(text):
        t=time.perf_counter()
        out=subprocess.check_output([exe,'-q',text],env=env,timeout=20,text=True)
        return (time.perf_counter()-t)*1000,out
    first,result=run(':status')
    print('Primera ejecución más :status · %.2f ms'%first)
    print(result)
    run(':remember El proyecto se llama Orión')
    for cmd in [':files',':memory',':status']:
        results=sorted(run(cmd)[0] for _ in range(30))
        print(f'{cmd} · 30 procesos · mediana {statistics.median(results):.2f} ms · p95 {results[28]:.2f} ms')
