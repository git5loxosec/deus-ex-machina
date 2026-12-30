# DEM · Deus Ex Machina

<p align="center">
  <img src="docs/media/dem.svg" alt="Deus Ex Machina · Autonomous Cognitive Presence" width="100%">
  <br>
  <a href="https://hits.dwyl.com/git5loxosec/deus-ex-machina"><img src="https://hits.dwyl.com/git5loxosec/deus-ex-machina.svg" alt="Visitas al repositorio"></a>
</p>

[Español](README.md) · **English**

# Autonomous Cognitive Presence

DEM is a project workspace built around a Rust engine, a terminal and Studio, a web interface for Android with Termux and for Linux. It keeps project history, decisions and open tasks in SQLite.

## The idea

A project can outlast hundreds of conversations. If a build fails today, tomorrow's first question should be which check failed and what changed since then. DEM aims to pick up at that point.

* **Presence** means continuity. A project retains its own context across sessions, even when Android stops the process.
* **Cognitive** describes how DEM should connect intent, constraints and evidence. It interprets a request, plans a change, acts, checks the result and records what it learned.
* **Autonomous** means carrying an authorized goal through those steps, recognizing missing information and stopping when the evidence or permissions are insufficient.

**Mission** — Help people complete and verify real work from a phone while keeping control of their files, decisions and tools.

**Vision** — A persistent local workspace that can adapt its interface, tools and reasoning to each project, learn from mistakes and explain its actions.

**Objective** — Let a user reopen a project, recover the last verified state, complete the next authorized step and inspect or undo supported changes. We measure progress through task success, safe recovery, accuracy on unseen examples and latency under load.

## What you can try

Inspect files, plan tasks and run commands with the permissions of the current process. Edit Studio components and restore a previous revision. Index books in the [study library](docs/ESTUDIO.md). Try the experimental [MCP client](docs/MCP.md) with a configured local filesystem server. [External plugins](docs/PLUGINS.md) require configuration and may use the network. Continuous background activity and general self-improvement remain research goals.

## Private Beta 1 · V42

This source snapshot excludes the private runtime package. The [public release](https://github.com/git5loxosec/deus-ex-machina/releases/tag/v2.0.0) is a separate build. For the private build use Android ARM64, matching Termux and Termux:API apps, Python 3.11+, unzip, the termux-api package and about 850 MB free beyond the ZIP. Save the verified package in Downloads. Use a test project and keep the Studio session URL private.

```bash
cd /sdcard/Download && unzip -p DEM42-Beta-Privada-1.zip iniciar.sh | bash
```

Reopen with `bash ~/DEM42/abrir.sh`. Earlier projects are not imported automatically.

On one phone, 51 of 60 responses took under 500 ms. Median latency improved while the 95th percentile worsened. [Test conditions and limitations](docs/V42.md).

[Public installation, Linux build and videos (Spanish)](GUIA-v2.md) · [Architecture](docs/ARQUITECTURA.md) · [Security](SECURITY.md) · [Contributing](CONTRIBUTING.md)

[PolyForm Noncommercial 1.0.0](LICENSE) · [Third-party notices / Avisos de terceros](THIRD_PARTY_NOTICES.txt)
