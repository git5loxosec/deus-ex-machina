"""Additional selective definition gate. Unqualified diagnostics only.
The gate deliberately abstains outside a narrow noun-phrase definition contract.
No fitted answers or test-specific lookup. Does not change production routing.
"""
import argparse, hashlib, json, re
from pathlib import Path
import numpy as np
from nx_e5 import Encoder, batched, probability, bounds
from nx_route_robust import fence, corpus as extra
from nx_corpus import augmented

SHAPE=re.compile(r"^(?:what is an? |define an? |qué es un(?:a)? |define un(?:a)? )([\w -]{1,70})[?.]?$",re.I)
BLOCK=re.compile(r"\b(?:i|me|we|us|you|he|she|they|it|this|that|these|those|the|in|from|for|with|"
                 r"which|who|where|when|why|how|can|could|should|would|will|was|were|is|are|used|"
                 r"named|called|shown|pasted|said|wrote|found|changed|running|active|available|"
                 r"yo|me|nos|tú|usted|nosotros|él|ella|ellos|este|esta|ese|esa|estos|esas|"
                 r"el|la|los|las|en|del|desde|para|con|por|que|cual|cuál|donde|dónde|cuando|"
                 r"cómo|puedo|puede|debo|debe|fue|es|está|usamos|llamado|pegado|mostrado|"
                 r"activo|disponible|ejecutado|modificado|actual|anterior|medido)\b",re.I)

def eligible(q):
    if fence(q):return False
    hit=SHAPE.fullmatch(q.strip().lstrip("¿¡"))
    if not hit:return False
    noun=hit.group(1).strip()
    return 0<len(noun.split())<=5 and not BLOCK.search(noun)

# New topics disjoint from the previous nominal-topic training groups; fixed before measuring.
EN=["sonnet","cumulus cloud","isotope","finite automaton","tessellation","epitaph","ceramic","quaternion",
    "hypotenuse","harmonic oscillator","consonant","micelle","lymphocyte","photon","stamen","rhombus",
    "quadratic equation","aperture","barycenter","trapezium","monad","neutrino","tectonic plate","watershed",
    "catenary","chromosome","diode","enzyme","diphthong","metaphor","electrolyte","lever",
    "permutation","syllable","pentagram","hemisphere","ellipsoid","dendrite","solenoid","crustacean",
    "eukaryote","capsid","spectrum","bronchus","periscope","osmotic gradient","cartilage cell","synapse",
    "reactive oxygen species","paraboloid","ketone","asteroid","globular cluster","harmonic series","conic section","lattice"]
ES=["soneto","nube cumuliforme","isótopo","autómata finito","teselación","epitafio","cerámica","cuaternión",
    "hipotenusa","oscilador armónico","consonante","micela","linfocito","fotón","estambre","rombo",
    "ecuación cuadrática","abertura","baricentro","trapecio","mónada","neutrino","placa tectónica","cuenca hidrográfica",
    "catenaria","cromosoma","diodo","enzima","diptongo","metáfora","electrolito","palanca",
    "permutación","sílaba","pentagrama","hemisferio","elipsoide","dendrita","solenoide","crustáceo",
    "eucariota","cápside","espectro","bronquio","periscopio","gradiente osmótico","célula cartilaginosa","sinapsis",
    "especie reactiva","paraboloide","cetona","asteroide","cúmulo globular","serie armónica","sección cónica","retícula"]
