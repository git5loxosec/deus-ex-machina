import importlib.util
import sys
import tempfile
import json
import unittest
from unittest.mock import patch
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1]/"scripts"))
spec = importlib.util.spec_from_file_location("hce_local", Path(__file__).resolve().parents[1]/"scripts/hce-local.py")
h = importlib.util.module_from_spec(spec)
spec.loader.exec_module(h)

spec = importlib.util.spec_from_file_location("bench_hce", Path(__file__).resolve().parents[1]/"scripts/bench-hce.py")
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)

def qwen_fixture(alias, latency=10, correct=16):
    return {"model":"llama.cpp · "+alias,"samples":len(bench.CASES),"accuracy":correct/len(bench.CASES),
            "p50_ms":latency,"p95_ms":latency,"cases":[{"expected":expected,"correct":i<correct,
            "case_sha256":bench.case_digest(prompt,expected),"elapsed_ms":latency,
            "answer":expected if i<correct else "incorrect","actions_empty":True}
            for i,(prompt,expected) in enumerate(bench.CASES)]}

class Profiles(unittest.TestCase):
    def resources(self, ram=4096, battery=80, temperature=33, charging=False):
        return dict(ram_mib=ram,battery_pct=battery,temperature_c=temperature,battery_charging=charging)
    def test_critical(self):
        for r in (self.resources(ram=400),self.resources(battery=7),self.resources(temperature=45)):
            self.assertEqual(h.profile(r)[0],"paused")
    def test_eco(self):
        for r in (self.resources(ram=None),self.resources(ram=2000),self.resources(battery=20),self.resources(temperature=41)):
            self.assertEqual(h.profile(r),("eco",min(2,h.cpu_budget()),1024))
    def test_charging(self):
        self.assertEqual(h.profile(self.resources(battery=7, charging=True))[0],"normal")
    def test_offline_flags(self):
        for flag in ("HF_HUB_OFFLINE","TRANSFORMERS_OFFLINE","HF_DATASETS_OFFLINE","UV_OFFLINE"):
            self.assertEqual(h.kev_env(True)[flag],"1")
    def test_managed_local_drops_cloud_credentials(self):
        with patch.dict(h.os.environ,{key:"synthetic sentinel" for key in h.PROVIDER_SECRETS}):
            self.assertTrue(set(h.PROVIDER_SECRETS).isdisjoint(h.local_runtime_env()))
            self.assertTrue(set(h.PROVIDER_SECRETS).isdisjoint(h.kev_env(True)))
    def test_ram_budgets(self):
        self.assertEqual(h.MIN_RAM, {"qwen":2500,"qwen3":3200,"qwen4":5500})
    def test_distinct_decision_ports(self):
        self.assertEqual(len({h.QPORT,h.KPORT,h.VPORT}),3)
    def test_decision_selection_and_safety(self):
        from s1_calibration import suite, make_report
        def report(engine, *, routine=True, wrong=False, latency=50, rss=1800):
            rows = []
            for i, (ident,lang,split,_,expected) in enumerate(suite()):
                choice = ("routine" if expected=="deep" else "deep") if wrong and i==7 else expected
                prob = .99 if routine or choice=="deep" else .7
                rows.append(dict(case_id=ident,language=lang,split=split,expected=expected,
                                 status="ok",choice=choice,probabilities={choice:prob,
                                 ("deep" if choice=="routine" else "routine"):1-prob},ms=latency))
            return {**make_report(engine,rows,True),"peak_rss_mib":rss,
                    "runtime_sha256":h.decision_runtime_signature(engine)}
        fast = report("verdict")
        slow = report("kev",latency=900,rss=5500)
        with patch.object(h,"read_decision_report",side_effect=lambda e: fast if e=="verdict" else slow):
            self.assertEqual(h.choose_decision(9000,False),"verdict")
            self.assertIsNone(h.choose_decision(2000,False))
        with patch.object(h,"read_decision_report",side_effect=lambda e: None if e=="verdict" else slow):
            self.assertIsNone(h.choose_decision(9000,False))  # Kev never displaces preferred S1
        for invalid in (report("verdict",routine=False),report("verdict",wrong=True),
                        {**fast,"version":2}, {**fast,"all":{**fast["all"],"p95_ms":2001}}):
            self.assertFalse(h.decision_report_ok(invalid,"verdict"))
        self.assertTrue(h.decision_report_ok(fast,"verdict"))

    def test_verdict_tract_guard(self):
        with tempfile.TemporaryDirectory() as d, patch.object(h,"ROOT",Path(d)):
            # Existing ORT binary/marker is never accepted.
            old=h.ROOT/"verdict/bin/verdict"
            old.parent.mkdir(parents=True)
            old.write_bytes(b"old binary")
            self.assertFalse(h.verdict_private_binary())
            with patch.object(h,"launch") as launch:
                with self.assertRaises(RuntimeError):h.start_decision("verdict")
                launch.assert_not_called()
            binary=h.ROOT/"verdict-tract/bin/verdict"
            binary.parent.mkdir(parents=True)
            binary.write_bytes(b"local synthetic binary")
            marker=binary.with_suffix(".tract-policy")
            marker.write_text(h.VERDICT_TRACT_POLICY+" "+h.VERDICT_TRACT_PATCH_SHA+" "+h.sha(binary))
            self.assertTrue(h.verdict_private_binary())
            binary.write_bytes(b"changed")
            self.assertFalse(h.verdict_private_binary())
            self.assertEqual(h.sha(Path(h.__file__).with_name("verdict-tract.patch")),h.VERDICT_TRACT_PATCH_SHA)
            fake=Path(d)/"source";fake.mkdir()
            lock=fake/"Cargo.lock";lock.write_text('[[package]]\nname="tract-onnx"\n')
            with patch.object(h,"VERDICT_TRACT_FILES",{"Cargo.lock":h.sha(lock)}):
                h.verify_tract_source(fake)
                lock.write_text('[[package]]\nname="ort"\n')
                with self.assertRaises(RuntimeError):h.verify_tract_source(fake)

    def test_qwen_auto_requires_consistent_report(self):
        with tempfile.TemporaryDirectory() as d, patch.object(h,"ROOT",Path(d)), patch.object(h,"qwen_provenance",return_value={"verified":True}):
            alias=h.MODEL
            (h.ROOT/(alias+".gguf")).touch()
            path=h.ROOT/(alias+".json")
            row=qwen_fixture(alias)
            payload={"version":1,"models":[row],"provenance":{"verified":True}}
            path.write_text(json.dumps({"version":1,"models":[row]}))
            self.assertIsNone(h.choose_qwen(self.resources()))  # legacy unbound report
            path.write_text(json.dumps(payload))
            self.assertEqual(h.choose_qwen(self.resources()),"qwen")
            path.write_text(json.dumps({"version":1,"models":[qwen_fixture(alias,correct=15)],"provenance":{"verified":True}}))
            self.assertIsNone(h.choose_qwen(self.resources()))  # 15/16 is below 95%
            row["cases"][0]["correct"]=False
            path.write_text(json.dumps(payload))
            self.assertIsNone(h.choose_qwen(self.resources()))
            row["cases"][0]["correct"]=True
            del row["cases"]
            path.write_text(json.dumps(payload))
            self.assertIsNone(h.choose_qwen(self.resources()))
            path.write_text(" "*65537)
            self.assertIsNone(h.choose_qwen(self.resources()))
    def test_qwen_auto_respects_resource_pressure_and_ranking(self):
        with tempfile.TemporaryDirectory() as d, patch.object(h,"ROOT",Path(d)), patch.object(h,"qwen_provenance",return_value={"verified":True}):
            for key,(alias,_) in h.CATALOG.items():
                (h.ROOT/(alias+".gguf")).touch()
                row=qwen_fixture(alias,10 if key=="qwen4" else 20 if key=="qwen" else 30)
                (h.ROOT/(alias+".json")).write_text(json.dumps({"version":1,"models":[row],"provenance":{"verified":True}}))
            self.assertEqual(h.choose_qwen(self.resources(ram=9000)),"qwen4")
            self.assertEqual(h.choose_qwen(self.resources(ram=4100)),"qwen")
            self.assertIsNone(h.choose_qwen(self.resources(ram=9000,temperature=45)))
            self.assertIsNone(h.choose_qwen(self.resources(ram=None)))

    def test_qwen_rejects_duplicate_and_fabricated_timing(self):
        row=qwen_fixture(h.MODEL)
        payload={"version":1,"models":[row]}
        self.assertTrue(h.validate_qwen_report(payload,h.MODEL))
        row["cases"][1]=dict(row["cases"][0])
        with self.assertRaises(RuntimeError):h.validate_qwen_report(payload,h.MODEL)
        row=qwen_fixture(h.MODEL)
        row["cases"][0]["answer"]="wrong"
        with self.assertRaises(RuntimeError):h.validate_qwen_report({"version":1,"models":[row]},h.MODEL)
        row=qwen_fixture(h.MODEL)
        row["p95_ms"]=1
        with self.assertRaises(RuntimeError):h.validate_qwen_report({"version":1,"models":[row]},h.MODEL)
    def test_unknown_ram_fails_before_launch(self):
        for key in h.CATALOG:
            for ram in (None,float("nan"),False,-1):
                with patch.object(h,"llama_bin") as binary:
                    with self.assertRaises(RuntimeError):h.start_qwen(self.resources(ram=ram),key)
                    binary.assert_not_called()
    def test_low_battery_unknown_charge_fails_safe_and_cpu_affinity(self):
        self.assertEqual(h.profile(self.resources(battery=7,charging=None))[0],"paused")
        self.assertEqual(h.profile(self.resources(ram=float("nan")))[0],"eco")
        with patch.object(h.os,"cpu_count",return_value=16),patch.object(h.os,"sched_getaffinity",return_value={0}):
            self.assertEqual(h.profile(self.resources())[1],1)
            self.assertEqual(h.profile(self.resources(ram=2000))[1],1)
    def test_cgroup_budget(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            (root/"memory.max").write_text(str(2048*1048576))
            (root/"memory.current").write_text(str(1536*1048576))
            self.assertEqual(h.cgroup_memory_available(root),512)
            (root/"memory.current").write_text(str(3072*1048576))
            self.assertEqual(h.cgroup_memory_available(root),0)
            (root/"memory.max").write_text("max")
            self.assertIsNone(h.cgroup_memory_available(root))
            (root/"cpu.max").write_text("150000 100000")
            self.assertEqual(h.cpu_budget(root),1)
    def test_qwen_provenance_rejects_unverified_weights(self):
        with tempfile.TemporaryDirectory() as d, patch.object(h,"ROOT",Path(d)):
            (h.ROOT/(h.MODEL+".gguf")).write_bytes(b"not pinned")
            with self.assertRaises(RuntimeError):h.qwen_provenance("qwen")
    def test_qwen_provenance_runtime_mutation(self):
        with tempfile.TemporaryDirectory() as d, patch.object(h,"ROOT",Path(d)), patch.object(h,"asset",return_value="ubuntu-x64"):
            root=Path(d); alias=h.MODEL
            weights=root/(alias+".gguf");weights.write_bytes(b"weights")
            runtime=root/"llama"/"llama-server";runtime.parent.mkdir();runtime.write_bytes(b"runtime")
            (root/"llama.version").write_text(h.LLAMA_TAG+"ubuntu-x64")
            (root/"llama.sha256").write_text(h.llama_tree_digest())
            with patch.dict(h.CATALOG,{"qwen":(alias,("offline",h.sha(weights),100))}):
                expected=h.qwen_provenance("qwen")
                self.assertEqual(expected["weights_sha256"],h.sha(weights))
                lib=runtime.parent/"libllama.so";lib.write_bytes(b"library")
                with self.assertRaises(RuntimeError):h.qwen_provenance("qwen")
                lib.unlink()
                runtime.write_bytes(b"mutated")
                with self.assertRaises(RuntimeError):h.qwen_provenance("qwen")
    def test_calibration_attaches_provenance_only_after_run(self):
        with tempfile.TemporaryDirectory() as d, patch.object(h,"ROOT",Path(d)):
            identity={"weights_sha256":"synthetic","runtime_sha256":"synthetic"}
            payload={"version":1,"models":[qwen_fixture(h.MODEL)]}
            def run(_,cmd,**kw):
                Path(cmd[-1]).write_text(json.dumps(payload))
                return 0
            with patch.object(h,"run",side_effect=run), patch.object(h,"qwen_provenance",return_value=identity):
                self.assertEqual(h.calibrate_qwen("qwen"),0)
                report=json.loads((h.ROOT/(h.MODEL+".json")).read_text())
                self.assertEqual(report["provenance"],identity)
            with patch.object(h,"run",side_effect=run), patch.object(h,"qwen_provenance",side_effect=[identity,{}]):
                with self.assertRaises(RuntimeError):h.calibrate_qwen("qwen")
                self.assertEqual(json.loads((h.ROOT/(h.MODEL+".json")).read_text()),report)
    def test_qwen4_unloads_on_eco_transition(self):
        from unittest.mock import Mock
        proc=Mock();proc.pid=999999999;proc.poll.return_value=None
        resources=[self.resources(ram=9000),self.resources(ram=9000,temperature=41)]
        with patch.object(h,"read_resources",side_effect=resources), patch.object(h,"start_qwen",return_value=proc), patch.object(h,"stop") as stop:
            with self.assertRaisesRegex(RuntimeError,"perfil eco"):
                h.run("qwen4",None,decision="off",policy="required")
            stop.assert_any_call(proc)
    def test_pinned_cpu_runtime_is_distinct_and_platform_scoped(self):
        with tempfile.TemporaryDirectory() as d, patch.object(h,"ROOT",Path(d)):
            root=Path(d); alias=h.MODEL
            weights=root/(alias+".gguf"); weights.write_bytes(b"weights")
            binary=root/"llama"/"llama-server"; binary.parent.mkdir(); binary.write_bytes(b"cpu")
            with patch.dict(h.CATALOG,{"qwen":(alias,("offline",h.sha(weights),100))}), patch.object(h,"LOCAL_CPU_SHA",h.llama_tree_digest()):
                with patch.object(h,"asset",return_value="ubuntu-x64"):
                    result=h.qwen_provenance("qwen")
                    self.assertEqual(result["runtime_tag"],h.LOCAL_CPU_TAG)
                    self.assertNotEqual(result["runtime_tag"],h.LLAMA_TAG)
                    self.assertEqual(result["benchmark_sha256"],h.sha(Path(h.__file__).with_name("bench-hce.py")))
                    report={"version":1,"models":[qwen_fixture(alias)],"provenance":dict(result,benchmark_sha256="stale")}
                    (root/(alias+".json")).write_text(json.dumps(report))
                    self.assertIsNone(h.choose_qwen(self.resources()))
                with patch.object(h,"asset",return_value="android-arm64"):
                    with self.assertRaises((OSError,RuntimeError)):h.qwen_provenance("qwen")
                with patch.object(h,"asset",return_value="ubuntu-x64"):
                    (binary.parent/"lib.so").write_bytes(b"changed")
                    with self.assertRaises((OSError,RuntimeError)):h.qwen_provenance("qwen")
    def test_asset_checksums(self):
        for digest, size in h.LLAMA.values():
            self.assertEqual(len(digest),64)
            self.assertGreater(size,1000000)
if __name__ == "__main__":
    unittest.main()
