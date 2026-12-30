#!/data/data/com.termux/files/usr/bin/bash
# Local Studio instance with a persistent workspace, separate from older releases.
set -euo pipefail
umask 077
cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
here=$PWD
if command -v flock >/dev/null; then
    exec 9>"$here/.studio.lock"
    flock -n 9 || { echo 'Studio ya está abierto. Usa el enlace de la sesión activa.' >&2; exit 2; }
fi
if [[ "${1-}" == --check ]]; then sha256sum -c SHA256SUMS; exit; fi
[[ $# == 0 ]] || { echo 'Ejecuta sin opciones o con --check.' >&2; exit 2; }
printf '%s\n' 'ENGINE_SHA  dem' 'ORT_SHA  libonnxruntime.so' | sha256sum -c --quiet - || exit 2
export XDG_CONFIG_HOME="$here/config" DEM_WORKSPACE="$here/datos" DEM_NX_ASSETS="$here/models"
export DEM_LOCAL_ONLY=1 DEM_COST_POLICY=local-only DEM_HCE=1 DEM_HCE_NX=1
export DEM_NX_AFFINITY=1 DEM_NX_THERMAL=1 DEM_NX_PREFLIGHT=1
export DEM_NX_IDLE40="${DEM_NX_IDLE40:-1}"
export DEM_NX_PROFILE41="$here/config/dem/dem41-stages.json"
export DEM_NX_LANGUAGE_START=1 DEM_NX_REUSE=1 DEM_NX_WAKE=0 TOKENIZERS_PARALLELISM=false
unset DEM_NX_SERIAL DEM_NX_V39_ONNX DEM_NX_V35_REFERENCE DEM_NX_V36_REFERENCE DEM_NX_V39_SERIAL_PANEL
unset HF_TOKEN OPENROUTER_API_KEY GEMINI_API_KEY DEEPSEEK_API_KEY MIMO_API_KEY OPENAI_API_KEY
mkdir -p "$XDG_CONFIG_HOME/dem" "$DEM_WORKSPACE"
if [[ ! -e $XDG_CONFIG_HOME/dem/config.toml ]]; then
    (set -C; printf '[providers]\n' >"$XDG_CONFIG_HOME/dem/config.toml")
fi
echo 'DEM V41 · Studio local. Para cerrar usa Ctrl+C en esta sesión.'
printf 'Proyectos en %s\n' "$DEM_WORKSPACE"
exec "$here/dem" --serve --open -w 0
