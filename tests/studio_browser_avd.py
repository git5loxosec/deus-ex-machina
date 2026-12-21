"""Drive Chrome in the AVD against the DEM server running in that same AVD."""
from pathlib import Path
import os
import subprocess
import sys
import threading
from http.server import ThreadingHTTPServer
import defense_recovery_avd as device
from avd_theme_fixture import ThemeFixture, THEME_PROMPT


def run(binary, vocab):
    assert device.shell("getprop", "ro.kernel.qemu") == "1"
    assert device.shell("pm", "path", "com.android.chrome").startswith("package:")
    work = device.remote
    file = "dem-avd-exportacion.txt"
    expected = "DEM exportacion Android: codigo FRESNO-519"
    device.shell("mkdir", "-p", f"{work}/cfg/dem")
    with ThreadingHTTPServer(("127.0.0.1", 0), ThemeFixture) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        port = server.server_port
        device.adb("reverse", f"tcp:{port}", f"tcp:{port}")
        try:
            device.adb("push", str(binary), f"{work}/dem")
            device.adb("push", str(vocab), f"{work}/dem-idioma.dmv")
            device.shell("chmod", "700", f"{work}/dem")
            config = f'[providers.local]\nenabled=true\nmodel="prueba"\nendpoint="http://127.0.0.1:{port}"\n'
            device.shell("sh", "-c", "printf %s " + device.shlex.quote(config) + f" > {work}/cfg/dem/config.toml")
            device.cli(":status")
            device.shell("sh", "-c", "printf %s " + device.shlex.quote(expected)
                         + f" > {device.projects}/principal/{file}")
            # Isolated emulator and unique marker, with an empty Download destination.
            device.shell("rm", "-f", f"/sdcard/Download/{file}")
            with device.studio() as (_, key, host):
                env = dict(os.environ, DEM_STUDIO_URL=f"http://{host}/#key={key}&project=principal",
                           DEM_FIXTURE_NAME=file, DEM_FIXTURE_CONTENT=expected, DEM_THEME_PROMPT=THEME_PROMPT)
                subprocess.run(["node", "tests/browser_avd.cjs"], env=env, check=True, timeout=160)
        finally:
            device.adb("reverse", "--remove", f"tcp:{port}")
            device.shell("rm", "-rf", work)
            server.shutdown()


if __name__ == "__main__":
    run(*(Path(arg).resolve() for arg in sys.argv[1:]))
