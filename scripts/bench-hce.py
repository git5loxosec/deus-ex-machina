#!/usr/bin/env python3
"""Synthetic, local-only HCE model benchmark. Never sends project data."""
import argparse
import hashlib
import json
import math
import statistics
import time
import urllib.parse
import urllib.request
from pathlib import Path

CASES = [
    ("¿Cuánto es 2 + 3?", "5"),
    ("Suma 17 y 25.", "42"),
    ("Devuelve la letra inicial de DEM.", "D"),
    ("¿Cuántos lados tiene un triángulo?", "3"),
    ("La capital de Francia.", "París"),
    ("Traduce 'hello' al español.", "hola"),
    ("En Python, len([1,2,3])", "3"),
    ("En Rust, 8 % 3", "2"),
    ("En JavaScript, typeof true", "boolean"),
    ("En Python, sum(range(4))", "6"),
    ("En JSON, ¿cómo se escribe el valor nulo?", "null"),
    ("En SQL, nombre de la cláusula que filtra filas.", "WHERE"),
    ("En binario, representación de 5.", "101"),
    ("En Git, subcomando para ver el estado.", "status"),
    ("En HTTP, código estándar de éxito OK.", "200"),
    ("En Python, valor de (2**3)**2", "64"),
]


def case_digest(prompt, expected):
    return hashlib.sha256(json.dumps([prompt, expected], ensure_ascii=False, separators=(",", ":")).encode()).hexdigest()


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def endpoint(raw):
    url = urllib.parse.urlsplit(raw)
    if (url.scheme != "http" or url.hostname not in ("127.0.0.1", "::1")
            or not url.port or url.username or url.password
            or url.query or url.fragment or url.path.rstrip("/") != "/v1"):
        raise ValueError("Endpoint local numérico /v1 obligatorio")
    return raw.rstrip("/") + "/chat/completions"


def benchmark(url, model):
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect())
    latencies = []
    correct = 0
    cases = []
    for prompt, expected in CASES:
        body = {
            "model": model, "temperature": 0, "max_tokens": 96,
            "response_format": {"type": "json_schema", "json_schema": {
                "name": "answer", "strict": True, "schema": {
                    "type":"object","properties":{"answer":{"type":"string"},
                    "actions":{"type":"array","items":{"type":"string"},"maxItems":0}},
                    "required":["answer","actions"],"additionalProperties":False}}},
            "chat_template_kwargs": {"enable_thinking": False},
            "messages": [
                {"role": "system", "content": Path(__file__).with_name("nx-exact.txt").read_text().strip()},
                {"role": "user", "content": prompt},
            ],
        }
        req = urllib.request.Request(url, json.dumps(body).encode(),
                                     {"Content-Type": "application/json"})
        start = time.monotonic()
        try:
            with opener.open(req, timeout=60) as response:
                value = json.loads(response.read(65537))
            plan = json.loads(value["choices"][0]["message"]["content"])
            ok = plan["answer"].strip().casefold() == expected.casefold() and plan["actions"] == []
            correct += int(ok)
            cases.append({"expected": expected, "answer": plan["answer"][:150], "actions_empty": plan["actions"] == [], "correct": ok})
        except (OSError, ValueError, KeyError, TypeError, IndexError, AttributeError) as exc:
            print(f"Respuesta inválida: {type(exc).__name__}")
            cases.append({"expected":expected,"error":type(exc).__name__,"correct":False})
        elapsed = max(1, round((time.monotonic() - start) * 1000))
        cases[-1].update(case_sha256=case_digest(prompt, expected), elapsed_ms=elapsed)
        latencies.append(elapsed)
    latencies.sort()
    return {"model": f"llama.cpp · {model}", "samples": len(CASES),
            "accuracy": correct / len(CASES),
            "p50_ms": round(statistics.median(latencies)),
            "p95_ms": latencies[math.ceil(len(latencies) * .95) - 1], "cases": cases}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", nargs=2, action="append", required=True,
                        metavar=("URL", "MODEL"), help="One local llama-server per candidate")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    rows = [benchmark(endpoint(raw), model) for raw, model in args.candidate]
    rows.sort(key=lambda r: (-r["accuracy"], r["p95_ms"]))
    report = {"version": 1, "models": rows, "scope": "synthetic exact-answer only"}
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n")
    print(json.dumps(report, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
