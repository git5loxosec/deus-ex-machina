# DEM · Hybrid Cognitive Engine (experimental)

## Audit

HCE extends the existing deterministic intent/commands/dialogue (S0),
cognitive graph, adaptive router, memory, MCP bridge and existing
agent.prepare/execute and objective/review checks (S2/S3).
It adds no action type or permission. The optional local Kev-compatible
SystemOne endpoint (S1) advises routing only, not trust or execution. It sees
only the short task, never project files or retrieved context.

## Trial

The binary does not bundle model weights, Torch or llama-server. Kev-0.5B
uses a custom pointer head, not a conventional drop-in GGUF; evaluate Kev-0.8B+
on a compatible independently installed local server.

Start a compatible llama.cpp server with a checksum-verified licensed GGUF:

    llama-server -m /path/to/model.gguf --host 127.0.0.1 --port 8081 -c 4096

Use the existing table in ~/.config/dem/config.toml:

    [providers.local]
    enabled = true
    endpoint = "http://127.0.0.1:8081/v1"
    model = "local-model"

Enable the experimental engine (default off):

    export DEM_HCE=1
    export DEM_LOCAL_ONLY=1
    export DEM_HCE_LOCAL_RESERVE_MIB=512

DEM_LOCAL_ONLY isolates model requests, not other network features. Optional
Kev, in a separate local process:

    export DEM_KEV_ENDPOINT=http://127.0.0.1:8091/v1/systemone
    export DEM_KEV_MODEL=kev-0.8b
    export DEM_HCE_KEV_TIMEOUT_MS=250
    export DEM_HCE_KEV_RESERVE_MIB=512

Set DEM_KEV_API_KEY privately if authentication is needed. Numeric loopback
only, no redirects or proxy. On timeout/invalid result, fallback to the
existing router. Explicit single/ensemble modes remain unchanged.

## Benchmark

    python3 scripts/bench-hce.py --candidate http://127.0.0.1:8081/v1 local-model --output hce-report.json
    export DEM_HCE_BENCHMARK="$PWD/hce-report.json"

Repeat with more candidates, same device and same context size.
The runtime accepts matching model labels with at least 12 samples and 90%
accuracy. P95 informs routing; otherwise observed latency is used. This
small synthetic exact-answer suite is not proof of coding aptitude.
Measure real device P50/P95, memory, battery and temperature separately.

## Remaining gates

The resource check reads MemAvailable; it is not a measured model-size or
thermal controller. Automatic process launch/unload, GGUF downloads,
native Kev mobile runtime, representative Spanish calibration and genuine
device-level benchmarking remain future work. No sub-100ms claim.
Existing commands, local memory and authorized MCP are preserved.
