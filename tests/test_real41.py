"""Exercise the persistent launcher with a Linux build and the official models.
Run python tests/test_real41.py BINARY MODELS in codigo/ with LD_LIBRARY_PATH set.
The browser handoff is a local recording stub. No query, key or link is logged.
"""
import hashlib, os, subprocess, sys, tempfile, unittest
from contextlib import contextmanager
from pathlib import Path
import termux41 as m


def digest(p):
    with p.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


@contextmanager
def studio(root, env):
    p = subprocess.Popen(["bash", str(root / "abrir.sh")], cwd=root, env=env,
                         stdin=subprocess.DEVNULL, stdout=subprocess.PIPE)
    try:
        yield m.Studio(p, 41)
    finally:
        p.terminate()
        try:
            p.wait(8)
        except subprocess.TimeoutExpired:
            p.kill()
            p.wait()
        p.stdout.close()
        assert p.returncode == 0


class Actual(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        d = self.d = Path(tmp.name)
        (d/"dem").symlink_to(executable)
        (d/"models").symlink_to(models)
        lib = Path(os.environ["NX_ORT_LIB"])/"libonnxruntime.so"
        (d/"libonnxruntime.so").symlink_to(lib)
        text = (Path(__file__).resolve().parents[1]/"scripts/abrir41.sh").read_text()
        (d/"abrir.sh").write_text(text.replace("ENGINE_SHA",digest(executable)).replace("ORT_SHA",digest(lib)))
        opener = d/"termux-open-url"
        opener.write_text('#!/bin/sh\ncase "$1" in http://127.0.0.1:*"/#key="*) echo ok >> "$HOME/opened";; *) exit 3;; esac\n')
        opener.chmod(0o700)
        self.env = dict(m.runtime_env(), HOME=str(d), PATH=str(d)+":"+os.environ["PATH"])

    def test_persistence(self):
        with studio(self.d, self.env) as api:
            result = api.query(m.cases[1])
            self.assertTrue(result["ok"])
            self.assertEqual(result["answer_sha256"], m.sha("The house is red."))
            self.assertEqual(api.counters()["inference"]["decoder_direct39b"], 1)
            import time
            limit=time.monotonic()+35
            while api.counters()["prepared40"]<4 and time.monotonic()<limit: time.sleep(.25)
            self.assertEqual(len(api.counters()["loaded"]),5)
        with studio(self.d, self.env) as api:
            rows = api.call("projects/principal/state")["runs"]
            self.assertEqual(len(rows), 1)
            self.assertEqual(m.sha(rows[0]["reply"]), result["answer_sha256"])
            self.assertEqual((self.d/"opened").read_text().splitlines(),["ok","ok"])

    def test_learned_start(self):
        import json,time
        env=dict(self.env,DEM_NX_IDLE40="0")
        profile=self.d/"config/dem/dem41-stages.json"
        for n in range(3):
            with studio(self.d,env) as api:
                self.assertTrue(api.query(m.cases[2])["ok"])
                deadline=time.monotonic()+3
                while time.monotonic()<deadline:
                    if profile.exists() and json.loads(profile.read_text())["first"][2]==n+1:break
                    time.sleep(.05)
                self.assertEqual(json.loads(profile.read_text())["first"][2],n+1)
                self.assertNotIn("científicos",profile.read_text())
        with studio(self.d,env) as api:
            deadline=time.monotonic()+3
            while api.counters()["first41"] is None and time.monotonic()<deadline: time.sleep(.05)
            self.assertEqual(api.counters()["first41"],"e5")
            self.assertTrue(api.query(m.cases[2])["ok"])
            self.assertNotIn("marian",api.counters()["loaded"])
        profile.write_text("broken")
        with studio(self.d,env) as api:
            self.assertTrue(api.query(m.cases[1])["ok"])
            self.assertEqual(api.counters()["first41"],"marian")

    def test_no_panel_on_count(self):
        with studio(self.d,dict(self.env,DEM_NX_IDLE40="0")) as api:
            r=api.query(("cantidad",":comparar El almacén recibió 14 cajas. || El almacén recibió 41 cajas.","No,",""))
            self.assertTrue(r["ok"])
            self.assertNotIn("pair",api.counters()["loaded"])

    def test_no_launch_on_mismatch(self):
        path=self.d/"abrir.sh"
        path.write_text(path.read_text().replace(digest(executable),"0"*64))
        r=subprocess.run(["bash",str(path)],env=self.env,capture_output=True,timeout=10)
        self.assertNotEqual(r.returncode,0)
        self.assertFalse((self.d/"opened").exists())


if __name__ == "__main__":
    executable, models = (Path(x).resolve(strict=True) for x in sys.argv[1:])
    unittest.main(argv=[sys.argv[0]])
