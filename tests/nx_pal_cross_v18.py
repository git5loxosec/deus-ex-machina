"""Fixed synthetic cross-architecture checks, with CPython as arithmetic oracle."""
import json,random,subprocess,sys
from pathlib import Path
rng=random.Random(181627)
rows=[]
for i in range(100):
    a,b=[rng.randint(-999,999) for _ in range(2)]
    c=rng.choice([x for x in range(-17,18) if x])
    expr,target=[
        (f"({a} + {b}) * {c}", (a+b)*c),
        (f"{a} % {c}",a%c),
        (f"sum(range({a},{b},{c}))",sum(range(a,b,c))),
        (f"({a})**3 - {b} * {c}",a**3-b*c),
        (f"({a} - {b}) % {c}",(a-b)%c)
    ][i%5]
    prompt=('In Python, ' if i%2 else 'En Python, ')+expr
    row=dict(prompt=prompt,expected=str(target))
    for key,cmd in zip(['host','arm'],sys.argv[1:3]):
        p=subprocess.run([cmd,'--hce-nx-quick',prompt],text=True,capture_output=True,timeout=20)
        row[key]=json.loads(p.stdout) if p.returncode==0 else dict(code=p.returncode)
    row['passed']=row['arm']==row['host']==dict(actions=[],answer=str(target),source='PAL')
    rows.append(row)
Path(sys.argv[3]).write_text(json.dumps(rows,ensure_ascii=False))
print(sum(r['passed'] for r in rows),len(rows))
