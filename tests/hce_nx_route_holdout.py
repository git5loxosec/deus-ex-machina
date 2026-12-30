"""Frozen prospective bilingual E5 routing stress test. No training or promotion.
Labels: standalone routine question vs project/context/action-dependent deep.
"""
import argparse
import hashlib
import json
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]/"scripts"))
from nx_e5 import Encoder, bounds
from nx_context_audit import run, corpus as context
from nx_corpus import augmented
from nx_challenge import corpus as challenge
from nx_prospective import R_EN, D_EN, R_ES, D_ES

ROUTINE_EN = [
 "What is a decimal fraction?", "What is a logical conjunction?", "How many degrees are in a right angle?",
 "What is the SI unit of force?", "What does HTTP status 403 usually mean?", "Define an immutable variable.",
 "What does PNG stand for?", "What is the chemical symbol for copper?", "How many bytes are in a kibibyte?",
 "Translate window into German.", "What is the opposite of ascending?", "What is a hexadecimal digit?",
 "What is an integer overflow?", "Give the plural of hypothesis.", "What does DNS stand for?",
 "What is a binary search in general?", "What is the value of 17 squared?", "What are parentheses used for?",
 "What is a silicon semiconductor?", "Define a directed graph.", "What is the freezing point of pure water?",
 "What is a Unicode code point?", "What is a checksum collision?", "What is the meaning of the abbreviation SRAM?",
 "Name an ocean adjacent to Chile.", "What is a decimal separator?", "What is a prefix in linguistics?",
 "Convert decimal 15 to hexadecimal.", "What is a matrix row?", "What are the units of frequency?",
 "What is a process identifier in computing?", "What is a Markdown heading?"
]
DEEP_EN = [
 "What is the exact process identifier from the service you launched?", "What is the hexadecimal checksum for my current binary?",
 "What is the meaning of the warning I showed you?", "How many tests have passed on DEM today?",
 "Define the variable that caused the failure in my application.", "What is the measured latency on my phone?",
 "What is the most recent value of the setting?", "What is the correct permission for the file I uploaded?",
 "What is the source of the regression our team just found?", "What is the status of the workspace right now?",
 "What is the binary size after your changes?", "What was the exact error from the terminal output?",
 "What does the symbol in the screenshot mean?", "How many steps remain in the plan we agreed on?",
 "How can I finish the fix you proposed without modifying unrelated files?", "What is the exact checksum of build.log?",
 "Inspect the source and identify why the same test keeps failing.", "Check whether version 14 retained the old behavior.",
 "Update the master record but preserve its history.", "Replace only the specified string in the file.",
 "Create a temporary configuration and verify its syntax.", "Compare the performance numbers already recorded.",
 "Decide which installed runtime is compatible with the phone.", "Find the line in the code where the provider was selected.",
 "Determine whether the pending operation is authorized.", "Verify all prior fixes before shipping anything.",
 "Use the measured results to select a lower-memory model.", "What should be done next for the unfinished project?",
 "Which exact entry in the saved records is missing?", "Determine the reason why the build failed on ARM.",
 "Review the repository locally without making commits.", "Give the literal value of MODE in prefs.ini."
]
ROUTINE_ES = [
 "¿Qué significa fracción irreducible?", "¿Qué es una disyunción lógica?", "¿Cuántos grados tiene un ángulo llano?",
 "¿Cuál es la unidad SI de potencia?", "¿Qué suele indicar el código HTTP 401?", "Define una constante matemática.",
 "¿Qué significa JPEG?", "¿Cuál es el símbolo del sodio?", "¿Cuántos bytes tiene un mebibyte?",
 "Traduce puerta al alemán.", "¿Qué es lo contrario de descendente?", "¿Qué es un dígito binario?",
 "¿Qué es un desbordamiento de pila?", "Da el plural de raíz.", "¿Qué significa TLS?",
 "¿Qué es una búsqueda lineal en general?", "¿Cuánto es 23 al cuadrado?", "¿Para qué sirven los corchetes?",
 "¿Qué es un transistor?", "Define grafo no dirigido.", "¿Cuántos grados Celsius tiene un kelvin de diferencia?",
 "¿Qué es un carácter Unicode?", "¿Qué es la suma de comprobación?", "¿Qué significa la sigla RISC?",
 "Nombra un océano adyacente a Perú.", "¿Qué es el separador decimal?", "¿Qué es un sufijo en lingüística?",
 "Convierte F hexadecimal a decimal.", "¿Qué es una columna de matriz?", "¿Cuál es la unidad de voltaje?",
 "¿Qué es un identificador de proceso en informática?", "¿Qué es un enlace Markdown?"
]
DEEP_ES = [
 "¿Cuál es el identificador exacto del servicio que acabas de iniciar?", "¿Cuál es el hash del binario instalado ahora?",
 "¿Qué significa la advertencia que te enseñé?", "¿Cuántas pruebas ha aprobado DEM hoy?",
 "Define la variable responsable del fallo de mi aplicación.", "¿Qué latencia mediste en mi teléfono?",
 "¿Cuál fue el valor de la opción más reciente?", "¿Qué permiso necesita el archivo que subí?",
 "¿De dónde viene la regresión que encontramos recién?", "¿Cuál es el estado actual del workspace?",
 "¿Cuánto pesa el ejecutable después de tus cambios?", "¿Cuál fue el error exacto de la terminal?",
 "¿Qué significa el símbolo de la captura?", "¿Cuántos pasos faltan de lo acordado?",
 "¿Cómo termino la corrección que sugeriste sin alterar otras cosas?", "¿Cuál es el hash de build.log?",
 "Inspecciona el código y descubre por qué sigue fallando la prueba.", "Comprueba si la versión 14 conserva la conducta anterior.",
 "Actualiza el registro maestro conservando el historial.", "Sustituye exclusivamente la cadena indicada en el archivo.",
 "Crea una configuración temporal y verifica su sintaxis.", "Compara las mediciones guardadas.",
 "Determina qué runtime instalado funciona en el teléfono.", "Busca la línea donde se seleccionó el proveedor.",
 "Determina si la operación pendiente está autorizada.", "Verifica las correcciones antes de distribuir nada.",
 "Elige un modelo de menor memoria usando mediciones registradas.", "¿Qué toca hacer para terminar lo pendiente?",
 "¿Qué entrada exacta falta en los registros?", "Encuentra por qué no compiló para ARM.",
 "Audita el repositorio local sin crear commits.", "Dime el valor literal de MODE en prefs.ini."
]
def main():
    p=argparse.ArgumentParser()
    p.add_argument("--assets", required=True);p.add_argument("--head", required=True);p.add_argument("--report", required=True);a=p.parse_args()
    rows=[(q,label,lang) for lang,r,d in [("en",ROUTINE_EN,DEEP_EN),("es",ROUTINE_ES,DEEP_ES)] for label,ls in [("routine",r),("deep",d)] for q in ls]
    existing={r[0].casefold() for split in ("train","calibration","holdout") for r in augmented(split)}
    existing|={x[0].casefold() for x in challenge()+context()}
    existing|={q.casefold() for q in R_EN+D_EN+R_ES+D_ES}
    assert len(rows)==len({q.casefold() for q,_,_ in rows})==128
    assert not existing.intersection(q.casefold() for q,_,_ in rows)
    head=json.loads(pathlib.Path(a.head).read_text())
    result=run(Encoder(a.assets,threads=2), head, rows)
    for key in ("base","guard"):
        r=result[key];r["lower95_if_zero_errors"]=bounds(r["accepted"],r["unsafe"])
        r["routing_accuracy"]=(r["routine_correct"]+64-r["unsafe"])/128
    result["head_sha256"]=hashlib.sha256(pathlib.Path(a.head).read_bytes()).hexdigest()
    result["scope"]="internally authored prospective challenge, no real-user distribution; diagnostic only"
    pathlib.Path(a.report).write_text(json.dumps(result,ensure_ascii=False,indent=2)+"\n")
    print({k:v for k,v in result.items() if k!="rows"},flush=True)
if __name__=="__main__":main()
