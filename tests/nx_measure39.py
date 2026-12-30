"""Isolated Linux A/B. Run with taskset -c 0-2, V38, V39 and the same model folder.
Unlike the Android protocol, this never claims physical CPU class or battery data.
"""

import json, os, subprocess, sys, tempfile
from pathlib import Path
from contextlib import contextmanager
import termux39 as lab


@contextmanager
def engine(version, exe, models, reuse):
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp)
        (home / "cfg/dem").mkdir(parents=True)
        (home / "cfg/dem/config.toml").write_text("[providers]\n")
        (home / "work").mkdir()
        env = lab.runtime_env()
        env.update(
            HOME=tmp,
            XDG_CONFIG_HOME=str(home / "cfg"),
            DEM_WORKSPACE=str(home / "work"),
            DEM_NX_ASSETS=str(models),
            DEM_LOCAL_ONLY="1",
            DEM_COST_POLICY="local-only",
            DEM_HCE="1",
            DEM_HCE_NX="1",
            TOKENIZERS_PARALLELISM="false",
            DEM_NX_AFFINITY="1",
            DEM_NX_REUSE=str(int(reuse)),
        )
        proc = subprocess.Popen(
            [str(exe), "--serve", "-w", "0"],
            cwd=home,
            env=env,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
        )
        try:
            api = lab.Studio(proc, version)
            start = [api.query(lab.cases[i]) for i in [1, 0, 2, 3]]
            assert all(r["ok"] for r in start), start
            before = api.counters()
            assert before["effective"] == sorted(os.sched_getaffinity(0)), before
            yield proc, api, start
        finally:
            proc.terminate()
            try:
                proc.wait(10)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()
            proc.stdout.close()


def measure(version, exe, models, reuse, order):
    with engine(version, exe, models, reuse) as (_, api, start):
        rows = []
        for block in order:
            for case in block:
                row = api.query(case)
                assert row["ok"], case
                rows.append(row)
        c = api.counters()
        if version == 39:
            stats = c["inference"]
            assert stats["lanes"] == 3 and stats["three_way"] > 0
            if reuse:
                assert stats["pair_hits"] > 0 and stats["mt_hits"] > 0
            else:
                assert stats["mt_hits"] == stats["pair_hits"] == 0
        return dict(
            version=version,
            reuse=reuse,
            start=start,
            cases=rows,
            stats=c,
            summary=lab.summarize(rows),
        )


def ticks(pid):
    fields = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return int(fields[11]) + int(fields[12])


def alternating(old, new, models):
    """Keep both engines warm. Only one has an active request at a time.
    Alternate the order per item and again in reverse on the second pass.
    """
    rows = {38: [], 39: []}
    with engine(38, old, models, False) as a, engine(39, new, models, False) as b:
        apis = {38: a, 39: b}
        pairs = lab.novel_blocks() + [[lab.varied_cases()[-1]]]
        for repeat in range(2):
            for i, pair in enumerate(pairs):
                for j, case in enumerate(pair):
                    for version in [39, 38] if (i + j + repeat) % 2 else [38, 39]:
                        proc, api, _ = apis[version]
                        begin = ticks(proc.pid)
                        r = api.query(case)
                        r["cpu_ms"] = round(
                            1000 * (ticks(proc.pid) - begin) / os.sysconf("SC_CLK_TCK")
                        )
                        assert r["ok"], case
                        rows[version].append(r)
                    assert lab.same(rows[38][-1], rows[39][-1]), (rows[38][-1], rows[39][-1])
        for version, (_, api, start) in apis.items():
            c = api.counters()
            assert c["effective"] == sorted(os.sched_getaffinity(0))
            if version == 39:
                stats = c["inference"]
                assert stats["lanes"] == 3 and stats["three_way"] > 0
                assert stats["pair_hits"] == stats["mt_hits"] == 0
                assert stats["early_reverse"] > 0 and stats["cold_three"] == 1
                assert stats["split_projections"] > 0
                assert stats["balanced_panels"] > 0 and stats["parallel_loads"] > 0
            print(
                json.dumps(
                    dict(
                        version=version,
                        reuse=False,
                        cases=rows[version],
                        start=start,
                        stats=c,
                        summary=lab.summarize(rows[version]),
                    ),
                    ensure_ascii=False,
                ),
                flush=True,
            )


def main():
    args = sys.argv[1:]
    alternate = args[0:1] == ["--alternate"]
    old, new, models = [Path(x).resolve() for x in args[int(alternate) :]]
    if not __debug__ or len(os.sched_getaffinity(0)) != 3:
        raise SystemExit("Run on exactly 3 allowed CPUs with assertions enabled")
    if alternate:
        return alternating(old, new, models)
    runs = []
    for i, version in enumerate([38, 39, 39, 38, 39]):
        reuse = i == 4
        blocks = [lab.cases] * 8 if reuse else lab.novel_blocks()
        if i in (2, 3):
            blocks = list(reversed(blocks))
        report = measure(version, new if version == 39 else old, models, reuse, blocks)
        print(json.dumps(report, ensure_ascii=False), flush=True)
        if i in (1, 3):
            a, b = (runs[-1], report) if version == 39 else (report, runs[-1])
            assert all(lab.same(x, y) for x, y in zip(a["cases"], b["cases"], strict=True))
        if reuse:
            assert all(
                r["output_sha256"] == report["start"][[1, 0, 2, 3][j % 4]]["output_sha256"]
                for j, r in enumerate(report["cases"])
            )
        runs.append(report)


if __name__ == "__main__":
    main()
