"""Offline routing experiment. This never authorizes actions or enables a model."""
import re,unicodedata
from nx_route_robust import fence
from nx_route_selective import eligible
context=re.compile(r"\b(?:i|we|you|they|that|this|here|there|currently|on screen|pasted|shared|provided|above|below|attached|uploaded|log|image|console|device|project|folder|screen|running|shown|active|failed|broken|output|warning|temperature|battery|yesterday|before|earlier|yo|nos|aquí|ahí|allí|pegué|pegaste|adjunto|pantalla|dispositivo|proyecto|carpeta|imagen|registro|consola|salida|activo|activa|batería|temperatura|anterior|antes|[a-záéíóú]+mos|[a-záéíóú]+ste)\b",re.I)
commitments=re.compile(r"\b(?:acordad[oa]s?|pactad[oa]s?|prometid[oa]s?|definid[oa]s? previamente|según lo|acuerdo anterior|acordé|acordaste|quedamos|faltan|restan|convenid[oa]s?|promised|agreed|remaining|left to do|as discussed|as planned|as decided|our agreement|previous agreement|outstanding|previously approved)\b",re.I)
def needs_history(prompt):
    return bool(commitments.search(unicodedata.normalize('NFKC',prompt)))

def route(q,p):
    s=unicodedata.normalize("NFKC",q).strip()
    if needs_history(s) or not s or len(s)>180 or re.search(r"[\n\r;/:]",s) or context.search(s) or fence(s):return False
    return bool(eligible(s) or p>=0.50)
