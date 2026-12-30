"""Conservative review signal. No label changes, no translation or action dispatch."""
from collections import Counter
import re,unicodedata
def conflicts(a,b,keep=()):
    def facts(t):
        s=unicodedata.normalize('NFC',t)
        nums=Counter(re.findall(r'(?<!\w)[+−-]?\d+(?:[.,:]\d+)*%?',s))
        words=re.findall(r"[^\W\d_]+",s)
        names=Counter(w for j,w in enumerate(words) if (j>0 and w[0].isupper()) or w.isupper() and len(w)>1)
        literals=Counter(x for x in keep for _ in re.finditer(r'(?<!\w)'+re.escape(x)+r'(?!\w)',s) if x)
        return nums,names,literals
    return [k for k,x,y in zip(('quantity','name','literal'),facts(a),facts(b)) if x!=y]

def review(a,b,keep,result):
    flags=conflicts(a,b,keep)
    result['review_reasons']=flags
    result['requires_review']=bool(flags) or result.get('answer') is None
    if flags:
        result['unverified_answer']=result.get('answer')
        result['answer']=None
    return result
