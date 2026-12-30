"""Synthetic validator fixtures only. This module never creates an Android report on disk."""
from nx_report29 import CASES,EXTRA,BLOCK,verify,unique,PIN29,PINS
import json,unittest

def fixture():
    battery=dict(percent=85,temperature_c=31,percent_source="sysfs",temperature_source="sysfs")
    def part(v,version_pin):
        current=v==29
        base=CASES+(EXTRA if current else [])
        load=dict(requested=current,cycles=20 if current else 0,elapsed_ms=120123 if current else 0,
                  stop="duration_reached" if current else "not_requested",
                  samples=[dict(elapsed_ms=n,battery=battery.copy()) for n in [10,30050,60100,90100]] if current else [])
        cases=[dict(case=k,engine_ms=9,wall_ms=14,rss_kb=100,ok=True) for k in base+BLOCK*load["cycles"]]
        info=dict(cases=cases,passed=len(cases),total=len(cases),smoke_count=len(base),load=load,ok=True,
                  authenticated=True,providers=0,actions=0)
        return dict(scope=dict(abi="arm64-v8a",nonroot=True,physical_checks=True,sdk=37,
                               scope="Termux local, autoinforme sin atestación"),
                    version=v,dem_sha256=version_pin,studio=info,before=battery.copy(),after=battery.copy())
    return dict(schema="DEM-Android-V29",v28=part(28,PINS[28]),v29=part(29,PIN29))

class Report(unittest.TestCase):
    def test_complete(self):
        v=verify(fixture())
        self.assertTrue(v["complete"])
        self.assertEqual(v["v29"]["engine_p95_ms"][BLOCK[0]],9)

    def test_missing_sensors(self):
        x=fixture()
        x["v29"]["after"]=None
        self.assertFalse(verify(x)["complete"])

    def test_thermal_stop(self):
        x=fixture()
        load=x["v29"]["studio"]["load"]
        load["samples"][-1]["battery"]["temperature_c"]=43
        with self.assertRaises(ValueError):verify(x)
        load.update(stop="thermal_stop",elapsed_ms=90500)
        self.assertFalse(verify(x)["complete"])

    def test_duplicate(self):
        with self.assertRaises(ValueError):json.loads('{"k":1,"k":2}',object_pairs_hook=unique)

    def test_reject(self):
        for path,value in [
            ("schema","DEM-Android-V28"),("v28.dem_sha256",PIN29),("v29.dem_sha256",PINS[28]),
            ("v29.scope.physical",False),("v29.scope.nonroot",False),("v28.scope.sdk",28),
            ("v29.scope.scope","laboratory"),("v29.studio.smoke_count",21),
            ("v29.studio.passed",29),("v28.studio.providers",1),("v29.studio.actions",1),
            ("v29.studio.cases.0.ok",False),("v29.studio.cases.0.engine_ms",100),
            ("v29.studio.cases.0.wall_ms",float("nan")),("v29.studio.cases.24.case","otra"),
            ("v29.studio.load.cycles",18),("v29.studio.load.elapsed_ms",99000),
            ("v29.studio.load.samples.2.elapsed_ms",20),("v29.before.temperature_c",180),
            ("v29.studio.load.samples.0.battery.percent",False)
        ]:
            with self.subTest(path=path):
                x=fixture()
                t=x
                *keys,last=path.split(".")
                for k in keys:t=t[int(k)] if isinstance(t,list) else t[k]
                t[last]=value
                with self.assertRaises(ValueError):verify(x)
if __name__=="__main__":unittest.main()
