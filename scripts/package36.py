"""Build the private Termux test bundle from a clean source tree and two binaries.
Usage: python scripts/package36.py BUILD_DIR V35_ZIP V36_EVIDENCE_JSON OUTPUT_ZIP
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
        "eco36": (build / "eco36").read_bytes(),
        "evaluar.py": (source / "tests/termux36.py").read_bytes(),
    }
    results = json.loads(evidence.read_bytes())
    if results["dem_sha256"] != sha(entries["dem"]) or results["eco36_sha256"] != sha(entries["eco36"]):
        raise ValueError("Binary/evidence mismatch")
    if sha(prior.read_bytes()) != "4c36c8454919ef68c97c1f9875c6cffe1c542caadfd980765ac7b26052f8842a":
        raise ValueError("Unverified reference")
    with ZipFile(prior) as z:
        entries["ref35"] = z.read("dem")
        if (
            sha(entries["ref35"]) != "5d405168def678cb6074d980325f8a991475d2883a230618a3e725d597c8e37e"
            or sha(entries["ref35"]) != results["ref35_sha256"]
            or results["revision"] != 36
        ):
            raise ValueError("Invalid V35 control or revision")
        models = z.read("SHA256SUMS").decode().splitlines()[3:]
        for name in z.namelist():
            if re.fullmatch("avisos/[-a-zA-Z0-9_.]+", name):
                entries[name] = z.read(name)
    if len(models) != 13 or any(
        not re.fullmatch("[a-f0-9]{64}  (libonnxruntime[.]so|models/[-_.a-zA-Z0-9]+)", m) for m in models
    ):
        raise ValueError("Asset list")
    manifest = [sha(entries[n]) + "  " + n for n in ["dem", "eco36", "evaluar.py", "ref35"]] + models
    entries["SHA256SUMS"] = ("\n".join(manifest) + "\n").encode()
    script = (source / "scripts/termux36.sh").read_text()
    if script.count("MANIFEST_SHA") != 1:
        raise ValueError("Template")
    entries["probar.sh"] = script.replace("MANIFEST_SHA", sha(entries["SHA256SUMS"])).encode()
    entries["LEEME.md"] = (source / "docs/V36-Termux.md").read_bytes()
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
                0o100755 if name in ["dem", "eco36", "ref35"] or name.endswith(".sh") else 0o100644
            ) << 16
            z.writestr(info, b, compress_type=ZIP_DEFLATED, compresslevel=7)
    with ZipFile(out) as z:
        if z.testzip() is not None:
            raise ValueError("ZIP verification failed")
    print(sha(out.read_bytes()), out.name)


if __name__ == "__main__":
    main()
