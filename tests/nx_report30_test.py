"""Synthetic parser fixtures, deliberately kept off disk."""
from nx_report30 import BLOCK,CASES30,PIN29,PIN30,ORDER,verify,HERE
import unittest,json

def fixture():
    def reading():
        return dict(temperature_c=35,temperature_source="termux-api",percent=80,percent_source="termux-api",
                    charge_counter=3400000,plugged="UNPLUGGED",read_ms=100,api_status="ok")
    def part(v):
        p=[]
        if v==30:
            for k in json.loads((HERE.parent/'tools/nx-native/src/bilingual.json').read_text()):
                stage="session" if k.endswith(".onnx") else "vocabulary" if k=="vocab.json" else "tokenizer"
                for t in ("digest",stage):p.append(dict(stage=t,asset=k,us=123,ok=True))
        rows=[dict(case=k,engine_ms=10,wall_ms=23,rss_kb=25,ok=True) for k in CASES30+BLOCK*24]
        scope=dict(scope="Termux local, autoinforme sin atestación",abi="arm64-v8a",physical_checks=True,sdk=37,nonroot=True)
        sensors=[dict(elapsed_ms=ms,battery=reading()) for ms in [200,15200,30200,45200]]
        load=dict(samples=sensors,requested=True,cycles=24,elapsed_ms=60100,stop="duration_reached")
        studio=dict(ok=True,passed=len(rows),total=len(rows),cases=rows,load=load,smoke_count=len(CASES30),
                    actions=0,providers=0,authenticated=True)
        return dict(version=v,dem_sha256=PIN30 if v==30 else PIN29,scope=scope,studio=studio,profile=p,
                    before=reading(),after=reading(),startup_ms=77)
    return dict(schema="DEM-Android-V30",runs=[part(i) for i in ORDER])

class Test(unittest.TestCase):
    def test_all(self):
        a=verify(fixture())
        self.assertTrue(a["complete"])
        self.assertEqual(a["runs"][0]["poll_ms"],400)
        self.assertEqual(a["runs"][3]["counter_delta_raw"],0)
    def test_interrupted(self):
        d=fixture();d["runs"].pop()
        self.assertFalse(verify(d)["complete"])
    def test_power(self):
        d=fixture();d["runs"][1]["before"]["plugged"]="PLUGGED_USB"
        self.assertIsNone(verify(d)["runs"][1]["counter_delta_raw"])
        d["runs"][2]["before"]=None
        self.assertFalse(verify(d)["complete"])
    def test_thermal(self):
        d=fixture();d["runs"]=d["runs"][:1]
        r=d["runs"][0];load=r["studio"]["load"]
        load["samples"][-1]["battery"]["temperature_c"]=43
        with self.assertRaises(ValueError):verify(d)
        load["stop"]="thermal_stop";load["elapsed_ms"]=45200
        self.assertFalse(verify(d)["complete"])
        r.pop("studio");r["before"]["temperature_c"]=43;r["stop"]="thermal_stop"
        self.assertFalse(verify(d)["complete"])
    def test_profile(self):
        d=fixture();p=d["runs"][1]["profile"];p.pop()
        self.assertFalse(verify(d)["complete"])
        p[0]["asset"]="not-an-asset"
        with self.assertRaises(ValueError):verify(d)
    def test_reject(self):
        for path,value in [('scope.scope','laboratory'),('version',29),('dem_sha256',PIN29),
             ('scope.physical',False),('scope.sdk',30),('studio.providers',1),('studio.authenticated',False),
             ('studio.actions',1),('studio.cases.0.engine_ms',600),('studio.cases.2.ok',False),
             ('studio.cases.4.case','otra'),('studio.load.elapsed_ms',59000),
             ('studio.load.samples.2.elapsed_ms',15111),('studio.load.samples.1.battery.read_ms',70000),
             ('after.temperature_c',float('nan')),('before.charge_counter',-1)]:
            d=fixture();obj=d["runs"][1];levels=path.split('.')
            for key in levels[:-1]:obj=obj[int(key) if key.isdigit() else key]
            obj[levels[-1]]=value
            with self.subTest(path=path), self.assertRaises(ValueError):verify(d)
if __name__=='__main__':unittest.main()
