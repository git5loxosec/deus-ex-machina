"""Recovery regression fixtures, no model weights or provider calls."""
import contextlib, hashlib, importlib.util, io, json, os, signal, subprocess, sys, tempfile, time, unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch
sys.path.insert(0, str(Path(__file__).resolve().parents[1]/"scripts"))
spec=importlib.util.spec_from_file_location('hce',Path(__file__).resolve().parents[1]/'scripts/hce-local.py'); h=importlib.util.module_from_spec(spec);spec.loader.exec_module(h)
from hce_local import qwen_fixture
class Downloads(unittest.TestCase):
    def test_retry_and_verification(self):
        body=b'fixture'; digest=hashlib.sha256(body).hexdigest()
        with tempfile.TemporaryDirectory() as d:
            path=Path(d)/'model.gguf'
            def transport(cmd,**kwargs):
                tmp=Path(cmd[cmd.index('--output')+1]);self.assertEqual(tmp.stat().st_mode&0o777,0o600);tmp.write_bytes(body[:2]);tmp.write_bytes(body)
            with patch.object(h.sp,'run',side_effect=transport):h.fetch('https://example.invalid/a',digest,100,path)
            self.assertEqual(path.read_bytes(),body); self.assertFalse(list(Path(d).glob('.download-*')))
            with patch.object(h.sp,'run') as run:h.fetch('https://example.invalid/a',digest,100,path);run.assert_not_called()
    def test_failed_digest_preserves_file(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/'model';p.write_bytes(b'previous')
            def transport(cmd,**kw):Path(cmd[cmd.index('--output')+1]).write_bytes(b'wrong')
            with patch.object(h.sp,'run',side_effect=transport):
                with self.assertRaises(RuntimeError):h.fetch('https://example.invalid/a',hashlib.sha256(b'expected').hexdigest(),100,p)
            self.assertEqual(p.read_bytes(),b'previous');self.assertFalse(list(Path(d).glob('.download-*')))
    def test_storage(self):
        with tempfile.TemporaryDirectory() as d, patch.object(h,'ROOT',Path(d)), patch.object(h.shutil,'disk_usage') as disk:
            disk.return_value.free=2834217727;self.assertFalse(h.model_file_storage_status()['models']['qwen4']['fresh_download_space_available']);disk.return_value.free=2834217728;self.assertTrue(h.model_file_storage_status()['models']['qwen4']['fresh_download_space_available'])
    def test_insufficient_storage_stops_before_transfer(self):
        with tempfile.TemporaryDirectory() as d,patch.object(h.shutil,'disk_usage') as disk,patch.object(h.sp,'run') as run:
            disk.return_value.free=100+128*1024**2-1
            with self.assertRaises(RuntimeError):h.fetch('https://example.invalid/a','0'*64,100,Path(d)/'model')
            run.assert_not_called()
    def test_oversize_and_transport_error_cleanup(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/'model';p.write_bytes(b'previous')
            for kind in ['oversize','transport']:
                def transfer(cmd,**kw):
                    Path(cmd[cmd.index('--output')+1]).write_bytes(b'x'*101)
                    if kind=='transport':raise subprocess.CalledProcessError(28,cmd)
                with patch.object(h.sp,'run',side_effect=transfer):
                    with self.assertRaises((RuntimeError,subprocess.CalledProcessError)):h.fetch('https://example.invalid/a',hashlib.sha256(b'expected').hexdigest(),100,p)
                self.assertEqual(p.read_bytes(),b'previous');self.assertFalse(list(Path(d).glob('.download-*')))
class Supervisor(unittest.TestCase):
    def simulate(self,policy='interactive',critical=False,standalone=False,command=None,decision='off'):
        with tempfile.TemporaryDirectory() as d:
            procs={};env_seen={};readings=0;begin=time.monotonic();starts=0
            def start(*_):
                nonlocal starts
                starts+=1;procs['model']=subprocess.Popen([sys.executable,'-c','import time;time.sleep(15)' if critical else 'import time;time.sleep(.1);raise SystemExit(7)'],start_new_session=True);return procs['model']
            def spawn(*args,**kw):env_seen.update(kw['env']);procs['child']=subprocess.Popen(*args,**kw);return procs['child']
            def read():
                nonlocal readings
                readings+=1;return dict(ram_mib=400 if critical and readings==2 else 4096,battery_pct=80,temperature_c=33,battery_charging=False)
            def tick(_):
                if time.monotonic()-begin>5:raise RuntimeError('fixture timeout')
                time.sleep(.02)
            log=io.StringIO();result=error=None;env={'HOME':d,'PATH':'/usr/bin:/bin','DEM_WORKSPACE':d+'/workspace','DEM_OPENROUTER_DIAGNOSTIC':'1'}
            try:
                with patch.object(h,'ROOT',Path(d)),patch.object(h,'start_qwen',side_effect=start),patch.object(h,'read_resources',side_effect=read),patch.object(h,'sp',SimpleNamespace(Popen=spawn,TimeoutExpired=subprocess.TimeoutExpired)),patch.object(h,'time',SimpleNamespace(sleep=tick)),patch.dict(os.environ,env,clear=True),contextlib.redirect_stderr(log):
                    try:result=h.run('qwen',[] if standalone else command or [sys.executable,'-c','import time;time.sleep(.5);raise SystemExit(42)'],policy=policy,decision=decision)
                    except RuntimeError as e:error=str(e)
            finally:
                for p in procs.values():
                    if p.poll() is None:h.stop(p)
            return result,error,{n:p.returncode for n,p in procs.items()},env_seen,log.getvalue(),starts
    def test_interactive_failure(self):
        r,e,c,env,log,n=self.simulate();self.assertEqual((r,e,c),(42,None,{'model':7,'child':42}));self.assertEqual(n,1);self.assertEqual(env['DEM_LOCAL_ONLY'],'1');self.assertNotIn('DEM_OPENROUTER_DIAGNOSTIC',env);self.assertIn('inferencia local no disponible',log)
    def test_required_failure(self):
        for standalone in [False,True]:
            r,e,c,_,_,_=self.simulate(policy='required',standalone=standalone);self.assertIsNone(r);self.assertIn('inferencia terminó',e);self.assertEqual(c['model'],7)
            if not standalone:self.assertEqual(c['child'],-signal.SIGTERM)
    def test_critical(self):
        r,e,c,_,log,n=self.simulate(critical=True);self.assertEqual((r,e,c),(42,None,{'model':-signal.SIGTERM,'child':42}));self.assertEqual(log.count('presión crítica'),1);self.assertEqual(n,1)
        r,e,c,_,_,_=self.simulate(policy='required',critical=True);self.assertIsNone(r);self.assertIn('presión crítica',e);self.assertEqual(c['child'],-signal.SIGTERM)
    def test_skip_auto_s1(self):
        with patch.object(h,'choose_decision',side_effect=AssertionError('unexpected S1')):r,e,c,env,log,n=self.simulate(decision='auto')
        self.assertEqual(r,42);self.assertNotIn('DEM_S1_ENDPOINT',env);self.assertEqual(n,1)
    def test_interactive_needs_command(self):
        with self.assertRaises(RuntimeError):h.run('qwen',[],policy='interactive')
    @unittest.skipUnless(os.environ.get('DEM_TEST_BINARY'),'requires compiled DEM')
    def test_real_local_command_after_failure(self):
        exe=str(Path(os.environ['DEM_TEST_BINARY']).resolve())
        with tempfile.TemporaryDirectory() as d:
            out=Path(d)/'status';code='import os,sys,time;time.sleep(.4);fd=os.open(sys.argv[2],os.O_CREAT|os.O_WRONLY|os.O_TRUNC,0o600);os.dup2(fd,1);os.close(fd);os.execv(sys.argv[1],[sys.argv[1],"-q",":status"])'
            r,e,c,_,log,_=self.simulate(command=[sys.executable,'-c',code,exe,str(out)]);self.assertEqual((r,e,c),(0,None,{'model':7,'child':0}));self.assertIn('DEM v2.0.0',out.read_text());self.assertIn('inferencia local no disponible',log)
    def test_calibration_partial_not_promoted(self):
        with tempfile.TemporaryDirectory() as d,patch.object(h,'ROOT',Path(d)):
            old=Path(d)/(h.MODEL+'.json');old.write_text('previous fixture')
            def fail(*args,**kw):
                cmd=args[1];Path(cmd[cmd.index('--output')+1]).write_text('{"version":1}');raise RuntimeError('model failure')
            with patch.object(h,'run',side_effect=fail),patch.object(h,'qwen_provenance',return_value={'fixture':True}):
                with self.assertRaises(RuntimeError):h.calibrate_qwen('qwen')
            self.assertEqual(old.read_text(),'previous fixture');self.assertFalse(list(Path(d).glob('.calibration-*')))
    def test_startup_failure_prevents_child(self):
        with patch.object(h,'start_qwen',side_effect=RuntimeError('synthetic timeout')),patch.object(h,'read_resources',return_value=dict(ram_mib=4096,battery_pct=80,temperature_c=33,battery_charging=False)),patch.object(h.sp,'Popen') as spawn:
            with self.assertRaisesRegex(RuntimeError,'synthetic timeout'):h.run('qwen',['fixture'],policy='interactive',decision='off')
            spawn.assert_not_called()
    def test_standalone_critical_fails(self):
        r,e,c,_,_,_=self.simulate(policy='required',critical=True,standalone=True);self.assertIsNone(r);self.assertIn('presión crítica',e);self.assertEqual(c['model'],-signal.SIGTERM)
    def test_valid_calibration_report_atomic(self):
        with tempfile.TemporaryDirectory() as d,patch.object(h,'ROOT',Path(d)):
            for correct,code in [(16,0),(6,1)]:
                report={'version':1,'models':[qwen_fixture(h.MODEL,4,correct)]}
                def complete(*args,**kw):Path(args[1][args[1].index('--output')+1]).write_text(json.dumps(report));return 0
                with patch.object(h,'run',side_effect=complete),patch.object(h,'qwen_provenance',return_value={'fixture':True}):self.assertEqual(h.calibrate_qwen('qwen'),code)
                self.assertEqual(json.loads((Path(d)/(h.MODEL+'.json')).read_text()),dict(report,provenance={'fixture':True}))
    def test_failed_decision_report_stays_private(self):
        with tempfile.TemporaryDirectory() as d,patch.object(h,'ROOT',Path(d)):
            prior=Path(d)/'decision-kev.json';prior.write_text('previous')
            def fail(*args,**kw):kw['decision_report'].write_text('{"version":2,"engine":"kev"}');raise RuntimeError('failed')
            with patch.object(h,'run',side_effect=fail):
                with self.assertRaises(RuntimeError):h.report_decision('kev')
            self.assertEqual(prior.read_text(),'previous');self.assertFalse(list(Path(d).glob('.calibration-*')))
    def test_malformed_candidate_preserves_previous(self):
        with tempfile.TemporaryDirectory() as d,patch.object(h,'ROOT',Path(d)):
            prior=Path(d)/(h.MODEL+'.json');prior.write_text('previous')
            def fail(*args,**kw):Path(args[1][args[1].index('--output')+1]).write_text('not JSON');return 0
            with patch.object(h,'run',side_effect=fail),patch.object(h,'qwen_provenance',return_value={'fixture':True}):
                with self.assertRaises(RuntimeError):h.calibrate_qwen('qwen')
            self.assertEqual(prior.read_text(),'previous')

if __name__=='__main__':unittest.main()
