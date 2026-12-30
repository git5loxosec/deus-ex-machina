"""Local stress plus 1/2/3 CPU checks. Run on a mask of three CPUs.
Usage: python tests/nx_soak37.py /path/to/dem36 /path/to/dem37 /path/to/models [seconds]
Uses the same authenticated Studio flow as the phone. Does not label CPU type or screen state.
"""

import json, os, sys, time
from pathlib import Path
from nx_measure37 import engine
import termux37 as lab


def check(api, items, expected):
    results = []
    for case, ref in zip(items, expected, strict=True):
        new = api.query(case)
        if not lab.same(ref, new):
            raise RuntimeError(f"Output mismatch {new['query_sha256']}")
        results.append(new)
    return results


def read_kib(pid):
    for line in Path(f"/proc/{pid}/status").read_text().splitlines():
        if line.startswith("VmRSS:"):
            return int(line.split()[1])
    return None


def main():
    old, new, models = map(lambda p: Path(p).resolve(), sys.argv[1:4])
    seconds = int(sys.argv[4]) if len(sys.argv) > 4 else 120
    cores = sorted(os.sched_getaffinity(0))
    if not __debug__ or len(cores) != 3 or seconds < 1:
        raise SystemExit(
            "Use taskset with exactly 3 allowed CPUs, positive duration and assertions enabled"
        )
    items = lab.fresh()
    with engine(36, old, models, False) as (_, api, _):
        expected = [api.query(c) for c in items]
    for size in (1, 2, 3):
        os.sched_setaffinity(0, cores[:size])
        try:
            with engine(37, new, models, False) as (proc, api, _):
                start = time.monotonic()
                rss = [read_kib(proc.pid)]
                rounds = []
                while True:
                    batch = check(api, items, expected)
                    rounds.append(lab.times(batch))
                    rss.append(read_kib(proc.pid))
                    c = api.counters()
                    info = c["inference"]
                    assert c["effective"] == cores[:size] and info["lanes"] == size
                    assert info["mt_hits"] == info["pair_hits"] == 0
                    assert info["max_assistants"] == size - 1
                    if size < 3 or time.monotonic() - start >= seconds:
                        break
                print(
                    json.dumps(
                        dict(
                            cpu_count=size,
                            seconds=round(time.monotonic() - start, 2),
                            cycles=len(rounds),
                            queries=len(items) * len(rounds),
                            same_as_v36=True,
                            first=rounds[0],
                            last=rounds[-1],
                            max_wall_ms=max(b["wall_ms"]["max_ms"] for b in rounds),
                            rss_kib=rss,
                            stats=info,
                        )
                    ),
                    flush=True,
                )
        finally:
            os.sched_setaffinity(0, cores)


if __name__ == "__main__":
    main()
