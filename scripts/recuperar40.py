"""From a fully extracted V41 archive, reconstruct the original V40 for host A/B tests."""
from pathlib import Path
from hashlib import sha256
import sys

def recover(target):
    src=Path(__file__).resolve().parents[1]
    prior=src.parent / "referencia40"
    manifest=(prior/"SHA256SUMS.txt").read_bytes()
    checked=[]
    for row in manifest.decode("utf8").splitlines():
        digest, name=row.split("  ",1)
        path=Path(name)
        if ".." in path.parts or path.is_absolute() or not path.parts:
            raise ValueError("Ruta no válida")
        candidate=prior/path
        if not candidate.is_file():
            candidate=src/path
        data=candidate.read_bytes()
        if sha256(data).hexdigest()!=digest:
            raise ValueError("Contenido distinto en "+name)
        checked.append((path,data))
    target.mkdir(parents=True,exist_ok=False)
    for name,data in checked:
        path=target/name
        path.parent.mkdir(exist_ok=True,parents=True)
        with path.open("xb") as out:
            out.write(data)
        if name.suffix==".sh":
            path.chmod(0o755)
    (target/"SHA256SUMS.txt").write_bytes(manifest)
    print("Fuentes V40 recuperadas y verificadas",len(checked))

if __name__=="__main__":
    if len(sys.argv)!=2:
        raise SystemExit("python3 codigo/scripts/recuperar40.py NUEVA_CARPETA")
    recover(Path(sys.argv[1]))
