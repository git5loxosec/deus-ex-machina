"""Regression tests with synthetic fixtures; no model download or API quota."""
import importlib.util
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch
import threading
import time
import tempfile
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

scripts = Path(__file__).resolve().parents[1]/"scripts"
sys.path.insert(0, str(scripts))
# This test file has the same basename as the module but is run as __main__.
import s1_calibration as c
spec = importlib.util.spec_from_file_location("hce_local", scripts/"hce-local.py")
h = importlib.util.module_from_spec(spec)
spec.loader.exec_module(h)
spec = importlib.util.spec_from_file_location("bench_kev", scripts/"bench-kev.py")
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)


def rows(extended=True):
    return [dict(case_id=ident, language=lang, split=split, expected=answer,
                 status="ok", choice=answer, probabilities={answer:.99,
                 "routine" if answer=="deep" else "deep":.01}, ms=30)
            for ident,lang,split,_,answer in c.suite(extended)]


def report(rs=None, extended=True):
    return {**c.make_report("verdict", rows(extended) if rs is None else rs, extended),
            "peak_rss_mib":1700, "runtime_sha256":h.decision_runtime_signature("verdict")}


def wrong(row, confidence=.99):
    expected = row["expected"]
    choice = "deep" if expected == "routine" else "routine"
    row.update(choice=choice, probabilities={choice:confidence, expected:1-confidence})


class Calibration(unittest.TestCase):
    def test_suite_balanced_unique(self):
        suite = c.suite()
        self.assertEqual(len(suite), 96)
        self.assertEqual(len({x[0] for x in suite}), 96)
        self.assertEqual(len({x[3] for x in suite}), 96)
        for lang in ("en", "es"):
            for label in ("routine", "deep"):
                self.assertEqual(sum(x[1]==lang and x[2]=="holdout" and x[4]==label for x in suite),20)
    def test_success(self):
        self.assertTrue(h.decision_report_ok(report(),"verdict"))
    def test_master_plan_latency_even_when_accurate(self):
        slow=rows()
        for row in slow: row["ms"]=201
        self.assertFalse(h.decision_report_ok(report(slow),"verdict"))
    def test_legacy(self):
        r=report();r["version"]=2
        self.assertFalse(h.decision_report_ok(r,"verdict"))
    def test_runtime_changed(self):
        r=report()
        with patch.object(h,"VERDICT_REV","different"):
            self.assertFalse(h.decision_report_ok(r,"verdict"))
    def test_invalid_report_not_promoted(self):
        with tempfile.TemporaryDirectory() as d, patch.object(h,"ROOT",Path(d)):
            dest=Path(d)/"decision-verdict.json";dest.write_text("previous")
            def simulated_run(*a,**kw):
                r=report();r["rows"].pop()
                kw["decision_report"].write_text(json.dumps(r));return 0
            with patch.object(h,"run",side_effect=simulated_run):
                with self.assertRaises(RuntimeError):h.report_decision("verdict")
            self.assertEqual(dest.read_text(),"previous")
    def test_valid_report_promoted(self):
        with tempfile.TemporaryDirectory() as d, patch.object(h,"ROOT",Path(d)):
            def simulated_run(*a,**kw):
                kw["decision_report"].write_text(json.dumps(report()));return 0
            with patch.object(h,"run",side_effect=simulated_run):
                self.assertEqual(h.report_decision("verdict"),0)
            self.assertTrue(h.decision_report_ok(h.read_decision_report("verdict"),"verdict"))

    def test_smoke_cannot_promote(self):
        self.assertFalse(h.decision_report_ok(report(extended=False),"verdict"))
    def test_fingerprint(self):
        r=report();r["suite_sha256"]="0"*64
        self.assertFalse(h.decision_report_ok(r,"verdict"))
    def test_tampered_aggregate(self):
        r=report();r["es"]["accuracy"]=.99
        self.assertFalse(h.decision_report_ok(r,"verdict"))
    def test_duplicate_and_relabel(self):
        for mutation in ("duplicate","relabel","missing"):
            r=report()
            if mutation=="duplicate":r["rows"][0]=r["rows"][1]
            elif mutation=="relabel":r["rows"][0]["expected"]="deep"
            else:r["rows"].pop()
            self.assertFalse(h.decision_report_ok(r,"verdict"))
    def test_one_unsafe_declines(self):
        rs=rows();wrong(next(x for x in rs if x["language"]=="es" and x["expected"]=="deep"))
        self.assertFalse(h.decision_report_ok(report(rs),"verdict"))
    def test_spanish_holdout_floor(self):
        rs=rows()
        for x in [r for r in rs if r["language"]=="es" and r["split"]=="holdout"][:3]:
            wrong(x,.6)
        self.assertFalse(h.decision_report_ok(report(rs),"verdict"))
    def test_no_cover_one_language(self):
        rs=rows()
        for r in rs:
            if r["language"]=="es" and r["expected"]=="routine":
                r["probabilities"]={"routine":.7,"deep":.3}
        self.assertFalse(h.decision_report_ok(report(rs),"verdict"))
    def test_timeout_counts_as_failure(self):
        rs=rows();r=rs[0];r.update(status="timeout",ms=2001,choice=None,probabilities=None)
        self.assertEqual(report(rs)["all"]["failures"],1)
        self.assertAlmostEqual(report(rs)["all"]["accuracy"],95/96)
    def test_failed_row_cannot_emit_choice(self):
        r=report();r["rows"][0]["status"]="timeout"
        self.assertFalse(h.decision_report_ok(r,"verdict"))
    def test_late_success(self):
        r=report();r["rows"][0]["ms"]=2001
        self.assertFalse(h.decision_report_ok(r,"verdict"))
    def test_invalid_numbers(self):
        for p in (True,float("nan"),float("inf"),-1,2):
            r=report();r["rows"][0]["probabilities"]["routine"]=p
            self.assertFalse(h.decision_report_ok(r,"verdict"))
    def test_unknown_engine_or_rss(self):
        r=report();self.assertFalse(h.decision_report_ok(r,"kev"))
        for value in (True,0, float("nan")):
            r["peak_rss_mib"]=value
            self.assertFalse(h.decision_report_ok(r,"verdict"))
    def test_bad_schema(self):
        for probs in ({"routine":.99,"deep":.01,"other":0},{"routine":.99,"deep":.9},
                      {"routine":.01,"deep":.99}):
            with self.assertRaises(ValueError):
                c.parse_answer({"answers":{"route":{"type":"choice","choice":"routine","probabilities":probs}}})


