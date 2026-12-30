"""Authenticated isolated CLI fixtures. Temporal filtering, session leases, transport recovery, batch race."""
from pathlib import Path
import os,sys,subprocess,tempfile,json,time,sqlite3
bin=Path(os.environ['DEM_TEST_BIN']).resolve()
server_code=Path(__file__).with_name('mcp_discovery.py').read_text().split('SERVER = r"""')[1].split('"""')[0]
server_code=server_code.replace('root=pathlib.Path(sys.argv[1])','''root=pathlib.Path(sys.argv[1])
count=root/"starts"
with count.open("a") as f:f.write("x")
if mode=="retry" and len(count.read_text())==1:sys.exit(0)
''').replace('content=path.read_text()', '''content=path.read_text()
        if mode=="late" and path.name=="b.txt":(root/"a.txt").write_text("changed")''')
with tempfile.TemporaryDirectory() as tmp:
    d=Path(tmp)
    env={k:os.environ.get(k,'') for k in ['PATH','LD_LIBRARY_PATH']}
    env.update(HOME=tmp,XDG_CONFIG_HOME=tmp+'/cfg',DEM_WORKSPACE=tmp+'/work',DEM_LOCAL_ONLY='1',DEM_MCP_NODE=sys.executable)
    def run(*args,stdin='',mode='normal',good=True):
        p=d/(mode+'.py')
        p.write_text(server_code)
        r=subprocess.run([bin,*args],env=dict(env,DEM_MCP_FILESYSTEM=str(p)),input=stdin,capture_output=True,text=True,timeout=24)
        assert (r.returncode==0)==good,(args,r.stderr)
        return r.stdout
    assert json.loads(run('-q',':evolucion'))['eligible']==0
    home=d/'work/projects/principal'
    root=home/'mcp-docs';root.mkdir()
    for name in 'ab':(root/(name+'.txt')).write_text('ok-'+name)
    def reads(mode,starts):
        (root/'starts').unlink(missing_ok=True)
        out=run('--no-web',stdin=':mcp leer a.txt\n:mcp leer b.txt\nexit\n',mode=mode)
        assert 'ok-a' in out and 'ok-b' in out and len((root/'starts').read_text())==starts,out
    reads('normal',1)
    reads('retry',2)
    run('-q',':mcp lote ["a.txt","b.txt"]',mode='late',good=False)
    assert (root/'a.txt').read_text()=='changed'
    now=int(time.time())
    with sqlite3.connect(home/'.presence/memory.db') as c:
        for i,ago in enumerate([999999,900,300,-99999],1):
            c.execute('INSERT INTO runs(seq,id,data) VALUES(?,?,?)',(i,str(i),json.dumps(dict(created=now-ago,status="done",id=str(i)))))
            c.execute("INSERT INTO recall(rowid,summary) VALUES(?,'proyecto ultramar')",(i,))
    events=json.loads(run('-q',':cronologia 1 ultramar'))['events']
    assert [x['seq'] for x in events]==[2,3]
    assert json.loads(run('-q',':cronologia 1 termostato'))['abstain']
    run('-q',':cronologia 0 ultramar',good=False)
    print('PASS MCP single process, recovery, postcondition, chronological recall, abstention, invalid window')
