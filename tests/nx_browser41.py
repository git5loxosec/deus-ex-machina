"""Local Android-size viewport using real Rust Studio and local ONNX assets.
python tests/nx_browser41.py /path/to/dem /path/to/models
Optional DEM_CHROMIUM selects the Chromium executable.
"""

from pathlib import Path
import os, subprocess, sys, tempfile
from playwright.sync_api import expect, sync_playwright
import termux41 as lab


def test_ui(exe, models):
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as driver:
        home = Path(tmp)
        (home / "cfg/dem").mkdir(parents=True)
        (home / "cfg/dem/config.toml").write_text("[providers]\n")
        (home / "work").mkdir()
        env = lab.runtime_env()
        env.update(
            HOME=tmp,
            XDG_CONFIG_HOME=str(home / "cfg"),
            DEM_WORKSPACE=str(home / "work"),
            DEM_NX_ASSETS=str(models),
            DEM_LOCAL_ONLY="1",
            DEM_COST_POLICY="local-only",
            DEM_HCE="1",
            DEM_HCE_NX="1",
            TOKENIZERS_PARALLELISM="false",
        )
        browser = driver.chromium.launch(executable_path=os.getenv("DEM_CHROMIUM"))
        proc = subprocess.Popen(
            [str(exe), "--serve", "-w", "0"],
            cwd=tmp,
            env=env,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
        )
        try:
            api = lab.Studio(proc, 41)
            page = browser.new_page(
                viewport={"width": 390, "height": 844}, has_touch=True, reduced_motion="reduce"
            )
            errors = []
            page.on("pageerror", lambda error: errors.append(str(error)))
            chats = []
            page.on(
                "request",
                lambda request: (
                    chats.append(request.post_data_json) if request.url.endswith("/chat") else None
                ),
            )
            page.goto(f"http://127.0.0.1:{api.port}/#key={api.key}&project=principal")
            expect(page.locator("#modelStatus")).to_contain_text("Modo local")
            probes = [
                (lab.cases[1][1], "The house is red."),
                ("Traduce al inglés: La casa es blanca.", "The house is white."),
            ]
            for i, (query, english) in enumerate(probes):
                page.locator("#prompt").fill(query)
                with page.expect_response(lambda r: r.url.endswith("/chat")) as response:
                    page.locator("#send").click()
                result = response.value.json()
                assert result["target"] == "principal" and result["run"]
                if i:
                    assert result["local_result"]["id"] == result["run"]
                expect(page.locator("#history")).to_contain_text(english, timeout=30000)
                print("inline", bool(result.get("local_result")))
            page.reload()
            for _, english in probes:
                expect(page.locator("#history")).to_contain_text(english)
                assert page.locator("#history").inner_text().count(english) == 1
            page.locator('[data-page="memory"]').first.click()
            page.locator("#pin").fill("Primera nota")
            page.locator("#pinForm button").click()
            page.once("dialog",lambda dlg: dlg.accept("Nota corregida"))
            page.locator("#pins").get_by_text("Editar").click(timeout=7000)
            expect(page.locator("#pins")).to_contain_text("Nota corregida")
            page.locator("#searchDays").select_option("7")
            page.locator("#term").fill("casa")
            with page.expect_response(lambda r: "/search?" in r.url and "days=7" in r.url) as evidence:
                page.locator("#findForm button").click()
            hits=evidence.value.json()
            assert len(hits["events"])==2 and not hits["abstain"]
            expect(page.locator("#matches small")).to_have_count(2)
            page.locator("#term").fill("xilófono")
            page.locator("#findForm button").click()
            expect(page.locator("#matches")).to_contain_text("No encontré registros")
            assert not errors, errors
            assert len(chats) == 2 and all(c["wait_local_ms"] == 1200 for c in chats)
            assert len(api.call("projects/principal/state")["runs"]) == 2
            print("PASS two local chats, authenticated delivery, no duplicates after reload")
        finally:
            browser.close()
            proc.terminate()
            proc.wait(10)
            proc.stdout.close()


if __name__ == "__main__":
    test_ui(*(Path(path).resolve() for path in sys.argv[1:]))
