import sys,subprocess,json,pathlib
cli=str(pathlib.Path(__file__).resolve().parents[1]/'scripts/hce-local.py')
def run(mode,rows):
 p=subprocess.run([sys.executable,cli,'bilingual','--assets',sys.argv[1],'--mode',mode],input=''.join(json.dumps(r)+'\n' for r in rows),text=True,capture_output=True,timeout=400)
 if p.returncode:raise RuntimeError(p.stderr[-1100:])
 out=[json.loads(x) for x in p.stdout.splitlines()]
 assert len(out)==len(rows)
 return out
tests=[{'text':'Pedro llamó a Juan antes de ir al aeropuerto.','keep':['Pedro','Juan']},{'text':'Guarda el archivo `notas.md` sin cambios.','language':'es'},{'text':'This sentence should stay in English.'},{'text':'La carpeta /home/dem existe.','language':'es'},{'text':'Guarda el documento de DEM.','language':'es'},{'text':'ZXQ0XZ','language':'es'},{'text':'La palabra boricua es importante.','keep':['boricua'],'language':'es'},{'text':'','language':'es'},{'text':'El parámetro --offline evita conexiones.','language':'es'}]
out=run('translate',tests)
checks=[]
for x,y,t in zip(tests,out,[['Pedro','Juan'],['`notas.md`'],[tests[2]['text']],['/home/dem'],['DEM'],[],['boricua'],[],['--offline']]):
 ok=all(s in y.get('english','') for s in t) if t else 'error' in y
 checks.append(dict(input=x,result=y,passed=ok and y['actions']==[]))
print(json.dumps(checks,ensure_ascii=False),flush=True)
pairs=[{'a':'La casa es roja.','b':'La casa es roja.','language':'es'},{'a':'El teatro está en Madrid.','b':'El teatro está en Lima.','language':'es'},{'a':'Hello world','b':'Hello world','language':'en'},{'a':'ZXQ0XZ','b':'El libro es azul.','language':'es'}]
out=run('hybrid',pairs)
print(json.dumps(out,ensure_ascii=False),flush=True)
