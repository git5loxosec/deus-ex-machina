import json,sys,subprocess,unittest
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"scripts"))
from ale_shadow import CAL,evaluate,eligible,translation_ok,paired_report,mock_answer,local_adapters
CASE=("test","es","holdout","¿Cuántos minutos tiene una hora?","routine")
T="How many minutes are in an hour?"
class Tests(unittest.TestCase):
    def test_exact_suite(self):
        s=CAL.suite(True)
        self.assertEqual(len(s),96)
        self.assertEqual(sum(c[1]=="es" and c[2]=="holdout" for c in s),40)
        r=paired_report("verdict",lambda _:mock_answer("routine",.6),mem=lambda:6000)
        self.assertEqual(r["suite_sha256"],CAL.fingerprint(True))
        self.assertFalse(r["comparison_conditions"])
        self.assertFalse(r["automatic_activation"])
        self.assertFalse(r["runtime_qualification"])
        for p in r["reports"].values():self.assertEqual(p["all"]["samples"],96)
    def test_no_critical_translation(self):
        for c in CAL.suite(True):
            if c[1]=="es" and c[-1]=="deep":
                self.assertIsNotNone(eligible(c[3],"es",6000),c)
    def test_constraints(self):
        for text in ["¿Qué dijo Ana?","¿Qué hace /etc/test?","¿Qué es CPU?","¿Qué hace `code`?","¿Qué significa no borrar?","¿Qué es 5?"]:
            self.assertIsNotNone(eligible(text,"es",6000))
        for text in ["Never do that?","What is /etc/test?","What is 5?","What is CPU?"]:
            self.assertFalse(translation_ok(CASE[3],text))
    def test_adaptive(self):
        calls=[]
        def c(x):
            calls.append(x)
            return mock_answer("routine",.6 if x==CASE[3] else .99)
        r=evaluate(CASE,c,lambda _:T,mem=lambda:6000)
        self.assertEqual(calls,[CASE[3],T])
        self.assertTrue(r["adaptive_used"])
        self.assertEqual(r["adaptive"]["probabilities"]["routine"],.99)
        self.assertNotIn("prompt",r)
    def test_high_confidence_deep(self):
        r=evaluate(CASE,lambda _:mock_answer("deep",.99),lambda _:self.fail("translation"),mem=lambda:6000)
        self.assertFalse(r["attempted"])
    def test_high_confidence_routine(self):
        r=evaluate(CASE,lambda _:mock_answer("routine",.99),lambda _:T,mem=lambda:6000)
        self.assertTrue(r["attempted"])
        self.assertFalse(r["adaptive_used"])
    def test_no_retry_failure(self):
        r=evaluate(CASE,lambda _:{"error":True},lambda _:self.fail("translation"),mem=lambda:6000)
        self.assertEqual(r["reason"],"baseline_failure")
        self.assertFalse(r["attempted"])
    def test_low_memory(self):
        for ram in (None,3):
            r=evaluate(CASE,lambda _:mock_answer("routine",.6),lambda _:self.fail("translation"),mem=lambda:ram)
            self.assertFalse(r["attempted"])
    def test_memory_pressure_after_translation(self):
        readings=iter([6000,3])
        r=evaluate(CASE,lambda _:mock_answer("routine",.6),lambda _:T,mem=lambda:next(readings))
        self.assertFalse(r["adaptive_used"])
        self.assertEqual(r["reason"],"resource_pressure")
    def test_deadline(self):
        with patch("ale_shadow.ms",side_effect=[5,250]):
            r=evaluate(CASE,lambda _:mock_answer("routine",.6),lambda _:T,mem=lambda:6000)
        self.assertFalse(r["adaptive_used"])
        self.assertEqual(r["reason"],"translation_budget")
    def test_shadow_over_budget_is_never_activated(self):
        calls=[]
        def c(x):
            calls.append(x)
            return mock_answer("deep" if x==CASE[3] else "routine",.6 if x==CASE[3] else .99)
        with patch("ale_shadow.ms",side_effect=[5,250,10]):
            r=evaluate(CASE,c,lambda _:T,mem=lambda:6000,observe_over_budget=True)
        self.assertEqual(calls,[CASE[3],T])
        self.assertEqual(r["raw_shadow_choice"],"routine")
        self.assertFalse(r["adaptive_used"])
        self.assertEqual(r["adaptive"]["choice"],"deep")
        self.assertEqual(r["reason"],"translation_budget")
    def test_local_adapter_contract(self):
        from http.server import ThreadingHTTPServer
        from ale_translate import handler,request_text
        import threading
        received=[]
        def translate_fixture(text):
            received.append(text)
            return T
        Handler=handler(translate_fixture)
        for invalid in ({"text":"hola","source":"en","target":"es"},{"text":"hola","source":"es","target":"en","extra":True}):
            with self.assertRaises(ValueError): request_text(invalid)
        with ThreadingHTTPServer(("127.0.0.1",0),Handler) as server:
            thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
            try:
                _,translate=local_adapters("verdict",server.server_port)
                self.assertEqual(translate(CASE[3]),T)
                self.assertEqual(received,[CASE[3]])
                with self.assertRaises(ValueError):local_adapters("verdict","http://example.com")
                with self.assertRaises(ValueError):local_adapters("verdict",8092)
            finally: server.shutdown();thread.join(timeout=2)
    def test_cli(self):
        r=json.loads(subprocess.check_output([sys.executable,"-B",str(Path(__file__).resolve().parents[1]/"scripts/ale_shadow.py"),"--synthetic"]))
        self.assertEqual(r["samples"],96)
        self.assertEqual(r["evidence"],"synthetic_contract_only")
        self.assertFalse(r["runtime_qualification"])
if __name__=="__main__":unittest.main()
