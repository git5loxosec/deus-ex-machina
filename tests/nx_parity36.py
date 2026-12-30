"""Exact V35/V36 comparison. Supply the two JSONL outputs of the parity35
example on nx_parity35.jsonl, then both outputs on nx_extra36.jsonl.
Run each probe in a new process with DEM_NX_REUSE=0 and
TOKENIZERS_PARALLELISM=false. The single timing field is excluded."""

import json, sys
from pathlib import Path


def read(p):
    return [json.loads(x) for x in Path(p).read_text(encoding="utf8").splitlines()]


def compare(corpus, old, new, expected=None):
    cases = read(Path(__file__).with_name(corpus))
    a, b = read(old), read(new)
    translations = 0
    for i, (q, x, y) in enumerate(zip(cases, a, b, strict=True)):
        for result in (x, y):
            latency = result.pop("t")
            if (
                not isinstance(latency, int)
                or latency < 0
                or "error" in result
                or result.get("actions") != []
            ):
                raise ValueError(f"Invalid result on line {i + 1}")
        if x != y:
            raise ValueError(f"Unequal fields on line {i + 1}")
        if q["mode"] == "translate":
            if not x.get("english"):
                raise ValueError("Translation missing")
            translations += 1
        elif not x.get("answer") and not x.get("requires_review"):
            raise ValueError("Comparison missing")
        if expected is not None and y.get("answer") != expected[i]:
            raise ValueError(f"Incorrect label on line {i + 1}")
    if expected is not None and len(expected) != len(a):
        raise ValueError("Incomplete labels")
    return dict(
        identical=len(a),
        translations=translations,
        comparisons=len(a) - translations,
        labels_checked=len(expected or []),
    )


if __name__ == "__main__":
    before, after, first, second = sys.argv[1:]
    print(
        json.dumps(
            dict(
                regression=compare("nx_parity35.jsonl", before, after),
                extra=compare("nx_extra36.jsonl", first, second, ["Sí"] * 6 + ["No"] * 3),
            )
        )
    )
