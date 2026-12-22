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
thermal controller. See the managed local trial below. Native Kev mobile runtime,
representative Spanish calibration and physical device benchmarking remain gates. No sub-100ms claim.
Existing commands, local memory and authorized MCP are preserved.

## Managed local trial (phase 2)

On Termux ARM64, install Python and curl (`pkg install python curl`).
From the extracted trial directory:

    python scripts/hce-local.py setup qwen
    python scripts/hce-local.py status
    python scripts/hce-local.py run qwen -- bash ensayo.sh

The first command downloads the pinned llama.cpp b13597 release archive and
the official Qwen2.5-Coder 1.5B Q4_K_M GGUF; both are SHA256-verified. Allow
about 2 GB free disk and at least 2500 MiB available RAM. Setup and runtime
are separate. The managed command selects a fixed loopback provider without
changing the existing TOML, turns off cloud providers for inference, and
terminates the child model process on exit. Existing project/Studio data
and S0/S3 paths remain intact. Running without this wrapper preserves the
original provider configuration. No network isolation of independent MCP,
research, or shell actions is implied.

The supervisor uses MemAvailable, Termux:API temperature (battery sensor)
and charge level if available; unknown Android sensor readings are not
invented. It starts with a short context and at most four threads; thermal
or battery pressure present at startup selects eco. Critical pressure stops
local model children rather than repeatedly restarting them. The original
local deterministic functionality remains; restart the wrapper after recovery.
Thermal/battery levels are conservative initial policies, not measured
device-specific thresholds.

Kev uses the upstream Kev-0.8B pointer-head architecture (not llama.cpp).
On a compatible Linux CPU host with Git and uv and sufficient storage:

    python3 scripts/hce-local.py setup kev
    python3 scripts/hce-local.py run kev -- python3 scripts/bench-kev.py --output kev-report.json

This checks out Kev's pinned source and warms the model cache before testing
offline startup. The official runtime requires Python 3.12 and Torch.
Native Bionic/Termux Kev is not validated; a compatible Linux/proot runtime
is a separate experimental prerequisite. Do not advertise both as working
on Android until physical verification. Running both on Linux requires
sufficient RAM; an absent or timed-out Kev must fall back to S2.
SystemOne returns advisory classifications, not security authorization.

Run the real Qwen benchmark after setup:

    python3 scripts/hce-local.py run qwen -- python3 scripts/bench-hce.py --candidate http://127.0.0.1:8081/v1 qwen2.5-coder-1.5b --output qwen-report.json

Benchmarks use actual endpoint replies; a test report must identify host and
model. English and Spanish Kev samples are separated. A calibration failure
is not evidence of a working Spanish decision system. No physical latency,
battery consumption, native Kev availability, or release readiness is claimed.

A second candidate, Qwen3-1.7B Q4_K_M, can be evaluated using the same suite.
The managed runner's auto mode only selects an installed model with a local
report reaching 90% exact-answer accuracy, ranking accuracy before P95:

    python3 scripts/hce-local.py setup qwen3
    mkdir -p ~/.local/share/dem-hce
    python3 scripts/hce-local.py run qwen3 -- python3 scripts/bench-hce.py --candidate http://127.0.0.1:8081/v1 qwen3-1.7b --output ~/.local/share/dem-hce/qwen3-1.7b.json
    python3 scripts/hce-local.py run auto -- bash ensayo.sh

For the original Qwen use the same procedure and report filename
qwen2.5-coder-1.5b.json. Use explicitly chosen models for development only;
benchmark-selected models are still not proof of full agent capability.

A third, larger candidate is the official Qwen3-4B Q4_K_M (`setup qwen4`,
`run qwen4`, alias `qwen3-4b`). It takes around 2.5 GB of storage for
weights and requires at least 5500 MiB available RAM, normal temperature
and battery profile. Auto selection checks current RAM and calibration.
The controller also reports sampled child-process RSS (not total system
memory or battery energy). The benchmark report includes only synthetic
answers so failures are diagnosable without logging real project prompts.

Resource budgets were increased following real Linux CPU measurements:
2500 MiB available RAM for Qwen2.5, 3200 MiB for Qwen3-1.7B and 5500 MiB
for Qwen3-4B. These conservative starting budgets are not a guarantee on
Android. Calibration generates the local report directly:

    python3 scripts/hce-local.py setup qwen4
    python3 scripts/hce-local.py calibrate qwen4
    python3 scripts/hce-local.py run auto -- bash ensayo.sh

The calibration leaves no model process running afterward. The small
candidates are diagnostic; failures do not lower the 90% selection floor.

## Interchangeable S1: Verdict and Laya Multilingual

The managed supervisor supports Verdict v0.4.0 (source revision
`4a0b862ec9586498bcc320d10de6728d9417a33a`) with ONNX Runtime 1.30.0 and
Laya Multilingual (export revision `71ec1377c81baef73d4473d43f2257abe13345c8`).
Weights, tokenizer, manifest and ONNX Runtime release archive have pinned
SHA256 hashes. Linux x86_64 and ARM64 glibc setup builds Verdict from source;
native Bionic/Termux is deliberately not enabled until a physical test.
No Docker or Python ML runtime is needed for Verdict serving.

On compatible Linux with Rust/cargo, curl and git:

    python3 scripts/hce-local.py setup verdict
    python3 scripts/hce-local.py calibrate-decision verdict
    python3 scripts/hce-local.py setup kev
    python3 scripts/hce-local.py calibrate-decision kev
    python3 scripts/hce-local.py select-decision
    python3 scripts/hce-local.py run auto -- bash ensayo.sh

The final launcher example is for the trial package on its intended device;
on Linux use your existing DEM command. `run auto` chooses the calibrated
local Qwen and then an eligible S1 if RAM permits. `run --decision off auto`
disables S1. The managed adapter uses `DEM_S1_ENDPOINT`, `DEM_S1_MODEL`,
`DEM_HCE_S1_TIMEOUT_MS`, and optionally `DEM_S1_API_KEY`; legacy manual
Kev environment variables still work.

Both classifiers are evaluated with the same 32 bilingual requests (the prior
16 plus a separate 16-case holdout), matched two-core CPU affinity, strict 95%
per-decision probability, measured P95 and sampled process RSS. Eligibility:
at least 90% total accuracy, 87.5% per language, no wrong high-confidence
decisions, at least two correct high-confidence routine decisions, P95 at
most 2 seconds, and measured memory headroom. Eligible candidates are ranked
by correct routine coverage, then P95 and RSS. If neither qualifies, S0/S2
remain active; no confidence threshold is lowered. This small synthetic
suite does not certify security or autonomous operation.

Explicit `run kev` or `run verdict` is diagnostic; managed Qwen launches only
a locally calibrated S1. All S1 decisions remain advisory, and existing
Rust action validation and S3 checks remain authoritative. No native Android
Verdict/ONNX claim is made; compatible Linux/proot is a separate experiment.

Local managed services use separate loopback ports: Qwen 8081, Kev 8091,
Verdict 8092. This avoids TIME_WAIT collisions during sequential calibration.