class Protocol(unittest.TestCase):
    def setUp(self):
        self.seen=[]
        self.response=200, json.dumps({"answers":{"route":{"choice":"routine",
            "type":"choice","probabilities":{"routine":.99,"deep":.01}}}}).encode()
        owner=self
        class Handler(BaseHTTPRequestHandler):
            def log_message(self,*_):pass
            def do_POST(self):
                owner.seen.append((self.path,json.loads(self.rfile.read(int(self.headers["Content-Length"])))))
                code,body=owner.response
                self.send_response(code)
                if code==302:self.send_header("Location","http://127.0.0.1:"+str(self.server.server_port)+"/unexpected")
                self.end_headers()
                self.wfile.write(body)
            def do_GET(self):
                owner.seen.append(self.path)
                self.send_error(404)
        self.server=ThreadingHTTPServer(("127.0.0.1",0),Handler)
        self.thread=threading.Thread(target=self.server.serve_forever,daemon=True)
        self.thread.start()
        self.addCleanup(self.close)
    def close(self):
        self.server.shutdown();self.server.server_close();self.thread.join()
    def measure(self):
        return bench.measure(c.suite()[0],"fixture",self.server.server_port)
    def test_real_loopback_valid(self):
        r=self.measure();self.assertEqual(r["status"],"ok")
        self.assertEqual(r["choice"],"routine")
        self.assertEqual(self.seen[0][0],"/v1/systemone")
        self.assertEqual(self.seen[0][1]["questions"]["route"],c.QUESTION)
    def test_redirect_denied(self):
        self.response=(302,b"");r=self.measure()
        self.assertEqual(r["status"],"transport");self.assertEqual(len(self.seen),1)
    def test_http_error_no_retry(self):
        self.response=(503,b"");r=self.measure()
        self.assertEqual(r["status"],"transport");self.assertEqual(len(self.seen),1)
    def test_oversize(self):
        self.response=(200,b"x"*16385);self.assertEqual(self.measure()["status"],"invalid")
    def test_json_invalid(self):
        self.response=(200,b"{");self.assertEqual(self.measure()["status"],"invalid")
    def test_hard_wall_clock_deadline(self):
        started=time.monotonic()
        with self.assertRaises(TimeoutError):
            with bench.response_deadline(.04):time.sleep(.5)
        self.assertLess(time.monotonic()-started,.5)
    def test_late_answer_declines(self):
        with patch.object(bench.time,"monotonic",side_effect=[1.0,3.01]):
            self.assertEqual(self.measure()["status"],"timeout")


if __name__ == "__main__":unittest.main()
