"""No traffic, no subprocess launch, only check provenance passed to the child."""
import contextlib
import importlib.util
import io
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

scripts = Path(__file__).resolve().parents[1] / "scripts"
sys.path.insert(0, str(scripts))
spec = importlib.util.spec_from_file_location("hce", scripts / "hce-local.py")
hce = importlib.util.module_from_spec(spec)
spec.loader.exec_module(hce)
S1 = "DEM_HCE_STUDIO_S1_PROVENANCE"
S2 = "DEM_HCE_STUDIO_S2_PROVENANCE"

class Provenance(unittest.TestCase):
    def launch(self, model, decision="auto", s1_failure=False):
        inherited = {S1: "qualified_at_launch", S2: "qualified_at_launch"}
        model_proc, dem = Mock(), Mock()
        model_proc.poll.return_value, dem.poll.return_value, dem.returncode = None, 0, 0
        with contextlib.ExitStack() as ctx:
            tmp = ctx.enter_context(tempfile.TemporaryDirectory())
            ctx.enter_context(contextlib.redirect_stderr(io.StringIO()))
            ctx.enter_context(patch.dict(os.environ, inherited, clear=True))
            ctx.enter_context(patch.object(hce, "ROOT", Path(tmp)))
            ctx.enter_context(patch.object(hce, "read_resources", return_value={"ram_mib": 9000}))
            ctx.enter_context(patch.object(hce, "choose_qwen", return_value="qwen"))
            ctx.enter_context(patch.object(hce, "choose_decision", return_value="verdict"))
            ctx.enter_context(patch.object(hce, "start_qwen", return_value=model_proc))
            ctx.enter_context(patch.object(hce, "start_decision", return_value=model_proc,
                                    side_effect=RuntimeError("fixture start failure") if s1_failure else None))
            ctx.enter_context(patch.object(hce, "stop"))
            popen = ctx.enter_context(patch.object(hce.sp, "Popen", return_value=dem))
            self.assertEqual(hce.run(model, ["fixture-dem"], decision=decision), 0)
            return popen.call_args.kwargs["env"]

    def test_inherited_flags_cannot_relabel_manual_run(self):
        env = self.launch("qwen")
        self.assertNotIn(S1, env)
        self.assertNotIn(S2, env)

    def test_auto_s2_and_validated_s1(self):
        env = self.launch("auto", "verdict")
        self.assertEqual(env[S1], "qualified_at_launch")
        self.assertEqual(env[S2], "qualified_at_launch")

    def test_failed_s1_only_qualifies_selected_s2(self):
        env = self.launch("auto", "verdict", s1_failure=True)
        self.assertNotIn(S1, env)
        self.assertNotIn("DEM_S1_ENDPOINT", env)
        self.assertEqual(env[S2], "qualified_at_launch")

    def test_direct_s1_diagnostic_is_not_qualification(self):
        env = self.launch("verdict")
        self.assertIn("DEM_S1_ENDPOINT", env)
        self.assertNotIn(S1, env)
        self.assertNotIn(S2, env)

if __name__ == "__main__":
    unittest.main()
