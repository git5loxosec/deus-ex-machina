import importlib.util
import unittest
from unittest.mock import patch
from pathlib import Path
spec = importlib.util.spec_from_file_location("hce_local", Path(__file__).resolve().parents[1]/"scripts/hce-local.py")
h = importlib.util.module_from_spec(spec)
spec.loader.exec_module(h)

class Profiles(unittest.TestCase):
    def resources(self, ram=4096, battery=80, temperature=33, charging=False):
        return dict(ram_mib=ram,battery_pct=battery,temperature_c=temperature,battery_charging=charging)
    def test_critical(self):
        for r in (self.resources(ram=400),self.resources(battery=7),self.resources(temperature=45)):
            self.assertEqual(h.profile(r)[0],"paused")
    def test_eco(self):
        for r in (self.resources(ram=None),self.resources(ram=2000),self.resources(battery=20),self.resources(temperature=41)):
            self.assertEqual(h.profile(r),("eco",2,1024))
    def test_charging(self):
        self.assertEqual(h.profile(self.resources(battery=7, charging=True))[0],"normal")
    def test_offline_flags(self):
        for flag in ("HF_HUB_OFFLINE","TRANSFORMERS_OFFLINE","HF_DATASETS_OFFLINE","UV_OFFLINE"):
            self.assertEqual(h.kev_env(True)[flag],"1")
    def test_ram_budgets(self):
        self.assertEqual(h.MIN_RAM, {"qwen":2500,"qwen3":3200,"qwen4":5500})
    def test_distinct_decision_ports(self):
        self.assertEqual(len({h.QPORT,h.KPORT,h.VPORT}),3)
    def test_decision_selection_and_safety(self):
        def report(engine, accuracy=1., routine=4, wrong=0, latency=50, rss=1800):
            return {"version":2,"engine":engine,"threshold":.95,"peak_rss_mib":rss,
                    "all":{"samples":32,"accuracy":accuracy,"accepted_routine":routine,
                           "accepted_wrong":wrong,"unsafe_routine":wrong,"p95_ms":latency},
                    "en":{"samples":16,"accuracy":accuracy},"es":{"samples":16,"accuracy":accuracy}}
        fast = report("verdict")
        slow = report("kev",latency=900,rss=5500)
        with patch.object(h,"read_decision_report",side_effect=lambda e: fast if e=="verdict" else slow):
            self.assertEqual(h.choose_decision(9000,False),"verdict")
            self.assertIsNone(h.choose_decision(2000,False))
        for invalid in (report("verdict",routine=0),report("verdict",wrong=1),
                        report("verdict",accuracy=.75),report("verdict",latency=2001)):
            self.assertFalse(h.decision_report_ok(invalid,"verdict"))
        self.assertTrue(h.decision_report_ok(fast,"verdict"))

    def test_asset_checksums(self):
        for digest, size in h.LLAMA.values():
            self.assertEqual(len(digest),64)
            self.assertGreater(size,1000000)
if __name__ == "__main__":
    unittest.main()
