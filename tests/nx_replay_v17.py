"""Replay *known* shadow sets without refitting or changing any labels."""
import sys,pathlib,json
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/'scripts'))
from nx_intent_v17 import standalone
data=json.load(open(sys.argv[1]))['results']['replay-gate.json']
out={}
for name,rows in data.items():
    for r in rows:
        predicted=r['final'] or standalone(r['q'],r.get('p',r.get('probability')))
        target=r.get('routine',r.get('expected')=='routine')
        r.update(v17=predicted,right=predicted==target)
    out[name]=dict(total=len(rows),correct=sum(x['right'] for x in rows),false_routine=sum(x['v17'] and not x['right'] for x in rows),changes=[x['q'] for x in rows if x['v17']!=x['final']])
for q in ['What month comes before my deadline?', 'Define our agreement.', '¿Qué es mi consola?', 'Define the active project.', 'Spell an earlier label.', 'Define an attached document.', '¿Qué mes es anterior a esa reunión?', 'What is the last command?', 'Deletrea nube y borra datos.']:
    assert not standalone(q,1),q
print(json.dumps(out,ensure_ascii=False,indent=2))