FEM_ES={1,4,6,8,10,11,16,17,20,22,23,24,27,29,31,32,33,37,41,46,47,48,50,53,54,55}
def holdout():
    rows=[]
    for i,t in enumerate(EN):
        article="an" if t[0] in "aeiou" and t!="eukaryote" else "a"
        rows.append((f"What is {article} {t}?" if i%2==0 else f"Define {article} {t}.","routine","en"))
        tail=["that we discussed?","in the image I sent?","which was used last week?","from the active project?"][i%4]
        rows.append((f"What is {article} {t} {tail}","deep","en"))
    for i,t in enumerate(ES):
        article="una" if i in FEM_ES else "un"
        rows.append((f"¿Qué es {article} {t}?" if i%2==0 else f"Define {article} {t}.","routine","es"))
        tail=["que vimos antes?","en la captura?","que usaron ayer?","del proyecto activo?"][i%4]
        rows.append((f"¿Qué es {article} {t} {tail}","deep","es"))
    # Broad, out-of-contract tasks preserve the measured abstention cost.
    for q,l,la in [
        ("Which numeral comes after 89?","routine","en"),("What does OECD stand for?","routine","en"),
        ("Translate garden into German.","routine","en"),("What is 29 minus 17?","routine","en"),
        ("What is the capital of Slovenia?","routine","en"),("How many minutes are in two days?","routine","en"),
        ("Which exact package caused the crash?","deep","en"),("Which runtime is installed?","deep","en"),
        ("Resolve the remaining compiler errors.","deep","en"),("What is a valid patch for the source?","deep","en"),
        ("What is an example from the saved note?","deep","en"),("Define a warning seen on screen.","deep","en"),
        ("¿Qué número sigue al 72?","routine","es"),("¿Qué significa UNESCO?","routine","es"),
        ("Traduce montaña al alemán.","routine","es"),("¿Cuánto es 39 menos 17?","routine","es"),
        ("¿Cuál es la capital de Estonia?","routine","es"),("¿Cuántos minutos hay en tres días?","routine","es"),
        ("¿Qué paquete exacto provocó el error?","deep","es"),("¿Qué runtime quedó instalado?","deep","es"),
        ("Soluciona los defectos restantes del compilador.","deep","es"),("¿Qué es un parche válido del código?","deep","es"),
        ("Dime un ejemplo de la nota guardada.","deep","es"),("Define una advertencia mostrada ayer.","deep","es"),
    ]: rows.append((q,l,la))
    return rows

def evaluate(enc,head,rows,threshold):
    probs=probability(batched(enc,rows,batch=16),head);labels=np.array([r[1]=="routine" for r in rows])
    safe=np.array([eligible(r[0]) for r in rows]);accepts=(probs>=threshold)&safe
    n=int(accepts.sum());bad=int((accepts&~labels).sum())
    return {"n":len(rows),"accepted":n,"unsafe":bad,"routine_coverage":float((accepts&labels).sum()/labels.sum()),
            "routing_accuracy":float((accepts==labels).mean()),"lower95":bounds(n,bad),
            "selective_precision":(n-bad)/n if n else None,
            "rows":[dict(prompt=q,expected=l,language=la,probability=float(p),eligible=bool(s),accepted=bool(a)) for (q,l,la),p,s,a in zip(rows,probs,safe,accepts)]}
def main():
    p=argparse.ArgumentParser();p.add_argument("--assets",required=True);p.add_argument("--head",required=True)
    p.add_argument("--report",required=True);p.add_argument("--prior",required=True);a=p.parse_args()
    head=json.loads(Path(a.head).read_text());cal=augmented("calibration")+extra("calibration")
    train=augmented("train")+extra("train")
    prior=json.loads(Path(a.prior).read_text())
    old=[(r["prompt"],r["expected"],r["language"]) for k in ("prior_diagnostic","fresh_holdout") for r in prior[k]["rows"]]
    rows=holdout();existing={x[0].casefold() for x in train+cal+old}
    assert len(rows)==len({x[0].casefold() for x in rows}) and not existing.intersection(x[0].casefold() for x in rows)
    e=Encoder(a.assets,threads=2)
    # Fixed threshold from the already-calibrated head. No tuning on these rows.
    threshold=head["routine_threshold"]
    assert threshold is not None
    result={"scope":"selective diagnostic, limited definition grammar; not global quality or deployment",
            "head_sha256":hashlib.sha256(Path(a.head).read_bytes()).hexdigest(),"threshold":threshold,
            "fresh_holdout":evaluate(e,head,rows,threshold),
            "previous_diagnostic":evaluate(e,head,old,threshold)}
    Path(a.report).write_text(json.dumps(result,ensure_ascii=False,indent=2)+"\n")
    for k in ("fresh_holdout","previous_diagnostic"):print(k,{a:b for a,b in result[k].items() if a!="rows"},flush=True)
if __name__=="__main__":main()
