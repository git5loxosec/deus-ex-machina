#!/usr/bin/env python3
"""Measure the actual local SystemOne endpoint without project data."""
import argparse
from contextlib import contextmanager
import http.client
import json
from pathlib import Path
import signal
import socket
import time
import urllib.error
import urllib.request

import s1_calibration as calibration


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect())


@contextmanager
def response_deadline(seconds):
    """Hard wall-clock budget on Linux/Termux (the managed benchmark is a CLI)."""
    if signal.getitimer(signal.ITIMER_REAL) != (0.0, 0.0):
        raise RuntimeError("a response deadline is already active")
    def expired(_signal, _frame):
        raise TimeoutError("S1 deadline exceeded")
    previous = signal.signal(signal.SIGALRM, expired)
    try:
        signal.setitimer(signal.ITIMER_REAL, seconds)
        yield
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)
        signal.signal(signal.SIGALRM, previous)


def post_json(port, path, payload, timeout_ms=calibration.DEADLINE_MS, limit=16384):
    """Shared bounded numeric-loopback transport. No external destinations."""
    if (type(port) is not int or not 1 <= port <= 65535
            or path not in ("/v1/systemone", "/translate")
            or not 1 <= timeout_ms <= calibration.DEADLINE_MS
            or not 1 <= limit <= 16384):
        raise ValueError("invalid local endpoint or budget")
    req=urllib.request.Request(f"http://127.0.0.1:{port}{path}",
        data=json.dumps(payload,ensure_ascii=False).encode(),
        headers={"Content-Type":"application/json"})
    with response_deadline(timeout_ms/1000):
        with OPENER.open(req,timeout=timeout_ms/1000) as resp:
            raw=resp.read(limit+1)
    if len(raw)>limit:
        raise ValueError("oversized response")
    return json.loads(raw)


def measure(case, alias, port):
    ident, lang, split, prompt, expected = case
    payload = {"state": prompt, "model": alias, "questions": {"route": calibration.QUESTION}}
    start = time.monotonic()
    status, choice, probs = "transport", None, None
    try:
        choice, probs = calibration.parse_answer(post_json(port, "/v1/systemone", payload))
        status = "ok"
    except (TimeoutError, socket.timeout):
        status = "timeout"
    except (OSError, urllib.error.URLError, http.client.HTTPException):
        status = "transport"
    except (ValueError, KeyError, TypeError, AttributeError, OverflowError):
        status = "invalid"
    elapsed = max(1, round((time.monotonic()-start)*1000))
    if status == "ok" and elapsed > calibration.DEADLINE_MS:
        status, choice, probs = "timeout", None, None
    return dict(case_id=ident, language=lang, split=split, expected=expected,
                status=status, choice=choice, probabilities=probs, ms=elapsed)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--engine", choices=("kev", "verdict"), default="kev")
    p.add_argument("--extended", action="store_true")
    p.add_argument("--report-only", action="store_true", help="Record rejection instead of failing on calibration")
    args = p.parse_args()
    alias, port = ("kev-latest", 8091) if args.engine == "kev" else ("laya-multilingual", 8092)
    rows = [measure(case, alias, port) for case in calibration.suite(args.extended)]
    report = calibration.make_report(args.engine, rows, args.extended)
    args.output.write_text(json.dumps(report, indent=2, allow_nan=False)+"\n")
    print(json.dumps(report, indent=2, allow_nan=False))
    if not args.report_only and (not args.extended or not calibration.passes(report)):
        raise SystemExit("S1 sin calibración extendida suficiente; mantener ruta conservadora")


if __name__ == "__main__":
    main()
