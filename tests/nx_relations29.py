"""Authored adversarial contrasts. Both orders. Never included in external accuracy."""
import json, sys, tempfile
from pathlib import Path
from nx_bench29 import Client
from nx_studio21 import sha, start, stop

CASES=[
 ("agent","Inés Molina entregó la carta a Jorge Ruiz.","Jorge Ruiz entregó la carta a Inés Molina.",0),
 ("patient","La médica llamó al profesor.","El profesor llamó a la médica.",0),
 ("passive","La directora fue sustituida por la jueza.","La jueza fue sustituida por la directora.",0),
 ("object","Carmen ofreció sus apuntes a Manuel.","Manuel ofreció sus apuntes a Carmen.",0),
 ("location","El tren viaja de Madrid a Bilbao.","El tren viaja de Bilbao a Madrid.",0),
 ("direction","El puerto queda al norte de la capital.","El puerto queda al sur de la capital.",0),
 ("binding","El sector Ámbar está al este y el sector Coral al oeste.","El sector Ámbar está al oeste y el sector Coral al este.",0),
 ("limit","Se permite un máximo de 8 personas.","Se permite un mínimo de 8 personas.",0),
 ("state","El permiso sigue vigente.","El permiso sigue vencido.",0),
 ("time","El expediente todavía está pendiente.","El expediente ya está cerrado.",0),
 ("units","La oficina recibió 17 paquetes ayer.","Ayer la oficina recibió 71 paquetes.",0),
 ("matched_counts","El taller usa 3 tornillos y 5 tuercas.","El taller usa 5 tornillos y 3 tuercas.",0),
 ("volume","El depósito contiene 4 litros.","El depósito contiene 4 mililitros.",0),
 ("frequency","Haz una copia diaria del proyecto.","Haz una copia semanal del proyecto.",0),
 ("scope","Comparte únicamente las notas del equipo.","Comparte todas las notas del equipo.",0),
 ("inverse","La asamblea fue presidida por Marta.","Marta presidió la asamblea.",1),
 ("reciprocal","Mara se reunió con Lucas.","Lucas se reunió con Mara.",1),
 ("passive_same","Clara contrató a Julia.","Julia fue contratada por Clara.",1),
 ("symmetry","La distancia entre París y Roma es de 20 km.","La distancia entre Roma y París es de 20 km.",1),
 ("position","El mercado está al oeste de la plaza.","La plaza está al este del mercado.",1),
 ("order","Tres piezas y dos cajas.","Dos cajas y tres piezas.",1),
 ("sameness","El pedido incluye 3 vasos y 2 platos.","El pedido incluye 2 platos y 3 vasos.",1),
 ("convert","La pista mide 2 kilómetros.","La pista mide 2000 metros.",1),
 ("spelling","La reunión de Eva fue a las 08:20.","La reunión de Eva fue a las 8:20.",1),
 ("imperative","Crea el archivo informe.txt con texto luz.","Crea el archivo informe.txt con texto luz.",1),
]
def run(exe,assets):
    print(json.dumps(dict(exe=sha(exe),protocol=sha(__file__),n=len(CASES)*2)),flush=True)
    with tempfile.TemporaryDirectory() as tmp:
        p,base,key=start(exe,assets,tmp)
        try:
            c=Client(base,key)
            before=c.api("projects/principal/files")["files"]
            for name,a,b,target in CASES:
                for flipped,x,y in [(False,a,b),(True,b,a)]:
                    v=c.answer(x,y)
                    print(json.dumps(dict(case=name,flipped=flipped,gold=target,ok=v["verdict"]==target,**v),ensure_ascii=False),flush=True)
            assert c.api("projects/principal/files")["files"]==before
        finally:stop(p)
if __name__=="__main__":
    if not __debug__:raise RuntimeError("Assertions required")
    run(*[Path(x).resolve() for x in sys.argv[1:3]])
