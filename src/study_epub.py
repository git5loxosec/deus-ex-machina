"""Lector EPUB aislado. Solo se leen en memoria las secciones del índice de lectura."""
import io
import posixpath
import sys
import zipfile
from html.parser import HTMLParser
from urllib.parse import unquote, urlsplit
from xml.etree import ElementTree

class Reader(HTMLParser):
    def __init__(self):
        super().__init__()
        self.hide = 0

    def handle_starttag(self, tag, attrs):
        if tag in ("head", "script", "style", "svg"):
            self.hide += 1
        if not self.hide and tag in ("p", "div", "li", "br", "section", "pre", "h1", "h2", "h3"):
            sys.stdout.buffer.write(b"\n")

    def handle_endtag(self, tag):
        if tag in ("head", "script", "style", "svg"):
            self.hide = max(0, self.hide - 1)

    def handle_data(self, data):
        if not self.hide:
            sys.stdout.buffer.write(data.replace("\f", " ").encode("utf-8"))

with zipfile.ZipFile(io.BytesIO(sys.stdin.buffer.read())) as book:
    if len(book.infolist()) > 16000:
        raise ValueError("EPUB grande")
    budget = 48 * 1024 * 1024

    def get(path, maximum):
        global budget
        size = book.getinfo(path).file_size
        if size > min(budget, maximum) or path.startswith(("/", "../")):
            raise ValueError("Entrada no válida")
        budget -= size
        return book.read(path)

    def xml(path):
        data = get(path, 2 * 1024 * 1024)
        if b"<!ENTITY" in data.upper():
            raise ValueError("Entidades externas")
        return ElementTree.fromstring(data)

    opf = xml("META-INF/container.xml").find(".//{*}rootfile").attrib["full-path"]
    package = xml(opf)
    manifest = {item.get("id"): item for item in package.findall(".//{*}manifest/{*}item")}
    for ref in package.findall(".//{*}spine/{*}itemref"):
        item = manifest[ref.attrib["idref"]]
        url = urlsplit(item.attrib["href"])
        if url.scheme or url.netloc or item.get("media-type") not in ("application/xhtml+xml", "text/html"):
            raise ValueError("Sección no compatible")
        path = posixpath.normpath(posixpath.join(posixpath.dirname(opf), unquote(url.path)))
        page = Reader()
        page.feed(get(path, 6 * 1024 * 1024).decode("utf-8-sig"))
        page.close()
        sys.stdout.buffer.write(b"\f")
