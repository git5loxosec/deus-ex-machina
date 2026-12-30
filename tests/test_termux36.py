"""Protocol invariants. Synthetic rows here are unit tests, never benchmark results."""

import tempfile
import unittest
from pathlib import Path
import termux36 as m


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

    @staticmethod
    def trial():
        def row(c):
            return dict(
                case=c[0],
                query_sha256=m.sha(c[1]),
                ok=True,
                output_sha256="abc",
                answer_sha256="yes",
                evidence=m.FULL,
                bounded=False,
                engine_ms=700,
                wall_ms=749,
                hits=0,
            )

        def session(role):
            return dict(
                role=role,
                version=35 if role == "referencia" else 36,
                complete=True,
                exit_code=0,
                mask_valid=True,
                target=[0, 1, 2],
                phases=[
                    dict(cases=[row(c) for c in m.cases]),
                    dict(cases=[row(c) for c in m.fresh()], cpu_samples=4),
                    dict(cases=[row(c) for c in m.cases] * 4, same=True, reuse_observed=True),
                ],
            )

        return dict(
            sessions=[session("referencia"), session("V36")],
            topology=dict(selected=[0, 1, 2]),
            screen_off_manual=True,
        )

    def test_latency(self):
        d = self.trial()
        self.assertTrue(m.evaluate(d)["goal_met"])
        r = d["sessions"][1]["phases"][1]["cases"][0]
        for k in ("wall_ms", "engine_ms"):
            orig = r[k]
            for bad in (750, 751, None, -1, float("nan")):
                r[k] = bad
                self.assertFalse(m.evaluate(d)["goal_met"])
            r[k] = orig

    def test_parity(self):
        d = self.trial()
        row = d["sessions"][1]["phases"][1]["cases"][0]
        row.update(output_sha256="new")
        self.assertFalse(m.evaluate(d)["controls_ok"])
        row.update(evidence=m.BOUND, bounded=True)
        self.assertFalse(m.evaluate(d)["controls_ok"])
        row["answer_sha256"] = "no"
        self.assertFalse(m.evaluate(d)["controls_ok"])
        row["answer_sha256"] = "yes"
        r = d["sessions"][1]["phases"][1]["cases"][1]
        r.update(output_sha256="change", evidence=m.BOUND, bounded=True)
        self.assertFalse(m.evaluate(d)["controls_ok"])

    def test_original_engine_required(self):
        d = self.trial()
        d["sessions"][0]["version"] = 36
        self.assertFalse(m.evaluate(d)["goal_met"])

    def test_transport(self):
        from unittest.mock import Mock

        api = m.Studio.__new__(m.Studio)
        api.inline = True
        case = m.cases[1]
        row = dict(
            id="one",
            status="done",
            provider="Local",
            prompt=case[1],
            steps=[],
            reply=case[2],
            evidence=case[3],
            elapsed_ms=1,
        )
        intent = dict(kind="local", target="principal")
        job = dict(run="one", target="principal")
        api.call = Mock(side_effect=[intent, dict(job, local_result=row)])
        self.assertTrue(api.query(case)["inline"])
        self.assertEqual(api.call.call_count, 2)
        self.assertEqual(api.call.call_args.kwargs["wait_ms"], 1200)
        api.call = Mock(side_effect=[intent, dict(job, local_result=dict(row, id="other"))])
        with self.assertRaises(RuntimeError):
            api.query(case)
        api.call = Mock(side_effect=[intent, job, {}, dict(runs=[]), {}, dict(runs=[row])])
        r = api.query(case)
        self.assertTrue(r["ok"] and not r["inline"])
        self.assertEqual(
            [c.args[0].split("/")[-1] for c in api.call.call_args_list],
            ["intent", "chat", "wait", "state", "wait", "state"],
        )

    def test_conditional_claim(self):
        for k in ("screen_off_manual", "mask_valid", "hits", "cpu_samples", "exit_code"):
            d = self.trial()
            s = d["sessions"][1]
            p = s["phases"][1]
            if k == "screen_off_manual":
                d[k] = None
            elif k == "cpu_samples":
                p[k] = 0
            elif k == "hits":
                p["cases"][0][k] = 1
            elif k == "exit_code":
                s[k] = 1
            else:
                s[k] = False
            self.assertFalse(m.evaluate(d)["goal_met"])

    def test_missing_or_reordered(self):
        d = self.trial()
        d["sessions"][0]["phases"][1]["cases"].pop()
        with self.assertRaises(RuntimeError):
            m.evaluate(d)
        d = self.trial()
        d["sessions"][0]["phases"][1]["cases"].reverse()
        with self.assertRaises(RuntimeError):
            m.evaluate(d)

    def test_excludes_warmup(self):
        a = {c[1] for c in m.cases}
        b = {c[1] for c in m.fresh()}
        self.assertFalse(a & b)
        self.assertEqual(len(b), 30)

    def test_manual_confirmation_does_not_mask_error(self):
        d = self.trial()
        d["sessions"][1]["phases"][2]["same"] = False
        self.assertFalse(m.evaluate(d)["goal_met"])

    def test_prompt_after_idle(self):
        from unittest.mock import patch, Mock

        for loaded, requests in ((["pair", "marian"], [3, 3]), ([], [1, 0, 2, 3, 3])):
            s = dict(
                phases=[dict(last=dict(loaded=["pair", "marian"]))], native=[], transitions=[], target=[]
            )
            data = dict(wake_requested=False)
            api = Mock()
            api.query.return_value = {"ok": True}
            api.counters.return_value = dict(temperature=35, loaded=loaded)
            with (
                patch("builtins.input", return_value=""),
                patch.object(m.time, "sleep"),
                patch("builtins.print"),
            ):
                m.handoff(data, api, s, lambda: None)
            self.assertEqual(
                [c.args[0] for c in api.query.call_args_list], [m.cases[i] for i in requests]
            )
            self.assertIn("screen_signal_ms", data)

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
