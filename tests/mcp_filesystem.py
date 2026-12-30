"""Exercise DEM against the installed reference MCP filesystem server."""
import json
import os
from pathlib import Path
import secrets
import subprocess
import tempfile

binary = Path(os.getenv("DEM_TEST_BIN", "target/debug/deus-ex-machina")).resolve()

with tempfile.TemporaryDirectory() as space:
    temp = Path(space)
    env = {
        "LD_LIBRARY_PATH": os.getenv("LD_LIBRARY_PATH",""),
        "PATH": os.environ["PATH"],
        "HOME": space,
        "XDG_CONFIG_HOME": str(temp / "cfg"),
        "DEM_WORKSPACE": str(temp / "work"),
        "DEM_MCP_NODE": os.environ["DEM_MCP_NODE"],
        "DEM_MCP_FILESYSTEM": os.environ["DEM_MCP_FILESYSTEM"],
    }

    def command(text, success=True, options=env):
        result = subprocess.run(
            [binary, "-q", text], env=options, text=True, capture_output=True, timeout=20
        )
        assert (result.returncode == 0) == success, result.stderr
        return result.stdout

    command(":defensa")
    root = temp / "work/projects/principal/mcp-docs"
    root.mkdir()
    token = secrets.token_hex(12)
    doc = root / "manual de prueba.md"
    doc.write_text(f"# Manual sintético\nIdentificador: {token}\n", encoding="utf-8")

    assert json.loads(command(":mcp herramientas")) == {
        "tools": ["read_text_file"],
        "transport": "stdio",
    }
    receipt = json.loads(command(":mcp leer manual de prueba.md"))
    assert receipt["tool"] == "read_text_file"
    assert Path(receipt["source"]) == doc.resolve()
    assert receipt["text"] == doc.read_text()
    (root/"otra.txt").write_text("segundo")
    batch=json.loads(command(':mcp lote ["manual de prueba.md","otra.txt"]'))
    assert batch["verified"] and [r["text"] for r in batch["documents"]]==[doc.read_text(),"segundo"]
    command(":mcp lote "+json.dumps(["otra.txt"]*5), success=False)
    command(":mcp leer ausente.md", success=False)
    command(":mcp escribir manual de prueba.md", success=False)

    for name, data in [
        ("grande.txt", b"a" * (16 * 1024 + 1)),
        ("binario.md", b"\xff"),
        ("otro.json", b"{}"),
    ]:
        (root / name).write_bytes(data)
        command(f":mcp leer {name}", success=False)
    limit = "á" * 8192
    (root / "limite.txt").write_text(limit, encoding="utf-8")
    assert json.loads(command(":mcp leer limite.txt"))["text"] == limit

    outside = temp / "fuera.md"
    outside.write_text("fuera del proyecto")
    command(f":mcp leer {outside}", success=False)
    command(":mcp leer ../../../../fuera.md", success=False)
    (root / "enlace.md").symlink_to(outside)
    command(":mcp leer enlace.md", success=False)
    offline = temp / "offline.cjs"
    offline.write_text("process.exit(1);", encoding="utf-8")
    command(
        ":mcp herramientas", success=False,
        options={**env, "DEM_MCP_FILESYSTEM": str(offline)},
    )
    assert json.loads(command(":mcp leer manual de prueba.md")) == receipt
    assert receipt["text"] == doc.read_text()
    print("OK MCP stdio · servidor de referencia · descubrimiento, lectura, aislamiento y reanudación")
