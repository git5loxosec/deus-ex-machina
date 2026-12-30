"""Recompute paired V21/V22/V23 metrics from the public test labels in the evidence."""
import json,sys
from nx_score22 import compare as paired,studio

def compare(rows):
    assert set(rows)=={'V21','V22','V23'}
    result={k:studio(v) for k,v in rows.items()}
    for baseline in ('V21','V22'):
        delta=paired(rows[baseline],rows['V23'])
        del delta['V21'],delta['V22']
        result['against_'+baseline]=delta
    return result
if __name__=='__main__':
    data=json.load(open(sys.argv[1]))
    result=compare(data['rows'])
    assert result==data['summary']
    print(json.dumps(result,ensure_ascii=False,indent=2))
