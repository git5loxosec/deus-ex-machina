"""Held back until after the candidates were frozen. Same CLI and project-file checks as nx_missions29."""
from nx_missions29 import mission, sha, json, Path, sys
from itertools import product

def variants():
    intros=["Planifica crear el archivo", "Divide en pasos crear un archivo llamado",
            "Haz un plan para crear un archivo con el nombre de"]
    quotes=[("«","»"),("“","”"),('"','"')]
    literals=["Ítem | Piña | 72", "lluvia => río :: mar", "Leí una vez 🪐", "aprobado | etapa => final"]
    modes=["finish","reject","tamper","conflict"]
    for i,(q,(a,b),value) in enumerate(product(intros,quotes,literals)):
        name=f"prueba{i+1:02}"
        file=f"Guía {i+1:02} del día.md"
        c,d=quotes[(i//4+i+1)%3]
        mode=modes[(i+i//4)%4]
        yield (name,f"{q} {a}{file}{b} con el contenido exacto {c}{value}{d}.",file,value,mode)

if __name__=="__main__":
    if not __debug__:raise RuntimeError("Assertions required")
    exe,models=[Path(x).resolve() for x in sys.argv[1:3]]
    plans=list(variants())
    print(json.dumps(dict(exe=sha(exe),protocol=sha(__file__),checks=sha(Path(__file__).with_name("nx_missions29.py")),
                          count=len(plans))),flush=True)
    ok=True
    for plan in plans:
        row=mission(exe,models,plan)
        print(json.dumps(dict(mode=plan[-1],**row),ensure_ascii=False),flush=True)
        ok=ok and row["ok"]
    sys.exit(0 if ok else 1)
