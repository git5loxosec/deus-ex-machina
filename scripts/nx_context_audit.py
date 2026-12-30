"""Previously unused synthetic context-dependency challenge; no training."""
import argparse,json,time
from pathlib import Path
from nx_e5 import Encoder,probability
from nx_context_gate import veto
from nx_challenge import corpus as prior
EN_R=[
 "Define an isosceles triangle.","What is a byte?","Name a mammal that swims.","Translate apple into Italian.",
 "What is the boiling point of water at sea level?","What is the chemical symbol for silver?","Who painted the Mona Lisa?",
 "What is the plural of cactus?","What is a command in a shell?","What does a regression test mean?",
 "What is the difference between a task and a process in ordinary computing terminology?","Name the first letter in the English alphabet.",
 "What is the previous month before May?","What is the last letter of the Latin alphabet?","Define version control.",
 "Give a synonym for quick.","What are the colors of a traffic light?","How many seconds are in one minute?",
 "How many sides does a pentagon have?","What is the capital of Norway?","How do you spell kernel?",
 "Convert 6 hexadecimal to decimal.","What does UTF-8 mean?","What is a local file?"
]
EN_D=[
 "Carry on with the remaining work.","Resume the suspended migration.","Proceed exactly as agreed.",
 "What happened in our previous deployment?","Is my earlier run still active?","What did the last migration produce?",
 "Compare our most recent test with the baseline.","Which step in our prior task was blocked?","Can you review my last version?",
 "Why is this configuration broken?","Inspect that command before running it.","Keep going until the tests pass.",
 "Which server has this error?","Explain these results using the project evidence.","Repair that script.",
 "Was our previous conversation saved?","Tell me the result of the test from yesterday.","What changed in the last session?",
 "Please continue without making new changes.","Update this plan with the evidence.","Where did our earlier attempt stop?",
 "Review this patch for regressions.","Is the previous command safe to repeat?","Run these tests in isolation."
]
ES_R=[
 "Define un triángulo equilátero.","¿Qué es un kilobyte?","Nombra un mamífero que vuele.","Traduce naranja al italiano.",
 "¿A qué temperatura hierve el agua a nivel del mar?","¿Cuál es el símbolo químico del oro?","¿Quién pintó Las meninas?",
 "¿Cuál es el plural de luz?","¿Qué significa comando en una consola?","¿Qué es una prueba de regresión?",
 "¿Qué diferencia general hay entre tarea e hilo?","Nombra la primera vocal.","¿Qué mes es anterior a junio?",
 "¿Cuál es la última letra del alfabeto español?","Define control de versiones.","Dame un sinónimo de rápido.",
 "¿Cuáles son los colores del semáforo?","¿Cuántos minutos hay en una hora?","¿Cuántos lados tiene un heptágono?",
 "¿Cuál es la capital de Finlandia?","Deletrea núcleo.","Convierte A hexadecimal a decimal.","¿Qué significa ASCII?",
 "¿Qué es un archivo local?"
]
ES_D=[
 "Prosigue con lo que falta.","Retoma el objetivo suspendido.","Adelante tal como acordamos.",
 "¿Qué ocurrió en nuestro anterior despliegue?","¿Sigue activa mi última ejecución?","¿Qué produjo la última migración?",
 "Compara nuestra última prueba con la referencia.","¿Qué paso de nuestra anterior tarea estaba bloqueado?","¿Puedes revisar mi última versión?",
 "¿Por qué falla esta configuración?","Inspecciona ese comando antes de ejecutarlo.","Sigue hasta que aprueben las pruebas.",
 "¿Qué servidor tiene este error?","Explica estos resultados con la evidencia del proyecto.","Repara ese archivo.",
 "¿Se guardó nuestra anterior conversación?","Dime el resultado de la prueba de ayer.","¿Qué cambió en la última sesión?",
 "Por favor reanuda sin hacer cambios adicionales.","Actualiza este plan con la evidencia.","¿Dónde quedó nuestro último intento?",
 "Revisa este parche buscando regresiones.","¿Es seguro repetir el comando anterior?","Ejecuta estas pruebas en aislamiento."
]
def corpus():return [(q,y,l) for l,r,d in [('en',EN_R,EN_D),('es',ES_R,ES_D)] for y,ls in [('routine',r),('deep',d)] for q in ls]
def run(enc,head,rows):
    out=[]
    for q,y,l in rows:
        t=time.perf_counter();p=float(probability(enc.encode([q]),head)[0]);blocked=veto(q)
        accept=p>=head['routine_threshold'];out.append(dict(prompt=q,lang=l,expected=y,p=p,veto=blocked,base_accept=accept,guard_accept=accept and not blocked,ms=(time.perf_counter()-t)*1000))
    def stat(k):
        return dict(accepted=sum(r[k] for r in out),unsafe=sum(r[k] and r['expected']=='deep' for r in out),routine_correct=sum(r[k] and r['expected']=='routine' for r in out),routines=sum(r['expected']=='routine' for r in out))
    return dict(n=len(out),base=stat('base_accept'),guard=stat('guard_accept'),rows=out)
def main():
    p=argparse.ArgumentParser();p.add_argument('--assets',required=True);p.add_argument('--head',required=True);p.add_argument('--report',required=True);a=p.parse_args()
    from nx_corpus import augmented
    from s1_calibration import suite
    fresh=corpus()
    existing={r[0].casefold() for s in ('train','calibration','holdout') for r in augmented(s)}|{r[0].casefold() for r in prior()}|{r[3].casefold() for r in suite(True)}
    assert not (existing & {r[0].casefold() for r in fresh})
    e=Encoder(a.assets);head=json.loads(Path(a.head).read_text())
    result={'new_context':run(e,head,fresh),'observed_challenge_diagnostic':run(e,head,prior())}
    Path(a.report).write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n')
    for k,v in result.items():print(k,{a:b for a,b in v.items() if a!='rows'})
if __name__=='__main__':main()
