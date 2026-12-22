import importlib.util
import unittest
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
    def test_asset_checksums(self):
        for digest, size in h.LLAMA.values():
            self.assertEqual(len(digest),64)
            self.assertGreater(size,1000000)
if __name__ == "__main__":
    unittest.main()
