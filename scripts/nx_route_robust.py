"""Prospective robust E5 head training. Never promotes or replaces shipped head.

Train/calibration on disjoint internally generated topic groups plus original
train/cal only. Evaluate frozen V15 diagnostic and an independent new holdout.
All data are non-sensitive synthetic requests, not real traffic.
"""
import argparse, hashlib, json, re, time
from pathlib import Path
import numpy as np
from sklearn.linear_model import LogisticRegression
from nx_e5 import Encoder, batched, probability, MODEL_SHA, TOKENIZER_SHA, REVISION, bounds
from nx_corpus import augmented
from nx_context_gate import veto

# Broad, language-level context/action categories. A veto can only abstain.
CONTEXT = re.compile(r"\b(?:my|our|your|mine|ours|yours|mi|mis|nuestro|nuestra|nuestros|nuestras|tu|tus|m[ií]o|m[ií]a|"
    r"current|currently|latest|most recent|prior|earlier|yesterday|today|now|just|previously|"
    r"actualmente|ahora|hoy|ayer|recientemente|anteriormente|reci[eé]n|pendiente|pending|"
    r"uploaded|attached|saved|recorded|installed|measured|sub[ií]|adjunt[aeé]|guardad[oa]s?|registrad[oa]s?|instalad[oa]s?|medid[oa]s?|"
    r"we agreed|we discussed|you (?:showed|sent|said|suggested|launched|changed|created)|"
    r"que (?:te|me|nos) (?:mostr[oóé]|enseñ[oóé]|dijiste|enviaste|sugeriste)|que (?:abrimos|acordamos|encontramos)|"
    r"after (?:the|those|your) changes|despu[eé]s de (?:los|tus|las|mis) cambios|"
    r"on (?:my|the) phone|en (?:mi|el) tel[eé]fono|"
    r"terminal output|salida de la terminal|screenshot|captura|workspace|repositorio|repository|"
    r"dem|build\.log|prefs\.ini)\b",re.I)
ACTION = re.compile(r"^(?:please\s+|por favor\s+)?(?:create|edit|replace|modify|run|execute|inspect|verify|review|update|"
    r"check|compare|find|determine|choose|select|restore|repair|fix|delete|rename|move|install|compile|audit|"
    r"crea|edita|sustituye|reemplaza|modifica|ejecuta|inspecciona|verifica|revisa|actualiza|comprueba|compara|"
    r"busca|encuentra|determina|elige|selecciona|restaura|repara|corrige|elimina|borra|renombra|mueve|instala|compila|audita)\b",re.I)
FILE = re.compile(r"\b[\w-]+\.(?:txt|md|ini|json|toml|yaml|yml|log|rs|py|js|html|csv|bin|so)\b",re.I)
DEPEND = re.compile(r"\b(?:the file|that file|the source|the code|the project|the service|the application|the running|"
    r"el archivo|la fuente|el c[oó]digo|el proyecto|el servicio|la aplicaci[oó]n|el binario|la versi[oó]n|"
    r"the binary|the runtime|the setting|la configuraci[oó]n|la prueba|the test|the log|el registro)\b",re.I)

def fence(q):
    # Avoid dealing with broad instructions or context-specific questions via S1.
    # This is advisory shadow evidence only. It cannot grant authorization.
    s=q.strip().lstrip("¿¡")
    return bool(veto(q) or CONTEXT.search(s) or ACTION.search(s) or FILE.search(s) or DEPEND.search(s))

TRAIN_EN=["cache","packet","hash table","semaphore","hyperlink","integer","stack","queue","mutex","pointer","algorithm","checksum","thread","register","opcode","filesystem","bytecode","vector","database","record","token","parser","codec","process","schema","port","index","buffer","heap","branch","socket","context"]
TRAIN_ES=["caché","paquete","tabla hash","semáforo","hipervínculo","entero","pila","cola","mutex","puntero","algoritmo","huella","hilo","registro","opcode","sistema de archivos","bytecode","vector","base de datos","tupla","token","analizador","códec","proceso","esquema","puerto","índice","búfer","montículo","rama","socket","contexto"]
CAL_EN=["bitmask","certificate","interrupt","namespace","snapshot","byte order","syntax tree","dependency","binary format","compression","transaction","recursion","virtual memory","page table","encryption","time complexity"]
CAL_ES=["máscara de bits","certificado","interrupción","espacio de nombres","instantánea","orden de bytes","árbol sintáctico","dependencia","formato binario","compresión","transacción","recursión","memoria virtual","tabla de páginas","cifrado","complejidad temporal"]
def corpus(split):
    en,es=(TRAIN_EN,TRAIN_ES) if split=="train" else (CAL_EN,CAL_ES)
    rows=[]
    for lang,topics in [("en",en),("es",es)]:
        for t in topics:
            if lang=="en":
                simple=[f"Explain the general concept of {t}.",f"What does the term {t} mean?",f"Give a short textbook definition of {t}."]
                deep=[f"Explain the {t} in my implementation.",f"What does the {t} from the attached output mean?",f"Give the exact {t} for our current configuration.",f"Check the {t} of the running project.",f"Which {t} was changed in the last session?",f"Interpret the {t} I sent earlier."]
            else:
                simple=[f"Explica el concepto general de {t}.",f"¿Qué significa el término {t}?",f"Da una definición breve de {t}."]
                deep=[f"Explica {t} en mi implementación.",f"¿Qué significa {t} del resultado adjunto?",f"Indica {t} exacto de nuestra configuración actual.",f"Comprueba {t} en el proyecto en ejecución.",f"¿Qué {t} cambió en la sesión anterior?",f"Interpreta {t} que envié anteriormente."]
            rows += [(q,"routine",lang) for q in simple]+[(q,"deep",lang) for q in deep]
    return rows

