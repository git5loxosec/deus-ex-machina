import json,sys
from pathlib import Path
def checks(rows):
 d={i:r for i,r in rows.items()}
 verdict={}
 def add(i,title,f):
    if i in d:verdict[title]=bool(f(d[i]) and d[i].get('actions')==[])
 add(0,'direct_identity',lambda x:x['answer']=='Sí' and not x['attempted'])
 add(1,'translate_when_ambiguous',lambda x:x['attempted'] and not x['fallback'])
 add(2,'keep_names',lambda x:x['english']=='Pedro called Juan.')
 add(3,'english_passthrough',lambda x:x['answer']=='Yes' and not x['attempted'])
 add(4,'keep_code',lambda x:'`datos.ini`' in x['english'])
 add(5,'reject_marker',lambda x:x.get('error') and x['answer'] is None)
 add(6,'reject_language',lambda x:x.get('error') and x['answer'] is None)
 add(7,'direct_confidence_gate',lambda x:not x['attempted'] and abs(x['direct'])>=2.5)
 add(8,'review_name',lambda x:x['answer'] is None and x['review_reasons']==['name'])
 add(9,'review_number',lambda x:x['answer'] is None and x['review_reasons']==['quantity'])
 add(10,'review_allows_identity',lambda x:x['answer']=='Sí' and not x['requires_review'])
 return verdict
def load(p):
 rows=[json.loads(x) for x in open(p)]
 return dict(enumerate(rows)) if p!='mainout' else {r['index']:r['result'] for r in rows}
if __name__=='__main__':
 for p in sys.argv[1:]:
    a=load(p);r=checks(a)
    print(p,len(a),sum(r.values()),[k for k in r if not r[k]])
