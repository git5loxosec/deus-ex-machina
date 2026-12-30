"""Protocol invariants. Synthetic rows here are unit tests, never benchmark results."""

import tempfile
import unittest
from pathlib import Path
import termux34 as m


class Protocol(unittest.TestCase):
    def test_discharge(self):
        p = dict(initial_sample=0, start_ms=5, end_ms=60)
        rows = [
            dict(
                ms=10 * i,
                state=dict(
                    plugged=False,
                    samples=i,
                    charge_counter=3400 - i,
                    percent=80,
                    sensor_failures=0,
                    non_discharge_samples=0,
                ),
            )
            for i in [1, 2, 3]
        ]
        s = dict(native=rows)
        self.assertEqual(m.discharge(p, s)["delta_charge_counter"], 2)
        rows[1]["state"]["plugged"] = True
        self.assertIsNone(m.discharge(p, s))
        rows[1]["state"]["plugged"] = None
        self.assertIsNone(m.discharge(p, s))
        rows.pop(1)
        self.assertIsNone(m.discharge(p, s))
        rows.pop()
        self.assertIsNone(m.discharge(p, s))

    def test_comparison(self):
        def stage(v):
            p = dict(
                label="consultas nuevas", cases=[dict(case="bilingüe", engine_ms=v, output_sha256="abc")]
            )
            p["summary"] = m.summarize(p["cases"])
            return dict(version=v, mask_valid=True, exit_code=0, complete=True, reuse=False, phases=[p])

        a, b = stage(33), stage(34)
        d = dict(sessions=[a, b])
        self.assertTrue(m.comparison(d)["valid"])
        b["mask_valid"] = False
        self.assertFalse(m.comparison(d)["valid"])
        b["mask_valid"] = True
        b["reuse"] = True
        self.assertFalse(m.comparison(d)["valid"])
        b["reuse"] = False
        b["phases"][0]["cases"][0]["output_sha256"] = "def"
        self.assertFalse(m.comparison(d)["outputs_equal"])

    def test_cpu_groups(self):
        rows = [dict(case="bilingüe", effective=[0, 1, 2], engine_ms=x) for x in [1800, 2200]]
        rows += [
            dict(case="bilingüe", effective=[3, 4, 5], engine_ms=450),
            dict(case="literal", effective=[0, 1, 2], engine_ms=5),
        ]
        groups = m.by_cpu(rows)
        self.assertEqual(groups["0,1,2"]["median_ms"], 2000)
        self.assertEqual(groups["3,4,5"]["median_ms"], 450)
        self.assertEqual(groups["0,1,2"]["count"], 2)

    def test_mask(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp)
            self.assertIsNone(m.mask(p))
            (p / "status").write_text("Name: test\nCpus_allowed_list:\t0-2,4,6-7\n")
            self.assertEqual(m.mask(p), [0, 1, 2, 4, 6, 7])

    def test_no_provider_secrets(self):
        from unittest.mock import patch

        with patch.dict(
            m.os.environ,
            {"DEM_NX_SERIAL": "1", "DEM_HCE": "1", "PROVIDER_SECRET": "abc", "ANDROID_ROOT": "/system"},
        ):
            env = m.runtime_env()
            self.assertEqual(env.get("ANDROID_ROOT"), "/system")
            self.assertFalse(set(env) & {"DEM_NX_SERIAL", "DEM_HCE", "PROVIDER_SECRET"})

    def test_missing_temperature_aborts(self):
        class API:
            def counters(self):
                return {"temperature": None, "sensor_failures": 1}

        with self.assertRaises(RuntimeError):
            m.record(API(), {"native": []}, {})

    def test_high_temperature_aborts(self):
        class API:
            def counters(self):
                return {"temperature": 43}

        with self.assertRaises(RuntimeError):
            m.record(API(), {"native": []}, {})


if __name__ == "__main__":
    unittest.main()