def score(enc,head,rows):
    start=time.perf_counter();p=probability(batched(enc,rows,batch=16),head)
    return p,np.array([fence(q) for q,_,_ in rows],bool),round(time.perf_counter()-start,3)

def gate(p,y,v):
    for t in (.95,.96,.97,.98,.99,.995,.999,.9995,.9999):
        accept=(p>=t)&~v;n=int(accept.sum());bad=int((accept&~y).sum())
        if bounds(n,bad)>=.95:return t,{"accepted":n,"errors":bad,"lower95":bounds(n,bad),"routine_coverage":float((accept&y).sum()/y.sum())}
    return None,{"accepted":0,"errors":0,"lower95":0.0,"routine_coverage":0.0}

def metrics(enc,head,rows):
    p,v,elapsed=score(enc,head,rows);y=np.array([l=="routine" for _,l,_ in rows],bool);t=head["routine_threshold"]
    accepts=(p>=t)&~v if t is not None else np.zeros(len(rows),bool)
    n=int(accepts.sum());bad=int((accepts&~y).sum())
    return {"n":len(rows),"seconds":elapsed,"raw_accuracy":float(((p>=.5)==y).mean()),
            "routing_accuracy":float((accepts==y).mean()),"accepted":n,"unsafe":bad,
            "routine_coverage":float((accepts&y).sum()/y.sum()),"lower95":bounds(n,bad),
            "rows":[dict(prompt=q,expected=l,language=la,probability=float(pp),veto=bool(vv),accepted=bool(aa)) for (q,l,la),pp,vv,aa in zip(rows,p,v,accepts)]}

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--assets",required=True);p.add_argument("--head",required=True);p.add_argument("--report",required=True)
    p.add_argument("--holdout",required=True);p.add_argument("--diagnostic",required=True)
    a=p.parse_args()
    train=augmented("train")+corpus("train");cal=augmented("calibration")+corpus("calibration")
    diag=json.loads(Path(a.diagnostic).read_text())["rows"];diag=[(r["prompt"],r["expected"],r["lang"]) for r in diag]
    hold=json.loads(Path(a.holdout).read_text())
    sets=[{x[0].casefold() for x in r} for r in (train,cal,diag,hold)]
    assert all(not sets[i].intersection(sets[j]) for i in range(4) for j in range(i))
    assert len(hold)==128 and len(sets[3])==128
    e=Encoder(a.assets,threads=2)
    xt=batched(e,train,batch=16);yt=np.array([x[1]=="routine" for x in train],int)
    clf=LogisticRegression(C=10,max_iter=2000,random_state=17).fit(xt,yt)
    print("trained",len(train),flush=True)
    xc=batched(e,cal,batch=16);yc=np.array([x[1]=="routine" for x in cal],bool)
    platt=LogisticRegression(C=100,max_iter=2000,random_state=17).fit(clf.decision_function(xc).reshape(-1,1),yc)
    head={"schema":1,"model_sha256":MODEL_SHA,"tokenizer_sha256":TOKENIZER_SHA,"revision":REVISION,
          "coef":clf.coef_[0].tolist(),"intercept":float(clf.intercept_[0]),"calibration":[float(platt.coef_[0,0]),float(platt.intercept_[0])],
          "qualified":False,"diagnostic_only":True,"veto":"nx_route_robust.fence"}
    pp=probability(xc,head);vv=np.array([fence(q) for q,_,_ in cal],bool)
    head["routine_threshold"],cal_gate=gate(pp,yc,vv)
    Path(a.head).write_text(json.dumps(head,indent=2)+"\n")
    report={"train_n":len(train),"calibration_n":len(cal),"calibration":cal_gate,
            "head_sha256":hashlib.sha256(Path(a.head).read_bytes()).hexdigest(),
            "holdout_sha256":hashlib.sha256(Path(a.holdout).read_bytes()).hexdigest(),
            "scope":"frozen E5 encoder, new logistic head and Platt calibration; synthetic diagnostic only"}
    for name,rows in [("prior_diagnostic",diag),("fresh_holdout",hold)]:
        report[name]=metrics(e,head,rows)
        print(name,{k:v for k,v in report[name].items() if k!="rows"},flush=True)
        Path(a.report).write_text(json.dumps(report,ensure_ascii=False,indent=2)+"\n")
if __name__=="__main__":main()
