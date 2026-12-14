"""Crea un vocabulario de búsqueda local. Sin dependencias ni código descargado."""
from pathlib import Path
import hashlib
import json
import math
import mmap
import os
import re
import struct
import subprocess
import sys
import tempfile

REVISION = "57905b1b19d30ca7eebf9b58635f89e8580a4f18"
BASE = f"https://huggingface.co/minishlab/potion-multilingual-128M/resolve/{REVISION}/"
SHA = {
    "tokenizer.json": "19f1909063da3cfe3bd83a782381f040dccea475f4816de11116444a73e1b6a1",
    "model.safetensors": "14b5eb39cb4ce5666da8ad1f3dc6be4346e9b2d601c073302fa0a31bf7943397",
}
FOLD = str.maketrans("áéíóúüñ", "aeiouun")
WORD = re.compile("[a-z]{3,31}")


def source(folder, name):
    f = folder / name
    if not f.exists():
        subprocess.run(["curl", "-fsSL", "--proto", "=https", "--proto-redir", "=https",
                        "--max-time", "300", "--retry", "2", "--max-filesize", "530000000",
                        BASE+name, "-o", str(f)], check=True)
    with f.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    if digest != SHA[name]:
        raise ValueError(f"Fuente distinta a la versión verificada de {name}")
    return f


def vocabulary(tokenizer):
    model = tokenizer["model"]
    vocab = model["vocab"]
    pairs = list(vocab.items()) if isinstance(vocab, dict) else [(v[0], i) for i, v in enumerate(vocab)]
    pairs += [(v["content"], v["id"]) for v in tokenizer.get("added_tokens", []) if not v.get("special")]
    print("Tokenizador", model["type"], "entradas", len(pairs), flush=True)
    chosen = {}
    has_marker = any(token.startswith("▁") or token.startswith("Ġ") for token, _ in pairs)
    for token, i in pairs:
        if token.startswith("##"):
            continue
        start = token.startswith(("▁", "Ġ"))
        word = token[1:] if start else token
        folded = word.lower().translate(FOLD)
        if not WORD.fullmatch(folded):
            continue
        # Preferir palabras completas y formas en minúscula. No mezclar nombres con código.
        order = (int(has_marker and not start), int(not word.islower()), i)
        if folded not in chosen or order < chosen[folded]:
            chosen[folded] = order
    return {w: v[2] for w, v in chosen.items()}


def quantize(values):
    # Escala por palabra. Al consultar se normaliza cada vector de 256 componentes.
    peak = max(map(abs, values))
    if not peak or not math.isfinite(peak):
        raise ValueError("Fila de vectores vacía o inválida")
    scale = 7.0 / peak
    v = [8 + round(x * scale) for x in values]
    return bytes(a | b << 4 for a, b in zip(v[::2], v[1::2]))


def generate(folder, dest):
    words = vocabulary(json.loads(source(folder, "tokenizer.json").read_bytes()))
    if not 15000 <= len(words) <= 250000:
        raise ValueError(f"Tamaño de vocabulario inesperado: {len(words)}")
    print("Vocabulario reducido", len(words), flush=True)
    with source(folder, "model.safetensors").open("rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        n = struct.unpack_from("<Q", data)[0]
        if n > 1_000_000:
            raise ValueError("Encabezado inesperado")
        header = json.loads(data[8:n+8])
        rows = [t for t in header.values() if t.get("dtype") == "F32" and t.get("shape", [])[1:] == [256]]
        if len(rows) != 1:
            raise ValueError(f"Matriz desconocida: {list(header)}")
        t = rows[0]
        offset, end = t["data_offsets"]
        count = t["shape"][0]
        if count <= max(words.values()) or end-offset != count*1024 or end+n+8 > len(data):
            raise ValueError(f"Índices fuera de la matriz de {count} filas")
        dest.parent.mkdir(parents=True, exist_ok=True)
        tmp = dest.with_suffix(".tmp")
        with tmp.open("wb") as out:
            out.write(struct.pack("<8sII", b"DEMVEC01", len(words), 256))
            for word, i in sorted(words.items()):
                vec = struct.unpack_from("<256f", data, offset+n+8+i*1024)
                out.write(word.encode("ascii").ljust(32, b"\0")+quantize(vec))
        os.replace(tmp, dest)
    print("SHA256", hashlib.sha256(dest.read_bytes()).hexdigest(), dest.stat().st_size)


if __name__ == "__main__":
    dest = Path(sys.argv[1]) if len(sys.argv)>1 else Path("bin/dem-idioma.dmv")
    with tempfile.TemporaryDirectory() as folder:
        generate(Path(folder), dest)
