from playwright.sync_api import sync_playwright
from pathlib import Path
import subprocess
import os
import tempfile
import re

temporary = tempfile.TemporaryDirectory()
home = Path(temporary.name)
tools = home / ".local/share/dem-tools"
tools.parent.mkdir(parents=True)
tools.symlink_to(Path("extras").resolve())
binary = str(
    Path(os.environ.get("DEM_TEST_BIN", "target/debug/deus-ex-machina")).resolve()
)
env = dict(
    os.environ,
    HOME=str(home),
    DEM_WORKSPACE=str(home / "work"),
    XDG_CONFIG_HOME=str(home / "cfg"),
)


def cli(command):
    return subprocess.check_output(
        [binary, "--project", "principal", "-q", command],
        env=env,
        text=True,
        timeout=65,
    )


folder = home / "work/projects/principal"
proposal = cli(
    ':mcp blender export_glb {"name":"modelo","objects":[{"shape":"torus","color":"#32AFF2"},{"shape":"cube","position":[1,2,3]}]}'
)
assert not (folder / "modelo.glb").exists()
ticket = re.search(r":approve ([a-f0-9]+)", proposal).group(1)
assert "exit=0" in cli(":approve " + ticket)
model = folder / "modelo.glb"
original = model.read_bytes()
assert original[:4] == b"glTF"
for tool, args in [
    ("export_glb", '{"name":"modelo","objects":[{"shape":"cone"}]}'),
    ("export_glb", '{"name":"../outside","objects":[{"shape":"cube"}]}'),
    ("unlisted", "{}"),
]:
    rejected = subprocess.run(
        ["node", str(tools / "client.mjs"), "blender", tool, args],
        cwd=folder,
        env=env,
        capture_output=True,
        timeout=60,
    )
    assert rejected.returncode != 0
    assert model.read_bytes() == original
    assert not (folder.parent / "outside.glb").exists()
proc = subprocess.Popen(
    [binary, "--serve", "-w", "0"], env=env, stdout=subprocess.PIPE, text=True
)
try:
    for i in range(3):
        url = proc.stdout.readline().strip()
    (folder / "index.html").write_text("""<!doctype html><html><head>
 <script type="importmap">{"imports":{"three":"./_dem/three.js"}}</script>
 <script src="./_dem/phaser.js"></script></head><body>
 <script>
 new Phaser.Game({type:Phaser.CANVAS,width:128,height:128,audio:{noAudio:true},scene:{create(){this.add.rectangle(64,64,40,40,0x00ff00)},update(){if(this.game.canvas.getContext('2d').getImageData(64,64,1,1).data[1]===255)document.body.dataset.phaser="ok"}}})
 </script>
 <script type="module">
 import * as THREE from "three";
 import {GLTFLoader} from "./_dem/loaders/GLTFLoader.js";
 const model=await new GLTFLoader().loadAsync("./modelo.glb");
 let count=0;
 model.scene.traverse(n=>{if(n.isMesh) count++});
 document.body.dataset.meshes=count;
 const renderer=new THREE.WebGLRenderer();
 renderer.setSize(128,128);
 document.body.append(renderer.domElement);
 const camera=new THREE.PerspectiveCamera(50,1,0.1,100);
 camera.position.z=7;
 model.scene.add(new THREE.AmbientLight(0xffffff,3));
 renderer.render(model.scene,camera);
 document.body.dataset.draws=renderer.info.render.calls;
 </script></body></html>""")
    with sync_playwright() as pw:
        b = pw.chromium.launch(
            executable_path=os.getenv("DEM_CHROMIUM"),
            args=[
                "--use-gl=angle",
                "--use-angle=swiftshader",
                "--enable-unsafe-swiftshader",
            ],
        )
        p = b.new_page(viewport=dict(width=390, height=844))
        p.on("pageerror", lambda e: print(str(e)[:160]))
        p.on("console", lambda m: print(m.text[:180]) if m.type == "error" else None)
        p.goto(url)
        p.locator("[data-page=preview]").click(timeout=8000)
        f = p.frame_locator("#frame")
        f.locator('body[data-phaser=ok][data-meshes="2"][data-draws="2"]').wait_for(
            timeout=12000
        )
        url = p.locator("#frame").get_attribute("src").split("?")[0]
        base = p.url.split("/#")[0].rstrip("/")
        assert p.request.get(base + url + "_dem/client.mjs").status == 404
        assert p.request.get(base + url + "_dem/servers.json").status == 404
        print("Phaser pixel OK / meshes 2 / WebGL draws 2")
        b.close()
finally:
    proc.terminate()
    proc.wait(timeout=10)
    temporary.cleanup()
