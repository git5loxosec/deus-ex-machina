import sys,unittest
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
from nx_bilingual import Bilingual
class Stub:
 def __init__(self,v):self.v=v
 def predict(self,a,b):return self.v if a=='hola' else -5.
 def translate(self,x,k):
    if 'bad' in k:raise ValueError('marker')
    return 'hello'
class Routing(unittest.TestCase):
 def ask(self,d,lang='es',keep=()):
    e=Bilingual.__new__(Bilingual)
    e.cfg={'direct_weight':.5};e.mode='selective';e.tr=Stub(d);e.verifiers={'m':e.tr}
    r=e.compare('hola','hola',lang,keep)
    self.assertEqual(r['actions'],[])
    return r
 def test_boundary(self):
    for d in [-2.5,2.5,-9,9]:self.assertFalse(self.ask(d)['selective']['attempted'])
 def test_uncertainty(self):
    for d in [-2.49,0,2.49]:
        r=self.ask(d);self.assertTrue(r['selective']['attempted']);self.assertEqual(r['answer'],'No')
 def test_english(self):
    self.assertFalse(self.ask(.3,'en')['selective']['attempted'])
 def test_fallback(self):
    r=self.ask(.3,keep=['bad']);self.assertEqual(r['answer'],'Sí');self.assertTrue(r['selective']['fallback'])
 def test_invalid(self):
    with self.assertRaises(ValueError):self.ask(1,'fr')
if __name__=='__main__':unittest.main()
