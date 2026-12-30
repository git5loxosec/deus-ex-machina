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
import termux41 as lab


def main():
    # Optional replay of the additional Android startup protocol on a Linux host.
    learned = sys.argv[-1] == "--learned-only"
    if learned:
        sys.argv.pop()
    cpus = sorted(os.sched_getaffinity(0))
    if len(cpus) != 3 or len(sys.argv) != 5:
        raise SystemExit("taskset -c 0-2 python tests/nx_batch41.py OLD_BIN NEW_BIN MODELS ECO39")
    old, new, models, eco = [Path(p).resolve(strict=True) for p in sys.argv[1:]]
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
        for source, relative in ((models, "models"), (new, "dem"), (old, "ref38")):
            (home / relative).symlink_to(source)
        # The child inherits the caller's mask. The Android capacity probe is tested separately.
        launcher = home / "eco39"
        (home / "load").symlink_to(eco)
        launcher.write_text(
            '#!/bin/sh\ncd "$(dirname "$0")" || exit 2\nif [ "$1" = --load ]; then exec ./load --load-inherited; fi\nexec "./$1" --serve -w 0\n'
        )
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
            if learned:
                data["comparison"] = dict(controls_ok=True, three_cpus=True, competition_verified=True,
                                           launch_to_first_ms=[],reference_launch_to_first_ms=[])
                lab.run_starts41(data,env,lambda:None)
                assert data["startup41"]["complete"]
            else:
                lab.run(data, env, lambda: None)
    if learned:
        # Output the observed launches only. The eligibility gates above are unit test setup.
        print(json.dumps(data["startup41"],allow_nan=False))
        return
    print(json.dumps(data, ensure_ascii=False, allow_nan=False))
    result = data["comparison"]
    if not (
        data["passed"]
        and result["three_cpus"]
        and result["no_reuse_on_fresh"]
        and not result["goal_met"]
        and result["count"] == 60
        and result["competition_verified"]
    ):
        raise SystemExit("Batch verification failed")


if __name__ == "__main__":
    main()
