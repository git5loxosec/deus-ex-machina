"""Reproduce the full four-session protocol without any Termux interaction.
Run with an affinity mask of exactly three CPUs and two Linux binaries.
Write one JSON to stdout. Does not simulate screen state or battery readings.
"""

import contextlib
import json
import os
from pathlib import Path
import sys
import tempfile
import termux37 as lab


def main():
    cpus = sorted(os.sched_getaffinity(0))
    if len(cpus) != 3 or len(sys.argv) != 4:
        raise SystemExit("taskset -c 0-2 python tests/nx_batch37.py OLD_BIN NEW_BIN MODELS")
    old, new, models = [Path(p).resolve(strict=True) for p in sys.argv[1:]]
    data = dict(
        platform="Linux CPU affinity only",
        sessions=[],
        wake_requested=False,
        reference=True,
        topology=dict(selected=cpus, source="sched_getaffinity"),
        screen_off_manual=None,
    )
    with tempfile.TemporaryDirectory() as temp:
        home = Path(temp)
        for source, relative in ((models, "models"), (new, "dem"), (old, "ref36")):
            (home / relative).symlink_to(source)
        # The child inherits the caller's mask. The Android capacity probe is tested separately.
        launcher = home / "eco37"
        launcher.write_text('#!/bin/sh\nexec "$(dirname "$0")/$1" --serve -w 0\n')
        launcher.chmod(0o700)
        lab.root = home
        env = lab.runtime_env()
        env.update(
            DEM_NX_ASSETS=str(home / "models"),
            DEM_LOCAL_ONLY="1",
            DEM_COST_POLICY="local-only",
            DEM_HCE="1",
            DEM_HCE_NX="1",
            TOKENIZERS_PARALLELISM="false",
            DEM_NX_AFFINITY="1",
            DEM_NX_WAKE="0",
            DEM_NX_THERMAL="0",
        )
        with contextlib.chdir(home), contextlib.redirect_stdout(sys.stderr):
            lab.run(data, env, lambda: None)
    print(json.dumps(data, ensure_ascii=False, allow_nan=False))
    result = data["comparison"]
    if not (
        data["passed"]
        and result["three_cpus"]
        and result["no_reuse_on_fresh"]
        and not result["goal_met"]
        and result["count"] == 60
    ):
        raise SystemExit("Batch verification failed")


if __name__ == "__main__":
    main()
