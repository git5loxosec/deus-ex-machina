"""Actual authenticated Studio API regression, no browser/provider requests."""
import json
import os
import re
import subprocess
import tempfile
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import build_opener, ProxyHandler, Request

BIN=Path(os.environ.get("DEM_TEST_BIN","target/debug/deus-ex-machina")).resolve()
with tempfile.TemporaryDirectory() as d:
    cfg=Path(d)/"cfg/dem/config.toml"
    cfg.parent.mkdir(parents=True)
    cfg.write_text("[providers]\n")
    env={"PATH":os.environ["PATH"],"HOME":d,"XDG_CONFIG_HOME":str(Path(d)/"cfg"),"DEM_WORKSPACE":str(Path(d)/"work"),
         "DEM_HCE":"1","DEM_LOCAL_ONLY":"1","DEM_S1_ENDPOINT":"http://127.0.0.1:8091/v1/systemone",
         "DEM_S1_MODEL":"MODEL_PRIVATE_MARKER","DEM_S1_API_KEY":"SECRET_PRIVATE_MARKER"}
    run=subprocess.Popen([BIN,"--serve","-w","0"],env=env,stdout=subprocess.PIPE,text=True)
    try:
        for _ in range(3): line=run.stdout.readline().strip()
        match=re.fullmatch(r"(http://127\.0\.0\.1:\d+)/#key=(\w+)&project=principal",line)
        assert match,line
        base,key=match.groups()
        opener=build_opener(ProxyHandler({}))
        try:
            opener.open(base+"/api/info",timeout=10)
            raise AssertionError("Unauthenticated Studio info")
        except HTTPError as e:
            assert e.code==401,e.code
        with opener.open(Request(base+"/api/info",headers={"Authorization":"Bearer "+key}),timeout=10) as response:
            raw=response.read()
            info=json.loads(raw)
        status=info["hce"]
        assert status["schema"]==1 and status["local_only"] is True,status
        assert status["s1"]=="configured",status
        assert status["gateway_preferred"]=="deepseek-ai/DeepSeek-V4.1-Flash",status
        assert status["gateway_preferred_state"]=="zero_cost_not_proven",status
        assert status["gateway_openrouter_state"]=="explicit_context_opt_in_required",status
        assert b"SECRET_PRIVATE_MARKER" not in raw and b"MODEL_PRIVATE_MARKER" not in raw
        assert b"127.0.0.1:8091" not in raw
        print("PASS: Studio actual authenticated API, no raw S1 credentials or endpoint")
    finally:
        run.terminate()
        run.wait(timeout=8)
