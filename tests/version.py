"""Comprueba la versión pública en el ejecutable, la interfaz y el código editable."""
import os
import re
from pathlib import Path
import subprocess
import sys
import tempfile

from playwright.sync_api import sync_playwright, expect

BIN = Path(os.environ.get("DEM_TEST_BIN", "target/debug/deus-ex-machina")).resolve()
BASE = Path(__file__).resolve().parents[1]
RELEASE = "v" + re.search(r'^version = "([^"]+)"', (BASE / "Cargo.toml").read_text(), re.M)[1]
SUBTITLE = "Deus Ex Machina - Autonomous Cognitive Presence"
LABEL = "DEM " + RELEASE


def test(browser, url, engine):
    for width, height in [(320, 580), (384, 686), (390, 844), (844, 390), (768, 1024), (1440, 900)]:
        page = browser.new_page(viewport={"width": width, "height": height})
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        try:
            page.goto(url)
            expect(page).to_have_title(LABEL + " · Deus Ex Machina")
            kicker = page.locator("#welcome .kicker")
            expect(kicker).to_be_visible()
            expect(kicker).to_have_text(SUBTITLE)
            assert kicker.evaluate("e=>getComputedStyle(e).textTransform==='none' && e.scrollWidth<=e.clientWidth+1 && e.getBoundingClientRect().left>=-1 && e.getBoundingClientRect().right<=innerWidth+1")
            assert page.evaluate("DemRelease.tag(info.version)") == RELEASE
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth + 1")
            page.locator("#settings").click()
            expect(page.locator("#sheetBody")).to_contain_text(LABEL)
            assert not errors, errors
            print("OK", engine, width, LABEL)
        finally:
            page.close()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
        env = {k: v for k, v in os.environ.items() if k in ("PATH", "LD_LIBRARY_PATH", "LANG", "TZ", "TERM")}
        env.update(HOME=tmp, DEM_WORKSPACE=tmp + "/work", XDG_CONFIG_HOME=tmp + "/cfg")
        assert subprocess.check_output([BIN, "--version"], env=env, text=True).strip() == LABEL
        subprocess.run([BIN, "-q", ":source"], env=env, check=True, capture_output=True)
        core = Path(tmp) / "work/projects/dem-core"
        for name in ["Cargo.toml", "Cargo.lock", "studio/index.html", "studio/release.js", "install.sh"]:
            assert (core / name).read_bytes() == (BASE / name).read_bytes(), name
        server = subprocess.Popen([BIN, "--serve", "-w", "0"], env=env, stdout=subprocess.PIPE, text=True)
        try:
            assert server.stdout.readline().startswith(LABEL + "  ·")
            server.stdout.readline()
            url = server.stdout.readline().strip()
            for engine in sys.argv[1:] or ["chromium", "firefox", "webkit"]:
                opts = {}
                if engine == "chromium" and os.getenv("DEM_CHROMIUM"):
                    opts["executable_path"] = os.environ["DEM_CHROMIUM"]
                browser = getattr(pw, engine).launch(**opts)
                try:
                    test(browser, url, engine)
                finally:
                    browser.close()
        finally:
            server.terminate()
            server.wait(timeout=6)
        assert LABEL in subprocess.check_output([BIN, "-q", ":status"], env=env, text=True)
