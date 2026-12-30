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

Repeat with more candidates, same device and same context size.
The managed supervisor validates every row of the fixed 16-case suite and recalculates accuracy and latency before choosing an eligible model. The router uses observed latency instead of trusting a user-supplied summary. This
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
    python scripts/hce-local.py run --interactive qwen -- bash ensayo.sh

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
    python3 scripts/hce-local.py run kev -- python3 scripts/bench-kev.py --report-only --output kev-report.json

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
report reaching 95% exact-answer accuracy, ranking accuracy before P95. At selection time the supervisor revalidates the bounded report and the consistency of its per-case results, just as at calibration time. It excludes candidates when the resource profile is paused:

    python3 scripts/hce-local.py setup qwen3
    mkdir -p ~/.local/share/dem-hce
    python3 scripts/hce-local.py run qwen3 -- python3 scripts/bench-hce.py --candidate http://127.0.0.1:8081/v1 qwen3-1.7b --output ~/.local/share/dem-hce/qwen3-1.7b.json
    python3 scripts/hce-local.py run --interactive auto -- bash ensayo.sh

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
    python3 scripts/hce-local.py run --interactive auto -- bash ensayo.sh

The calibration leaves no model process running afterward. The small
candidates are diagnostic; failures do not lower the 95% selection floor.

## S1: Verdict + Laya Multilingual

Verdict v0.4.0 (revision `4a0b862ec9586498bcc320d10de6728d9417a33a`) with Laya
Multilingual (revision `71ec1377c81baef73d4473d43f2257abe13345c8`) is the preferred
decision engine. The managed supervisor builds a pinned native Rust Tract CPU
patch; weights, tokenizer and changed source files are verified by SHA-256.
The original ONNX Runtime backend is blocked after telemetry-risk review,
including its opt-out build. No old ORT binary or report can qualify the new
backend. Verdict's original protocol and tokenizer are retained. Linux x86_64
and ARM64 glibc are experimental targets; Bionic/Termux native compatibility
is not yet established. In the local Linux native release, the server booted
and returned real Laya probabilities on a diagnostic repeated request. The
first three standard V3 requests exceeded 2 seconds; the repeated diagnostic
was 3184 ms cold and 486 ms warm, with a 2507 MiB sampled RSS peak. This does
not qualify S1. The full 96-case calibrated report is not available, and prior
ORT evidence does not qualify Tract.

On Linux with Rust/cargo, curl and git:

    python3 scripts/hce-local.py setup verdict
    python3 scripts/hce-local.py calibrate-decision verdict
    python3 scripts/hce-local.py select-decision

Setup builds and verifies but does not start the server. Explicit calibration
runs the same 96 bilingual requests (48 per language, 16 diagnostic and 80
held-out cases, balanced routine/deep). Late, malformed, oversized and failed
responses are recorded as unsuccessful. Kev remains available for explicit
comparison, not automatic substitution. When Verdict is unqualified or RAM
insufficient, bypass S1; no second classifier is automatically substituted.

Automatic qualification requires 95% observed accuracy for each language
in the full suite and held-out split; at least 25% correctly accepted routine
coverage per language in holdout; no high-confidence wrong decisions; confidence
95%; full-suite P50 <=200 ms and P95 <=2 s; measured RAM headroom. The report
must match the suite and declared runtime fingerprint and every row's
recomputed statistics. This curated workload is not a guarantee of real-world
accuracy. Do not tune against held-out cases. S1 is advisory only; the existing
intent, action validation, and S3 verification remain authoritative. If there is
only one eligible model, skip S1 to avoid an extra inference. Managed services
bind numeric loopback ports Qwen 8081, Kev 8091, Verdict 8092.

## Universal Model Gateway

The preferred remote candidate is `deepseek-ai/DeepSeek-V4.1-Flash` through
Hugging Face; the configured adapter is disabled by default. No zero-cost
inference path is established. To prevent accidental billing, construction
and dispatch require both the user-enabled provider and external deliberate
paid-inference opt-in. Host and model are fixed. No token or opt-in has been
configured in the consolidation.

