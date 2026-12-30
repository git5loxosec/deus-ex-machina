"""Protocol invariants. Synthetic rows here are unit tests, never benchmark results."""

import tempfile
import unittest
from pathlib import Path
import termux41 as m


class Protocol(unittest.TestCase):
    def test_skip_extra_launches(self):
        d=dict(comparison=dict(controls_ok=False))
        m.run_starts41(d,{},lambda:None)
        self.assertEqual(d["startup41"]["trials"],[])
        self.assertFalse(d["startup41"]["complete"])
        d["comparison"].update(controls_ok=True, three_cpus=True,competition_verified=True,
                                launch_to_first_ms=[10000],reference_launch_to_first_ms=[420])
        m.run_starts41(d,{},lambda:None)
        self.assertEqual(d["startup41"]["omitted"], "arranque prolongado")
    def test_thermal_limits_extra_launches(self):
        from unittest.mock import patch
        d=dict(api_mode="direct",comparison=dict(controls_ok=True,three_cpus=True,
            competition_verified=True,launch_to_first_ms=[350],reference_launch_to_first_ms=[500]))
        with patch.object(m,"probe",return_value=True), patch.object(m,"launch") as start, patch("builtins.print"):
            for row in (dict(temp=39,percentage=81),dict(temp=36,percentage=19),dict(temp=34)):
                d["preflight"]=[row]
                m.run_starts41(d,{},lambda:None)
                self.assertFalse(d["startup41"]["complete"])
                self.assertEqual(d["startup41"]["omitted"],"margen de temperatura o batería")
            start.assert_not_called()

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
                engine_ms=400,
                wall_ms=499,
                hits=0,
            )

        def session(role):
            return dict(
                role=role,
                version=40 if role == "referencia" else 41,
                complete=True,
                launch_to_first_ms=499,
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
            sessions=[session("referencia"), session("V41")],
            topology=dict(selected=[0, 1, 2], source="cpu_capacity"),
            screen_off_manual=True,
        )

    def test_latency(self):
        d = self.trial()
        self.assertTrue(m.evaluate(d)["goal_met"])
        r = d["sessions"][1]["phases"][1]["cases"][0]
        for k in ("wall_ms", "engine_ms"):
            orig = r[k]
            for bad in (500, 501, None, -1, float("nan")):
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
        d["sessions"][0]["version"] = 41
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

    def batch(self):
        d = self.trial()
        d["sessions"].extend(reversed(self.trial()["sessions"]))
        for session in d["sessions"][2:]:
            session["competition"] = dict(verified=True)
        return d

    def test_reject_unmeasured_load(self):
        d = self.batch()
        d["sessions"][3]["competition"]["verified"] = False
        self.assertFalse(m.aggregate(d)["goal_met"])
        self.assertFalse(m.aggregate(d)["including_startup_met"])
        d = self.batch()
        d["topology"]["source"] = "sched_getaffinity"
        self.assertFalse(m.aggregate(d)["goal_met"])

    def test_load_deltas(self):
        ids = [0, 1, 2]
        a = dict(ms=0, cpu_ms=10, mask=ids)
        b = dict(ms=200, cpu_ms=90, mask=ids)
        self.assertEqual(m.load_delta(a, b, ids)["percent_one_core"], 40)
        self.assertIsNone(m.load_delta(a, b, [1, 2, 3]))
        self.assertIsNone(m.load_delta(a, a, ids))
        self.assertIsNone(m.load_delta(None, b, ids))

    def test_batch_order_and_limits(self):
        d = self.batch()
        metrics = m.aggregate(d)
        self.assertTrue(metrics["goal_met"])
        self.assertEqual(metrics["count"], 60)
        self.assertEqual(metrics["unique"], 30)
        self.assertEqual(metrics["translations"]["wall_ms"]["count"], 26)
        d["sessions"][2]["phases"][1]["cases"][14]["engine_ms"] = 500
        metrics = m.aggregate(d)
        self.assertFalse(metrics["goal_met"])
        self.assertEqual(metrics["missed"], [dict(round=2, case=15)])
        self.assertTrue(metrics["all_under_750"])
        d["sessions"].pop()
        with self.assertRaises(RuntimeError):
            m.aggregate(d)

    def test_consistency_across_pairs(self):
        d = self.batch()
        for s in d["sessions"][2:]:
            s["phases"][1]["cases"][0]["output_sha256"] = "other"
        self.assertFalse(m.aggregate(d)["controls_ok"])

    def batch_b(self):
        d = self.batch()
        original = d["sessions"]
        d["sessions"] = [original[i] for i in (1,0,3,2)]
        d.update(protocol="41", boottime_available=True)
        for i, s in enumerate(d["sessions"], 1):
            s["slot"] = i
            s.setdefault("competition", {}).update(round=1 if i<3 else 2, requested=i>2)
            if s["version"] == 40:
                s["phases"].pop()
        return d

    def test_priority(self):
        d=self.batch_b()
        self.assertTrue(m.aggregate(d)["including_startup_met"])
        self.assertEqual([s["controls"] for s in m.progress(d)],[50,50])
        d["boottime_available"]=False
        self.assertFalse(m.aggregate(d)["goal_met"])
        d["sessions"][2]["competition"]["requested"]=False
        with self.assertRaises(RuntimeError):
            m.aggregate(d)

    def test_conditions(self):
        d=self.batch_b()
        d["sessions"][0]["phases"][1]["cases"][0].update(wall_ms=37979.995, engine_ms=6686)
        self.assertFalse(m.aggregate(d)["goal_met"])
        self.assertEqual(m.aggregate(d)["missed"],[dict(round=1,case=1)])

    def test_reference_timeout(self):
        from unittest.mock import patch
        for failure in (2,3):
            d=self.batch_b()
            plan=d["sessions"]
            d["sessions"]=[]
            def session(data,env,save,reference,restricted):
                n=data["slot"]
                s=plan[n-1]
                self.assertEqual(s["version"], 40 if reference else 41)
                data["sessions"].append(s)
                if n==failure:
                    s["complete"]=False
                    raise m.SessionTimeout("test")
                return True
            with patch.object(m,"session_test",side_effect=session), patch("builtins.print"):
                self.assertFalse(m.run(d,{},lambda:None))
            self.assertFalse(d["complete"] or d["passed"])
            self.assertNotIn("comparison",d)
            self.assertEqual([s["slot"] for s in d["v41_progress"]],[1,4])
            self.assertTrue(d["v41_progress"][-1]["load_verified"])
            self.assertEqual([s["slot"] for s in d["sessions"]], [1,2,4] if failure==2 else [1,2,3,4])
            with self.assertRaises(RuntimeError):
                m.aggregate(d)

    def test_other_failures(self):
        from unittest.mock import patch
        for failure,exc in [(2,RuntimeError("thermal")),(1,m.SessionTimeout()),
                            (2,KeyboardInterrupt()),(2,TimeoutError("other"))]:
            d=self.batch_b()
            plan=d["sessions"]
            d["sessions"]=[]
            def session(data,env,save,reference,restricted):
                n=data["slot"]
                s=plan[n-1]
                data["sessions"].append(s)
                if n==failure:
                    s["complete"]=False
                    raise exc
                return True
            with patch.object(m,"session_test",side_effect=session),patch("builtins.print"):
                with self.assertRaises(type(exc)):
                    m.run(d,{},lambda:None)
            self.assertEqual(len(d["sessions"]),failure)

    def test_temporary_lock(self):
        from unittest.mock import patch,call
        with patch.object(m,"termux_lock",return_value="ok") as toggle,patch("builtins.print"):
            with m.batch_lock({},lambda:None):pass
            toggle.assert_not_called()
            for exc in (None,KeyboardInterrupt(),RuntimeError("x"),SystemExit(143)):
                d=dict(wake_requested=True)
                try:
                    with m.batch_lock(d,lambda:None):
                        self.assertEqual(toggle.call_args_list,[call(True)])
                        if exc:raise exc
                except BaseException as got:self.assertIs(exc,got)
                self.assertEqual(toggle.call_args_list,[call(True),call(False)])
                toggle.reset_mock()
        for r in ["error","timeout","unavailable"]:
            with patch.object(m,"termux_lock",return_value=r) as toggle:
                with self.assertRaises(RuntimeError):
                    with m.batch_lock(dict(wake_requested=True),lambda:None):self.fail()
                toggle.assert_called_once_with(True)

    def test_timeout_budget(self):
        self.assertFalse(m.expired(6.765539,37.979995))
        self.assertFalse(m.expired(3,101))
        self.assertTrue(m.expired(90,91))
        self.assertTrue(m.expired(4,240))

    def test_suspension(self):
        from unittest.mock import patch
        case=m.cases[1]
        api=m.Studio.__new__(m.Studio)
        api.inline=True
        done=dict(id="1",status="done",provider="Local",prompt=case[1],steps=[],
                  reply=case[2], evidence=case[3], elapsed_ms=400)
        for kind in ["pause","ready","timeout","active"]:
            ticks=[0,0]
            sent=[]
            def call(path,*args,**kwargs):
                method=path.split("/")[-1]
                sent.append(method)
                if method=="intent":return dict(kind="local",target="principal")
                if method=="chat":
                    ticks[:]=[0.2,0.2]
                    job=dict(run="1",target="principal")
                    if kind=="ready":
                        ticks[:]=[103,0.4]
                        job["local_result"]=done
                    return job
                if method=="wait":
                    ticks[:]=[101,0.3] if sent.count("wait")==1 else [103,0.4]
                    if kind=="timeout":ticks[:]=[241,1]
                    if kind=="active":ticks[:]=[92,91]
                    return {}
                self.assertEqual(method,"state")
                return dict(runs=[done] if sent.count("wait")>1 else [])
            api.call=call
            with patch.object(m,"clock",lambda:ticks[0]),patch.object(m.time,"monotonic",lambda:ticks[1]):
                if kind in ("timeout","active"):
                    with self.assertRaises(m.SessionTimeout):api.query(case)
                else:
                    row=api.query(case)
                    self.assertTrue(row["ok"])
                    self.assertEqual(row["wall_ms"],103000)
                    self.assertEqual(row["monotonic_ms"],400)
                    self.assertEqual(m.times([row])["wall_ms"]["under_500"],0)
                    self.assertEqual(sent.count("chat"),1)

    def test_no_manual_steps_in_default_run(self):
        from unittest.mock import patch

        d = self.batch_b()
        sequence = d["sessions"]
        d["sessions"] = []
        d["screen_off_manual"] = None

        def session(data, env, save, reference, restricted):
            s = sequence[len(data["sessions"])]
            self.assertEqual(s["version"], 40 if reference else 41)
            self.assertTrue(restricted)
            data["sessions"].append(s)
            return True

        with (
            patch.object(m, "session_test", side_effect=session),
            patch("builtins.input", side_effect=AssertionError),
            patch("builtins.print"),
            patch.object(m.time, "sleep", side_effect=AssertionError),
        ):
            m.run(d, {}, lambda: None)
        self.assertTrue(d["passed"] and d["complete"])
        self.assertFalse(d["comparison"]["goal_met"])

    def test_screen_guard(self):
        d = self.batch()
        d.update(screen_requested=True, screen_off_manual=None)
        points = [
            f"{n}-{p}"
            for n in range(1, 5)
            for p in (["inicio", "nuevas"] + (["repetidas"] if n in (2, 3) else []) + ["fin"])
        ]
        d["screen_samples"] = [dict(point=p, state="off") for p in points]
        self.assertTrue(m.aggregate(d)["goal_met"])
        d["screen_samples"][-1]["state"] = "unknown"
        self.assertFalse(m.aggregate(d)["goal_met"])
        d["screen_samples"][-1]["state"] = "other"
        d["screen_off_manual"] = True
        self.assertFalse(m.aggregate(d)["goal_met"])
        d["screen_samples"].pop()
        d["screen_off_manual"] = None
        self.assertFalse(m.aggregate(d)["goal_met"])

    def test_strict_android_parsing(self):
        self.assertEqual(m.power_state(" Display Power: state=OFF\n"), "off")
        for x in ["ON", "DOZE", "DOZE_SUSPEND"]:
            self.assertEqual(m.power_state("Display Power: state=" + x), "other")
        for x in [
            "mWakefulness=Asleep",
            "Permission Denial\nDisplay Power: state=OFF",
            "Display Power: state=OFF\nDisplay Power: state=ON",
        ]:
            self.assertEqual(m.power_state(x), "unknown")

    def test_clock_gap_does_not_improve_result(self):
        d = self.batch()
        d["sessions"][1]["phases"][1]["cases"][0].update(
            wall_ms=1000, engine_ms=300, suspend_estimate_ms=700
        )
        v = m.aggregate(d)
        self.assertFalse(v["goal_met"])
        self.assertEqual(v["breakdown"]["late_delivery"], 1)
        self.assertEqual(v["clocks_new"]["over_20_ms"], 1)
        if hasattr(m.time, "CLOCK_BOOTTIME"):
            self.assertEqual(m.clock_gap(900, 300), 600)
            self.assertEqual(m.clock_gap(300, 301), 0)

    def test_cold_is_separate(self):
        d = self.batch()
        d["sessions"][1]["phases"][0]["cases"][0]["wall_ms"] = 500
        self.assertTrue(m.aggregate(d)["goal_met"])
        self.assertFalse(m.aggregate(d)["including_startup_met"])

    def test_launch_includes_studio_readiness(self):
        d = self.batch()
        self.assertTrue(m.aggregate(d)["including_startup_met"])
        for value in [500, None, -1, float("nan")]:
            d["sessions"][1]["launch_to_first_ms"] = value
            v = m.aggregate(d)
            self.assertTrue(v["goal_met"])
            self.assertFalse(v["including_startup_met"])

    def exercise_cli(self, args, probe, choice):
        import json
        from unittest.mock import patch

        sessions = self.batch_b()["sessions"]
        with tempfile.TemporaryDirectory() as tmp:
            home = Path(tmp)
            for name in ("dem", "ref38"):
                (home / name).write_bytes(name.encode())

            def saved():
                (path,) = home.glob("DEM-Android-V41-*.json")
                return json.loads(path.read_bytes())

            def confirm(*_):
                self.assertTrue(saved()["complete"])
                if choice is None:
                    self.fail("Unexpected input")
                if choice == "EOF":
                    raise EOFError()
                return choice

            def session(data, env, save, reference, restricted):
                i = len(data["sessions"])
                for phase in ["inicio", "nuevas"] + ([] if reference else ["repetidas"]) + ["fin"]:
                    m.screen_sample(data, f"{i + 1}-{phase}")
                data["sessions"].append(sessions[i])
                return True

            result = m.subprocess.CompletedProcess([], 0, stdout=probe)
            with (
                patch.object(m, "root", home),
                patch.object(m.sys, "argv", ["evaluar.py", *args]),
                patch.object(m.sys.stdin, "isatty", return_value=True),
                patch.object(m.os, "access", return_value=False),
                patch.object(Path, "home", return_value=home),
                patch.object(
                    m, "topology", return_value={"selected": [0, 1, 2], "source": "cpu_capacity"}
                ),
                patch.object(m, "prepare", return_value={}),
                patch.object(m, "session_test", side_effect=session),
                patch.object(m.subprocess, "run", return_value=result),
                patch.object(m.time, "sleep") as sleep,
                patch.object(m, "notify") as notify,
                patch("builtins.print"),
                patch("builtins.input", side_effect=confirm) as ask,
            ):
                self.assertEqual(m.main(), 0)
                sleep.assert_called_once_with(15)
                notify.assert_called_once_with()
                self.assertEqual(ask.call_count, int(choice is not None))
            data = saved()
            self.assertTrue(data["complete"] and data["passed"])
            self.assertEqual(len(data["sessions"]), 4)
            self.assertFalse(data["wake_requested"])
            return data

    def test_auto_unavailable(self):
        data = self.exercise_cli(["--auto"], b"Permission Denial", None)
        self.assertTrue(data["screen_unavailable"])
        self.assertFalse(data["comparison"]["goal_met"])
        self.assertEqual(len(data["screen_samples"]), 1)

    def test_auto_all_off(self):
        data = self.exercise_cli(["--auto"], b"Display Power: state=OFF\n", None)
        self.assertEqual(len(data["screen_samples"]), 14)
        self.assertEqual(data["labels"], "muestreada")
        self.assertTrue(data["comparison"]["goal_met"])

    def test_post_confirmation_and_eof(self):
        for answer in ["s", "EOF"]:
            data = self.exercise_cli([], b"Permission Denial", answer)
            self.assertEqual(data["comparison"]["goal_met"], answer == "s")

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
            {
                "DEM_NX_SERIAL": "1",
                "DEM_HCE": "1",
                "PROVIDER_SECRET": "abc",
                "ANDROID_ROOT": "/system",
            },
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
