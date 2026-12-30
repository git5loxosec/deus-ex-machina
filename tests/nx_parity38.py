"""Audit the native probes. Only reviewed differences may change between versions.
Run with the paths of parity35 from both source revisions and the model directory.
"""

import json, os, sys, subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
BANKS = {
    "nx_parity35": {77: "polarity"},
    "nx_extra36": {},
    "nx_extra38": {8: "polarity", 9: "attribute", 12: "attribute", 24: "polarity"},
}


def read(bank):
    return [json.loads(s) for s in (HERE / (bank + ".jsonl")).read_text().splitlines()]


def contrast():
    for item in read("nx_contrasts38"):
        a, b = item["a"], item["b"]
        for x, y in [(a, b)] + ([(b, a)] if a != b else []):
            yield dict(language="es", mode="selective", review_facts=True, a=x, b=y), item["gold"]


def probe(exe, models, items):
    p = subprocess.run(
        [str(Path(exe).resolve()), str(Path(models).resolve())],
        text=True,
        capture_output=True,
        env=dict(os.environ, DEM_NX_REUSE="0", TOKENIZERS_PARALLELISM="false"),
        input="".join(json.dumps(q, ensure_ascii=False) + "\n" for q in items),
        check=True,
    )
    rows = [json.loads(line) for line in p.stdout.splitlines()]
    for q, r in zip(items, rows, strict=True):
        elapsed = r.pop("t")
        if type(elapsed) != int or elapsed < 0 or "error" in r or r.get("actions") != []:
            raise ValueError("Invalid result")
        if q["mode"] == "translate":
            if not r.get("english"):
                raise ValueError("Translation missing")
        elif not r.get("answer") and not r.get("requires_review"):
            raise ValueError("Comparison missing")
    counts = json.loads(p.stderr.strip().splitlines()[-1])
    if counts["mt_hits"] or counts["pair_hits"]:
        raise ValueError("Unexpected reuse")
    return rows, {k: v for k, v in counts.items() if not k.endswith("_us")}


def audit(bank, pair):
    (a, old), (b, new) = pair
    if bank == "contrast":
        labels = [g for _, g in contrast()]
        prev = [x.get("answer") == g for x, g in zip(a, labels, strict=True)]
        now = [x.get("answer") == g for x, g in zip(b, labels, strict=True)]
        if any(x and not y for x, y in zip(prev, now)):
            raise ValueError("Contrast regression")
        return dict(
            pairs=len(read("nx_contrasts38")),
            orders=len(now),
            v37_correct=sum(prev),
            v38_correct=sum(now),
            regressions=0,
        )
    changes = []
    for i, (x, y) in enumerate(zip(a, b, strict=True), 1):
        if bank == "nx_extra36" and y.get("answer") != ("Sí" if i <= 6 else "No"):
            raise ValueError("Label mismatch")
        reason = BANKS[bank].get(i)
        if reason:
            if x.get("answer") != "Sí" or y != dict(
                answer="No",
                verified_difference=True,
                requires_review=False,
                review_reasons=[reason],
                actions=[],
            ):
                raise ValueError(f"Unverified correction {bank} {i}")
            changes.append(dict(line=i, reason=reason, before="Sí", after="No"))
        elif x != y:
            raise ValueError(f"Unexpected change {bank} {i}")
    return dict(evaluated=len(a), identical=len(a) - len(changes), corrected=changes, v37=old, v38=new)


def run(exe, models):
    output = {}
    for bank in [*BANKS, "contrast"]:
        items = [x for x, g in contrast()] if bank == "contrast" else read(bank)
        output[bank] = probe(exe, models, items)
        print(bank, "OK", file=sys.stderr, flush=True)
    return output


def compare(before, after):
    return {k: audit(k, (before[k], after[k])) for k in [*BANKS, "contrast"]}


if __name__ == "__main__":
    old, new, models = sys.argv[1:]
    print(json.dumps(compare(run(old, models), run(new, models)), ensure_ascii=False))
