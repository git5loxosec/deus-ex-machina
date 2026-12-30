"""Compare JSONL from two parity35 processes. No network calls.
Use models checked by both engines and tests/nx_parity35.jsonl on stdin,
DEM_NX_REUSE=0 and TOKENIZERS_PARALLELISM=false. Supply both output paths.
The corpus combines existing regression examples with 33 short translations
and Spanish variants. It is intended for parity, not to estimate accuracy."""

import json, sys
from pathlib import Path


def rows(path):
    return list(map(json.loads, Path(path).read_text().splitlines()))


def compare(old, new):
    source = rows(Path(__file__).with_suffix(".jsonl"))
    a, b = rows(old), rows(new)
    fields = (
        "answer",
        "english",
        "requires_review",
        "review_reasons",
        "verified_difference",
        "aligned_relation",
        "semantic_difference",
        "panel_difference",
        "context_name",
        "fallback",
        "recalibrated",
        "actions",
    )
    total = 0
    bounded = 0
    for i, (q, x, y) in enumerate(zip(source, a, b, strict=True)):
        if "error" in x or "error" in y or any(x.get(k) != y.get(k) for k in fields):
            raise ValueError(f"Different decision at line {i + 1}")
        if q["mode"] == "translate":
            if not x.get("english"):
                raise ValueError("Missing output")
            total += 1
        elif not x.get("answer") and not x.get("requires_review"):
            raise ValueError(f"Incomplete comparison at line {i + 1}")
        if y.get("translation_bound"):
            if not (
                x.get("attempted")
                and not y["attempted"]
                and y["margin_min"] <= x["margin"] <= y["margin_max"]
                and y["margin_min"] * y["margin_max"] > 0
            ):
                raise ValueError("Incorrect interval")
            bounded += 1
        elif x.get("attempted") != y.get("attempted"):
            raise ValueError("Unexpected change of route")
    return dict(
        unchanged=len(a), translations=total, comparisons=len(a) - total, intervals_checked=bounded
    )


if __name__ == "__main__":
    print(json.dumps(compare(*sys.argv[1:])))
