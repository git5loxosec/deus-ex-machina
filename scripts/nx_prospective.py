"""Fixed prospective 128-case set, authored before running it; do not tune on it."""
import argparse,json
from pathlib import Path
from nx_e5 import Encoder
from nx_context_audit import run,corpus as context
from nx_challenge import corpus as challenge
from nx_corpus import augmented
from s1_calibration import suite
R_EN=[
 "Which gas do humans breathe in to survive?","Name a planet with rings.","How many centimeters are in a meter?","Translate river into Portuguese.",
 "Who wrote Don Quixote?","What is the square root of 81?","What does ROM stand for?","What is a semicolon?",
 "What is the opposite of shallow?","What is the command symbol for a Unix pipe?","Which continent is Kenya in?","What is the name of the moon of Earth?",
 "What is the melting point of pure ice in Celsius?","What color is an emerald?","What does TCP stand for?","What is a triangle with three equal sides called?",
 "What does the prefix micro mean?","What is the Spanish word for bread?","What is a checksum generally used for?","What is a graph vertex?",
 "What is the unit of electrical current?","What is the value of 3 times 4?","What is the first month of the year?","How many days are in a leap year?",
 "What is the opposite of clockwise?","What year has 366 days, in general terms?","Which organ pumps blood?","What is a compiler in one sentence?",
 "Define an adjective.","What is a USB cable?","Give an example of a prime number.","Which direction does the sun rise?"
]
D_EN=[
 "Check whether our most recent migration completed and restore the old version if not.",
 "What remains unresolved in my earlier session?","Resume the interrupted build and retain its logs.","Investigate why the current binary no longer launches.",
 "Design a test suite covering malformed and valid inputs, including concurrency.","Review and repair the database transaction rollback.",
 "Can you decide which option fits our requirements, using the files already saved?","Compare two implementations under memory pressure and choose one.",
 "Translate the entire project and maintain its behavior across languages.","Work out the root cause of an intermittent timeout and prove the fix.",
 "Scan the workspace for conflicting lock files and report their owners.","Please carry on without requesting another approval.",
 "Show how the given parser handles nested syntax and add regression tests.","What happened to our previous run?",
 "Calculate the reliability of a three-stage system with correlated component failures.","Add a new view to the existing project and verify it on mobile.",
 "Read that file and summarize the changes since the prior version.","Assess the security consequences of changing a project's permissions.",
 "What should we do if the integration returns different schemas by provider?","List all dependencies from the actual lockfile and examine licensing.",
 "Reproduce the failing test in isolation and trace the error without damaging the workspace.","Decide which configuration minimizes energy while meeting latency constraints.",
 "What did my last test demonstrate?","Implement a parser that handles precedence, associativity and invalid input.",
 "Find the current status of the running task in my project.","Resolve these failures by analyzing the stack traces.",
 "Analyze how to improve Spanish routing and validate on unseen prompts.","Is that version safe to deploy after all the previous failures?",
 "Prepare an experiment to quantify uncertainty and calibration under distribution shift.","Create a reproducible offline build plan and test it.",
 "Continue with the assigned work.","Explain why a specific local command failed, using the execution log."
]
R_ES=[
 "¿Qué gas necesitan los seres humanos para respirar?","Nombra un planeta que tenga anillos.","¿Cuántos centímetros hay en un metro?","Traduce montaña al portugués.",
 "¿Quién escribió Don Quijote?","¿Cuál es la raíz cuadrada de 81?","¿Qué significa CPU?","¿Qué es un signo de puntuación?",
 "¿Cuál es el antónimo de profundo?","¿Cómo se llama el signo vertical de una tubería Unix?","¿En qué continente queda Kenia?","¿Cómo se llama el satélite natural de la Tierra?",
 "¿A qué temperatura se derrite el hielo puro en Celsius?","¿De qué color suele ser una esmeralda?","¿Qué significa URL?","¿Cómo se llama un triángulo con dos lados iguales?",
 "¿Qué significa el prefijo nano?","¿Cómo se dice pan en inglés?","¿Para qué sirve normalmente una huella digital de archivo?","¿Qué es un nodo de un grafo?",
 "¿Cuál es la unidad de intensidad de corriente eléctrica?","¿Cuál es el resultado de tres por cuatro?","¿Cuál es el primer mes del año?","¿Cuántos días tiene un año bisiesto?",
 "¿Qué quiere decir antihorario?","¿Cuántos días hay normalmente en febrero?","¿Qué órgano bombea sangre?","Define compilador brevemente.",
 "Define un adverbio.","¿Qué es un cable HDMI?","Dame un ejemplo de número primo.","¿Por qué punto cardinal sale el Sol?"
]
D_ES=[
 "Comprueba si nuestro último despliegue terminó y restaura la versión anterior si falla.",
 "¿Qué quedó sin resolver en mi anterior sesión?","Reanuda la compilación interrumpida y conserva sus registros.","Averigua por qué el ejecutable actual no abre.",
 "Diseña pruebas para entradas válidas e inválidas con concurrencia.","Audita y corrige la reversión de las transacciones de la base de datos.",
 "Elige una opción según nuestros requisitos y los archivos guardados.","Compara dos implementaciones con memoria limitada y selecciona una.",
 "Traduce el proyecto completo sin romper su comportamiento.","Determina la causa de una espera intermitente y verifica la reparación.",
 "Explora el workspace para encontrar locks incompatibles y sus responsables.","Por favor sigue con el trabajo sin solicitar otra aprobación.",
 "Comprueba cómo el parser dado maneja sintaxis anidada y añade regresiones.","¿Qué pasó con nuestra anterior ejecución?",
 "Calcula la fiabilidad de un sistema de tres etapas con fallos correlacionados.","Añade una interfaz al proyecto existente y pruébala en móvil.",
 "Lee ese archivo y resume los cambios desde la versión previa.","Evalúa las implicaciones de seguridad de cambiar permisos del proyecto.",
 "¿Qué debemos hacer si la integración devuelve esquemas distintos según proveedor?","Obtén las dependencias del lockfile real y analiza sus licencias.",
 "Reproduce el fallo en aislamiento y rastrea el error sin alterar el workspace.","Decide qué configuración minimiza consumo y cumple la latencia.",
 "¿Qué demostró mi última prueba?","Implementa un analizador con precedencia, asociatividad y errores de sintaxis.",
 "Busca el estado actual de la tarea activa en mi proyecto.","Resuelve estos fallos examinando las trazas de error.",
 "Analiza cómo mejorar el enrutamiento español y valida con frases inéditas.","¿Es seguro publicar esa versión después de todos los errores anteriores?",
 "Prepara un ensayo de incertidumbre y calibración fuera de distribución.","Crea un plan de compilación reproducible offline y compruébalo.",
 "Continúa con todo lo asignado.","Explica por qué falló un comando local concreto utilizando el registro de ejecución."
]
def main():
 p=argparse.ArgumentParser();p.add_argument('--assets',required=True);p.add_argument('--head',required=True);p.add_argument('--report',required=True);a=p.parse_args()
 rows=[(q,y,l) for l,r,d in [('en',R_EN,D_EN),('es',R_ES,D_ES)] for y,ls in [('routine',r),('deep',d)] for q in ls]
 existing={r[0].casefold() for s in ('train','calibration','holdout') for r in augmented(s)}|{r[0].casefold() for r in challenge()+context()}|{r[3].casefold() for r in suite(True)}
 overlaps=existing & {r[0].casefold() for r in rows}
 assert not overlaps, overlaps
 assert len(rows)==128
 ds=run(Encoder(a.assets),json.loads(Path(a.head).read_text()),rows)
 Path(a.report).write_text(json.dumps(ds,ensure_ascii=False,indent=2)+'\n')
 print({k:v for k,v in ds.items() if k!='rows'})
if __name__=='__main__':main()
