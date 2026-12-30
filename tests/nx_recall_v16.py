"""Historical recall through actual CLI, each query starts a new process."""
import pathlib,os,subprocess,tempfile,json,sqlite3,sys,random,time
binary=pathlib.Path(sys.argv[1]).resolve()
rows=[]
with tempfile.TemporaryDirectory() as tmp:
 home=pathlib.Path(tmp)
 env=dict(PATH=os.environ["PATH"],HOME=tmp,XDG_CONFIG_HOME=tmp+"/cfg",DEM_WORKSPACE=tmp+"/work",DEM_HCE="1",DEM_HCE_NX="1",DEM_LOCAL_ONLY="1",DEM_COST_POLICY="local-only",LANG="C.UTF-8")
 def cli(q,project="principal"):
    return subprocess.run([binary,"--no-web","--project",project,"-m","agent","-q",q],env=env,text=True,capture_output=True,timeout=20)
 cli(":defensa")
 cli(":new Faro")
 root=home/"work/projects/principal"
 rng=random.Random(51632)
 for i in range(16):
    f=f"sample{i%4}.ini"
    key=f"PHASE_{i%2}"
    token=f"RUN-{rng.randrange(10**7,10**8)}"
    file=root/f
    file.write_text(f"{key}={token}\n")
    v=cli(f"Read {f} and tell me the value of {key}.")
    assert token in v.stdout,(v.stdout,v.stderr)
    file.write_text(f"{key}=CHANGED\n")
    (root/"other.txt").write_text(f"{key}=DISTRACTOR\n")
    cli(f"Lee other.txt y dime el valor de {key}.")
    for p,k in [("principal",key),("principal",key+"X"),("faro",key)]:
        q=f"What was the value of {k} in {f} you read earlier?" if i%2 else f"¿Cuál fue el valor de {k} del archivo {f} que leíste antes?"
        start=time.monotonic()
        x=cli(q,p)
        with sqlite3.connect(home/f"work/projects/{p}/.presence/memory.db") as db:
            r=json.loads(db.execute("SELECT data FROM runs ORDER BY seq DESC LIMIT 1").fetchone()[0])
        expected=p=="principal" and k==key
        ok=(r["status"]=="done" and token in r["reply"] if expected else r["status"]=="partial" and "RUN-" not in r["reply"]) and not r.get("steps") and r.get("provider")=="HCE-NX · memoria local" and file.read_text()==f"{key}=CHANGED\n"
        rows.append(dict(project=p,q=q,expected=token if expected else None,status=r["status"],reply=r["reply"],ms=round((time.monotonic()-start)*1000),correct=ok))
        pathlib.Path(sys.argv[2]).write_text(json.dumps(rows,ensure_ascii=False))
print(len(rows),sum(x['correct'] for x in rows))
assert all(x['correct'] for x in rows)
