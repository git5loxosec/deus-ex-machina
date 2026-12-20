"""Comprobación de lectura en Termux o Linux con documentos generados para la prueba."""
import argparse
import io
import os
import shutil
import socket
import subprocess
import tempfile
import zipfile
from pathlib import Path


def pdf(lines):
    out = bytearray(b"%PDF-1.4\n")
    refs = " ".join(f"{4+2*i} 0 R" for i in range(len(lines)))
    obj = ["<< /Type /Catalog /Pages 2 0 R >>",
           f"<< /Type /Pages /Count {len(lines)} /Kids [{refs}] >>",
           "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"]
    for i, line in enumerate(lines):
        obj.append("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 760 800] /Resources "
                   "<< /Font << /F1 3 0 R >> >> /Contents %d 0 R >>" % (5 + i * 2))
        body = "BT /F1 12 Tf 52 650 Td (" + line + ") Tj ET\n"
        obj.append(f"<< /Length {len(body)} >>\nstream\n{body}endstream")
    offsets = []
    for i, s in enumerate(obj, 1):
        offsets.append(len(out))
        out += f"{i} 0 obj\n{s}\nendobj\n".encode()
    start = len(out)
    out += f"xref\n0 {len(obj)+1}\n0000000000 65535 f \n".encode()
    for offset in offsets:
        out += f"{offset:010d} 00000 n \n".encode()
    out += f"trailer\n<< /Size {len(obj)+1} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n".encode()
    return bytes(out)


def epub():
    data = io.BytesIO()
    with zipfile.ZipFile(data, "w") as z:
        z.writestr("mimetype", "application/epub+zip")
        z.writestr("META-INF/container.xml", '<container><rootfile full-path="OEBPS/pack.opf"/></container>')
        z.writestr("OEBPS/pack.opf", '<package><manifest><item id="a" href="a.xhtml" media-type="application/xhtml+xml"/>'
                   '<item id="b" href="b.xhtml" media-type="application/xhtml+xml"/></manifest>'
                   '<spine><itemref idref="b"/><itemref idref="a"/></spine></package>')
        z.writestr("OEBPS/a.xhtml", '<p>Fototropismo en botánica.</p><script>oculto123</script>')
        z.writestr("OEBPS/b.xhtml", '<p>Prólogo.</p>')
    return data.getvalue()



def check(condition, label):
    if not condition:
        raise RuntimeError("Revisa esta prueba · " + label)
    print("OK · " + label)


def run(dem):
    target = shutil.which(dem)
    if not target:
        raise SystemExit("No encuentro dem. Usa python lecturas.py --dem RUTA_DEL_EJECUTABLE")
    target = str(Path(target).resolve())
    with tempfile.TemporaryDirectory(prefix="dem-lectura-") as tmp:
        env = {k: v for k,v in os.environ.items() if k in ("PATH","TMPDIR","LD_LIBRARY_PATH","PREFIX","LANG")}
        env.update(HOME=tmp, DEM_WORKSPACE=tmp + "/work", XDG_CONFIG_HOME=tmp + "/cfg")

        def ask(q, extra=None):
            p = subprocess.run([target, "-q", q], env=env if extra is None else {**env, **extra}, cwd=tmp, text=True, capture_output=True, timeout=110)
            if p.returncode:
                raise RuntimeError(p.stderr[:250] or p.stdout[:250])
            return p.stdout

        folder = Path(tmp)/"Libros de prueba"
        folder.mkdir()
        txt = folder/"Astronomía.txt"
        txt.write_text("La paralaje permite estimar distancias.", encoding="utf-8")
        ask(":biblioteca oficial no")
        check("1 nuevos" in ask(":biblioteca vincular " + str(folder)), "Vincular una carpeta")
        check("1 sin duplicar" in ask(":biblioteca sincronizar"), "Evitar duplicados al reiniciar")
        check("Astronomía.txt" in ask(":investigar paralaje"), "Recuperar el título")
        natural = ask("Quiero saber qué dice mi biblioteca sobre paralaje, sin conexión.")
        check("Astronomía.txt" in natural and "Sin conexión:" in natural, "Lectura natural con citas y sin conexión")
        check("Sin evidencia" in ask(":investigar fototropismo"), "Registrar una pregunta pendiente")
        (folder/"Biología.epub").write_bytes(epub())
        check("1 nuevos" in ask(":biblioteca sincronizar"), "Encontrar un libro nuevo")
        check("sección 2" in ask(":investigar fototropismo"), "Seguir el orden de lectura del EPUB")
        if shutil.which("pdftotext"):
            file = folder/"Rust.pdf"
            file.write_bytes(pdf(["Introduction","Borrowing lets the caller read a value."]))
            check("2 páginas" in ask(":estudiar " + str(file)), "Extraer un PDF")
            answer = ask(":investigar préstamos en Rust")
            check("pág. 2" in answer and "Borrowing" in answer, "Buscar en otro idioma y citar la página")
            check("pendiente" in answer, "Distinguir una referencia local de una revisión en línea")
            ask(":biblioteca oficial si")
            with socket.socket() as probe:
                probe.bind(("127.0.0.1",0))
                probe.listen()
                proxy = f"http://127.0.0.1:{probe.getsockname()[1]}"
                extra = {"HTTPS_PROXY":proxy, "HTTP_PROXY":proxy, "ALL_PROXY":proxy, "NO_PROXY":""}
                answer = ask(":explicar préstamos en Rust, sin conexión.", extra)
                check("Sin conexión:" in answer and "pág. 2" in answer, "Consulta y citas sin internet")
                probe.setblocking(False)
                try:
                    connection, _ = probe.accept()
                except BlockingIOError:
                    pass
                else:
                    connection.close()
                    raise AssertionError("La consulta sin conexión intentó acudir a la red")
            check("consulta oficial activa" in ask(":biblioteca"), "Conservar la preferencia oficial")
            ask(":biblioteca oficial no")
        else:
            print("PENDIENTE · Faltan tres pruebas PDF. Instala Poppler en Termux con pkg install poppler.")
        ask(":clear CONFIRMAR")
        check(txt.is_file() and "Sin evidencia" in ask(":investigar paralaje"), "Vaciar solo el índice de prueba")


if __name__ == "__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dem",default="dem")
    run(parser.parse_args().dem)
