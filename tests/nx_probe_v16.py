"""Prospective internal ES/EN routing probe. Tests decisions only."""
import sys,json,pathlib
root=pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0,str(root/'scripts'))
from nx_route_v16 import route
from nx_e5 import Encoder,batched,probability
from nx_corpus import augmented
from nx_route_robust import corpus
groups=[
"""What is a tidal bore?
How many seconds make up a quarter hour?
What is the capital of Iceland?
Define an adverb.
In SQL what does MAX do?
What does RAM stand for?
Which planet is the largest in the solar system?
Convert seven kilometers to meters.
Give the plural of goose.
What is a stable sort?
How many faces does a tetrahedron have?
Translate raincoat into Italian.
How much is 56 divided by 8?
What does a barometer measure?
What color is chlorophyll?
Name the first month of the year.
What is the SI unit of frequency?
Define a hash map.
What is 111 in base two expressed in decimal?
How many meters are in a mile?""",
"""¿Qué es una brújula?
¿Cuántos segundos tiene media hora?
¿Cuál es la capital de Paraguay?
Define un diptongo creciente.
¿Cuál es el símbolo químico del estaño?
¿Qué significa HTML?
¿Cuál es el océano más pequeño?
Convierte dos litros a mililitros.
Dime el plural de lápiz.
¿Qué es una cola circular?
¿Cuántos lados tiene un eneágono?
Traduce nube al italiano.
¿Cuánto es 83 menos 29?
¿Qué mide un altímetro?
¿De qué color es la esmeralda?
Nombra el segundo mes del año.
¿Cuál es la unidad de longitud del SI?
Define una función pura.
¿Cuánto es once al cuadrado?
¿Cuántas horas hay en cinco días?""",
"""What was the last color we selected?
Rebuild the release using the saved profile.
Why did that operation fail?
Which directory contains my notes?
What is the total in the uploaded sheet?
Can you resume where we left off?
Which branch is currently checked out?
What does the alert on screen mean?
Fix the conflicting preferences.
Where is our most recent export?
How many scripts failed overnight?
What is a stable sort in this code?
Read the third line of memo.md.
Compare both backups and restore the newest.
Is the device throttling?
What is the capital in the image?
Update the menu and run the tests.
What does the graph above show?
Which port did I choose?
Check whether the service started.""",
"""¿Qué contraseña aparece en la captura?
Recupera el último borrador guardado.
¿Cuál fue la decisión que tomamos?
¿Qué versión usa mi instalación?
¿Cuánto suma la columna del documento adjunto?
Retoma los pasos pendientes.
¿Qué proceso está activo?
¿Qué significa la alerta de la consola?
Corrige el diseño y verifica la vista móvil.
¿Dónde está nuestra exportación?
¿Cuántas tareas fallaron ayer?
¿Qué es una cola circular en este proyecto?
Lee las primeras líneas de lista.csv.
Compara los dos perfiles instalados.
¿Se calentó el teléfono después de la prueba?
¿Qué capital aparece en la imagen?
Actualiza el texto del menú.
¿Qué implica el resultado anterior?
¿Qué opción elegí antes?
Comprueba si funciona la copia de seguridad."""]
rows=[(q,i<2,('en','es')[i%2]) for i,g in enumerate(groups) for q in g.splitlines()]
seen={r[0].casefold() for split in ('train','calibration') for r in augmented(split)+corpus(split)}
rows=[r for r in rows if r[0].casefold() not in seen]
head=json.loads((root/'models/nx-e5-robust-head.json').read_text())
probs=probability(batched(Encoder(sys.argv[1],threads=2),rows,16),head)
results=[dict(q=q,routine=y,language=l,probability=float(p),accepted=route(q,p),correct=y==route(q,p)) for (q,y,l),p in zip(rows,probs)]
print(len(results),sum(r['correct'] for r in results))
pathlib.Path(sys.argv[2]).write_text(json.dumps(results,ensure_ascii=False))