OpenRouter's separate fixed-text diagnostic accepts a named `:free` ID or
`DEM_OPENROUTER_MODEL=auto`, with fresh catalogue, compatible route, local and
remote quota, request-time price ceiling of zero, no redirects, paid plugins,
or paid fallback. It never receives project context. Test it with
`--hce-gateway-selftest` (mock transport) and inspect free candidates with
`--hce-gateway-preview` using a catalogue snapshot.

The project adapter is also disabled by default. It requires user-enabled
`providers.openrouter` and explicit external context-sharing opt-in. Auto mode
requires a bounded ordered allowlist of exact `:free` model IDs; selection is
dynamic by current availability and JSON compatibility, not measured model
quality. The same quota and price guard is reused. Potential secrets are
rejected, requests are bounded, and the returned model, reported zero cost,
stop completion and JSON object must be checked before the planner sees it.
On failure it does not fall back to potentially paid providers. No external
inference was used for testing; the public catalogue and mock transport are
separate evidence.

Automatic HCE planning permits at most two distinct provider attempts: a
definitive availability failure may justify one alternative; incomplete,
invalid or authorization-rejected responses stop for diagnosis. Explicit
single/ensemble modes keep their existing semantics. The local supervisor
removes cloud credentials and opt-in flags from managed child environments.

## ALE: adaptive linguistic engine

`scripts/ale_shadow.py` compares the original and optionally translated inputs
on the exact same 96-case suite, preserving the Spanish request as the only
authority. It skips potentially consequential/structured requests, protects
negations, names, commands and paths, rejects incomplete responses, and
measures extra latency, memory headroom, confidence, errors and abstention.
The adaptive policy only considers auxiliary translation when the original
decision is below threshold. The explicit diagnostic `--observe-over-budget`
records semantic changes on eligible held-out inputs even when translation exceeds
the 200 ms overhead budget, without using those results in the adaptive policy.
The evaluator never auto-activates translation.

`scripts/ale_translate.py` implements a local CPU Marian
Helsinki-NLP/opus-mt-es-en worker using an existing pinned safetensors model
directory (all runtime assets SHA-256 verified), offline flags, bounded generation and numeric loopback. It never
downloads weights or uses a remote provider. The explicit shadow transport
posts only curated benchmark cases to a separate `/translate` service. The
contract is tested with isolated loopback mocks. Standalone real Marian
inference on Linux returned five linguistically correct synthetic translations
(573 ms median warm latency on one CPU, 669 MiB process peak). A separate controlled FP32 vs dynamic INT8 Linear-only experiment on the same CPU and five inputs measured 545 vs 212 ms warm P50, preserving all tested meanings with +13.5% post-inference RAM. INT8 is selectable for explicit experiments, not the default. This does not
establish the 96-case paired routing benefit or meeting the 200 ms budget.
No paired ORT run is allowed. A local diagnostic using the replacement Tract
backend and Marian INT8 attempted all seven Spanish held-out cases eligible
under the conservative gate. Three formed valid pairs: correct labels 2/3
on original and 2/3 on translation, zero correctly accepted routine decisions
at the 95% threshold in both conditions. Three translations were structurally
rejected, one accepted-deep original was not translated. One incorrect
routine case became a high-confidence deep prediction after translation.
This small safe-routine subset demonstrated no accuracy gain; translation
remains disabled. It is not the full 96-case qualification, physical Android
evidence, or proof of broad language accuracy. Only a measured improvement
under matched shape/cache conditions and the full gates can activate ALE.

## Workflow, resources and Studio

`:orquestar-plan ID [límite]` previews the next typed specialist from existing
agenda state. Actual orchestration uses the same eligibility and energy
barrier, preserves existing authorization and stops on unverified work.
`--hce-compare-policy` compares same-fixture evidence without treating retries
or partial results as completed or auto-selecting models. Memory and resource
measurements distinguish unknown values from measured zeros.

Studio's authenticated read-only status reports launcher qualification,
resource reserve, local-only policy and provider configuration. It does not
claim live health or expose tokens and endpoints. The supervisor validates
reports before automatic selection and leaves no model process running after
calibration. Real Android battery/temperature/energy and browser rendering are
not established by Linux CLI and synthetic tests.

Verdict patch source is derived from Apache-2.0-licensed Verdict; its original
license and notice are preserved next to the patch. Tract is Apache-2.0/MIT.
DEM's own license does not replace third-party terms; optional models and
dependencies retain their individual licenses.
