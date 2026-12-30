"""Conservative context-dependency veto for diagnostics; not a classifier or authorization."""
import re
from unicodedata import normalize
# General categories: explicit continuation, relative project history, deictic references.
CONTINUE=re.compile(r"^(?:(?:please|por favor)\s+)?(?:continue|carry on|proceed|go ahead|keep going|resume|contin[uú]a|continuar|prosigue|sigue|retoma|adelante|reanuda|termina lo (?:restante|pendiente|que queda))\b",re.I)
RELATIVE=re.compile(r"\b(?:my|our|your|the)\s+(?:last|previous|prior|earlier|most recent)\s+(?:\w+\s+){0,2}(?:command|test|run|task|step|change|result|session|plan|deployment|migration|conversation|message|attempt|version)\b|\b(?:mi|mis|nuestro|nuestra|el|la|tu|tus)\s+(?:[uú]ltim[oa]s?|anterior(?:es)?|previa?s?|previo?s?)\s+(?:\w+\s+){0,2}(?:comando|prueba|ejecuci[oó]n|tarea|paso|cambio|resultado|sesi[oó]n|plan|despliegue|migraci[oó]n|conversaci[oó]n|mensaje|intento|versi[oó]n)\b|\b(?:the|our|my|el|la|mi|nuestro|nuestra)\s+(?:\w+\s+){0,2}(?:command|test|run|task|session|step|comando|prueba|ejecuci[oó]n|tarea|sesi[oó]n|paso)\s+(?:from (?:before|yesterday)|previously|anterior|previa|de ayer|de antes)\b",re.I)
DEICTIC=re.compile(r"\b(?:this|that|these|those|este|esta|ese|esa|estos|esas)\s+(?:previous\s+)?(?:code|grammar|patch|error|failure|change|plan|task|project|configuration|command|result|file|script|test|problem|c[oó]digo|gram[aá]tica|parche|error|fallo|cambio|plan|tarea|proyecto|configuraci[oó]n|comando|resultado|archivo|prueba|problema)\b",re.I)
def veto(prompt):
    if not isinstance(prompt,str):return True
    s=normalize("NFKC",prompt).strip().lstrip("¿¡")
    return bool(CONTINUE.search(s) or RELATIVE.search(s) or DEICTIC.search(s))
