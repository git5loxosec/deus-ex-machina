"""Build the private Termux test bundle from a clean source tree and two binaries.
Usage: python scripts/package39.py BUILD_DIR ORIGINAL_V39_ZIP V39B_EVIDENCE_JSON OUTPUT_ZIP
"""

from pathlib import Path
from hashlib import sha256
from zipfile import ZipFile, ZIP_DEFLATED, ZipInfo
import json
import re
import sys

source = Path(__file__).resolve().parents[1]


def sha(b):
    return sha256(b).hexdigest()


def main():
    build, prior, evidence, out = map(Path, sys.argv[1:])
    entries = {
        "dem": (build / "dem").read_bytes(),
        "eco39": (build / "eco39").read_bytes(),
        "evaluar.py": (source / "tests/termux39.py").read_bytes(),
    }
    results = json.loads(evidence.read_bytes())
    if results["dem_sha256"] != sha(entries["dem"]) or results["eco39_sha256"] != sha(
        entries["eco39"]
    ):
        raise ValueError("Binary/evidence mismatch")
    if (
        sha(prior.read_bytes())
        != "dc82395e38b5e1d12bdcefc2cf2a12ba899494170f82b27f47525cea0a73b2e0"
    ):
        raise ValueError("Unverified reference")
    with ZipFile(prior) as z:
        entries["ref38"] = z.read("ref38")
        if (
            sha(entries["ref38"])
            != "bd2422534e405495b1c7721872feb7f042688370c711e3c3770b0935a19569ce"
            or sha(entries["ref38"]) != results["ref38_sha256"]
            or results["revision"] != 39
        ):
            raise ValueError("Invalid V38 control or revision")
        models = z.read("SHA256SUMS").decode().splitlines()[4:]
        for name in z.namelist():
            if re.fullmatch("avisos/[-a-zA-Z0-9_.]+", name):
                entries[name] = z.read(name)
    if len(models) != 13 or any(
        not re.fullmatch("[a-f0-9]{64}  (libonnxruntime[.]so|models/[-_.a-zA-Z0-9]+)", m)
        for m in models
    ):
        raise ValueError("Asset list")
    opener = (source / "scripts/abrir39b.sh").read_text()
    entries["abrir.sh"] = (opener.replace("ENGINE_SHA", sha(entries["dem"]))
                                  .replace("ORT_SHA", models[0].split()[0])).encode()
    manifest = [
        sha(entries[n]) + "  " + n for n in ["dem", "eco39", "evaluar.py", "ref38", "abrir.sh"]
    ] + models
    entries["SHA256SUMS"] = ("\n".join(manifest) + "\n").encode()
    script = (source / "scripts/termux39.sh").read_text()
    if script.count("MANIFEST_SHA") != 1:
        raise ValueError("Template")
    script = script.replace("MANIFEST_SHA", sha(entries["SHA256SUMS"]))
    script = script.replace("OPENER_SHA", sha(entries["abrir.sh"]))
    entries["probar.sh"] = script.encode()
    entries["iniciar.sh"] = script.replace("set -- --auto", "set -- --studio").encode()
    entries["LEEME.md"] = (source / "docs/V39-Termux.md").read_bytes()
    entries["Informe.html"] = (source / "docs/Informe39b.html").read_bytes()
    entries["pruebas.json"] = evidence.read_bytes()
    entries["codigo/SHA256SUMS.txt"] = (source / "SHA256SUMS.txt").read_bytes()
    for row in entries["codigo/SHA256SUMS.txt"].decode().splitlines():
        digest, name = row.split("  ./", 1)
        path = source / name
        if path.is_symlink() or source not in path.resolve().parents:
            raise ValueError(name)
        content = path.read_bytes()
        if sha(content) != digest:
            raise ValueError(name)
        entries["codigo/" + name] = content
    with ZipFile(out, "x") as z:
        for name, b in entries.items():
            info = ZipInfo(name, date_time=(2026, 12, 29, 0, 0, 0))
            info.create_system = 3
            info.external_attr = (
                0o100755 if name in ["dem", "eco39", "ref38"] or name.endswith(".sh") else 0o100644
            ) << 16
            z.writestr(info, b, compress_type=ZIP_DEFLATED, compresslevel=7)
    with ZipFile(out) as z:
        if z.testzip() is not None:
            raise ValueError("ZIP verification failed")
    print(sha(out.read_bytes()), out.name)


if __name__ == "__main__":
    main()
