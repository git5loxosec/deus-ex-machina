"""Bounded generic language/calendar constructions, for shadow routing only.
Never emits an answer, grants tool permission, or reads user state.
"""
import re,unicodedata
month_en=r"(?:January|February|March|April|May|June|July|August|September|October|November|December)"
month_es=r"(?:enero|febrero|marzo|abril|mayo|junio|julio|agosto|septiembre|octubre|noviembre|diciembre)"
calendar=re.compile(rf"(?:what (?:is the )?(?:(?:previous|next) )?month (?:comes )?(?:before|after) {month_en}|qué mes (?:es |viene )?(?:anterior a|posterior a|antes de|después de) {month_es})",re.I)
spelling=re.compile(r"(?:how do you spell|spell|cómo se (?:escribe|deletrea)|deletrea) [^\W\d_]{2,32}",re.I)
generic=re.compile(r"(?:define|what is|what does|qué es|qué significa) (?:[\w-]+ ){0,4}[\w-]+(?: mean)?",re.I)
reference=re.compile(r"\b(?:my|his|her|their|your|our|it|this|that|those|these|current|above|file|folder|workspace|session|browser|project|history|previous|last|next|now|before|latest|earlier|we|they|you|i|here|the|error|active|attached|installed|local|used|device|failed|mi|mis|tu|tus|su|sus|ese|esa|este|esta|eso|esto|actual|últim[ao]|anterior|archivo|carpeta|pantalla|proyecto|sesión|adjunto|historial|hoy|ayer|antes|ahora|aquí|la|el|los|las|que|ya|fallo|activo|usado|instalado|dispositivo|[a-záéíóú]+mos|[a-záéíóú]+ste)\b",re.I)
def standalone(q,p):
    q=unicodedata.normalize('NFKC',q).strip().removeprefix('¿').removesuffix('?').removesuffix('.')
    if not q or len(q)>120 or any(c in q for c in '\r\n\0'):return False
    if calendar.fullmatch(q) or spelling.fullmatch(q):return True
    if reference.search(q) or not generic.fullmatch(q):return False
    # A general definition with no article must be explicitly requested.
    return bool(p>=.98 or re.fullmatch(r"define [^\W\d_]+(?: (?:of |de )?[^\W\d_]+)?",q,re.I))

def route(q,p):
    from nx_route_v16 import route as original,needs_history
    return not needs_history(q) and (original(q,p) or standalone(q,p))
